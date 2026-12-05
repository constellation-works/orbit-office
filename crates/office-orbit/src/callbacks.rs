//! The `orbit_tools` callbacks the plugin may make during a call (specs/plugin-surface.md).

use std::ffi::OsString;
use std::path::PathBuf;
use std::process::Command;
use std::time::Duration;

use office_common::process::{self, Cap};
use office_core::environment::{
    HOME, LANG, LC_ALL, ORBIT_ACTIVE_TASK_ID, ORBIT_AGENT_MODEL, ORBIT_AGENT_NAME,
    ORBIT_MANAGED_RUN_CONTEXT, ORBIT_PLUGIN, ORBIT_PLUGIN_BROKER, ORBIT_PLUGIN_CALLBACK,
    ORBIT_PLUGIN_CALLBACK_FD, ORBIT_REGISTRY_ROOT, ORBIT_ROOT, ORBIT_RUN_ID, ORBIT_SCRATCH_DIR,
    ORBIT_SESSION_ID, ORBIT_STEP_INDEX, ORBIT_TASK_ACTOR_KIND, ORBIT_TASK_ID, ORBIT_WORKSPACE,
    ORBIT_WORKTREE_ROOT, PATH, TMPDIR, TZ,
};
use office_core::ports::Orbit;
use serde_json::{Map, Value};

use crate::{Error, Result};

const CALLBACK_DEADLINE: Duration = Duration::from_secs(30);
const DEFAULT_OUTPUT_CAP: usize = 512 * 1024;
const LARGE_REPLY_CAP: usize = 6 * 1_048_576 + 65_536;

/// Office's complete callback allowlist; no namespace or wildcard expansion.
pub const ORBIT_TOOLS: [&str; 15] = [
    "orbit.task.add",
    "orbit.task.update",
    "orbit.task.list",
    "orbit.task.show",
    "orbit.task.artifact.get",
    "orbit.task.artifact.put",
    "orbit.friction.add",
    "orbit.search",
    "orbit.auto_task.add",
    "orbit.auto_task.update",
    "orbit.auto_task.list",
    "orbit.decision.list",
    "orbit.decision.show",
    "gateway.connection-list",
    "gateway.http-get",
];

/// Non-secret environment names needed by the callback CLI. Composition reads
/// only these names; construction filters again so no caller can pass an
/// operator override, claim token or ambient provider credential accidentally.
/// The credential itself remains on the host's inherited descriptor.
pub const CALLBACK_ENV_NAMES: &[&str] = &[
    HOME.name(),
    PATH.name(),
    LANG.name(),
    LC_ALL.name(),
    TMPDIR.name(),
    TZ.name(),
    ORBIT_ROOT.name(),
    ORBIT_REGISTRY_ROOT.name(),
    ORBIT_WORKSPACE.name(),
    ORBIT_WORKTREE_ROOT.name(),
    ORBIT_RUN_ID.name(),
    ORBIT_MANAGED_RUN_CONTEXT.name(),
    ORBIT_AGENT_NAME.name(),
    ORBIT_AGENT_MODEL.name(),
    ORBIT_SESSION_ID.name(),
    ORBIT_TASK_ID.name(),
    ORBIT_ACTIVE_TASK_ID.name(),
    ORBIT_SCRATCH_DIR.name(),
    ORBIT_STEP_INDEX.name(),
    ORBIT_TASK_ACTOR_KIND.name(),
    ORBIT_PLUGIN.name(),
    ORBIT_PLUGIN_CALLBACK_FD.name(),
    ORBIT_PLUGIN_BROKER.name(),
];

/// Synchronous Orbit plugin callback adapter. Roots, executable and environment
/// are resolved by composition. Construction performs no I/O.
///
/// Each call runs `orbit tool run <name> --json --full --input <json>` with a
/// cleared, allowlisted environment. The host's open callback descriptor is
/// inherited unchanged: it is neither read nor copied into argv or input.
/// Orbit authenticates it and rechecks the live grant and session ceiling.
///
/// Calls have a 30-second deadline and a default 512 KiB per-stream capture
/// limit. Artifact reads allow 6 MiB plus 64 KiB of stdout for a 1 MiB file's
/// worst-case JSON escaping and envelope; stderr retains its 512 KiB limit. They
/// are never retried: a missing reply to a write can mean the outcome is unknown.
pub struct OrbitCallbacks {
    program: PathBuf,
    cwd: PathBuf,
    environment: Vec<(OsString, OsString)>,
}

impl OrbitCallbacks {
    /// Configure the executable, call working directory and resolved environment.
    /// Only [`CALLBACK_ENV_NAMES`] are passed to the child.
    #[must_use]
    pub fn new(
        program: impl Into<PathBuf>,
        cwd: impl Into<PathBuf>,
        environment: impl IntoIterator<Item = (OsString, OsString)>,
    ) -> Self {
        Self {
            program: program.into(),
            cwd: cwd.into(),
            environment: environment
                .into_iter()
                .filter(|(name, _)| CALLBACK_ENV_NAMES.iter().any(|allowed| name == allowed))
                .collect(),
        }
    }

    /// Call an allowlisted tool. Every named port method goes through this guard
    /// before the process is created. Input keys and output shapes stay intact;
    /// Orbit owns schema validation, workspace routing and authorization.
    pub fn call(&self, tool: &str, input: &Map<String, Value>) -> Result<Value> {
        if !ORBIT_TOOLS.contains(&tool) {
            return Err(Error::ToolNotAllowed);
        }
        let mut command = Command::new(&self.program);
        process::env::Allow::names(CALLBACK_ENV_NAMES)
            .apply_from(&mut command, self.environment.iter().cloned());
        command
            .current_dir(&self.cwd)
            // Even without a descriptor, identify this as a callback attempt.
            // Orbit must refuse it rather than treat it as an ordinary user CLI.
            .env(ORBIT_PLUGIN_CALLBACK.name(), "descriptor-required")
            .args(["tool", "run", tool, "--json", "--full", "--input"])
            .arg(Value::Object(input.clone()).to_string());
        // One artifact is bounded to 1 MiB by Orbit. JSON can expand each
        // control byte to six characters; base64 fits well below that bound.
        let stdout_cap = if tool == "orbit.task.artifact.get" || tool == "gateway.http-get" {
            Cap::kill(LARGE_REPLY_CAP)
        } else {
            Cap::kill(DEFAULT_OUTPUT_CAP)
        };
        let captured = process::run_captured(
            command,
            CALLBACK_DEADLINE,
            stdout_cap,
            Cap::kill(DEFAULT_OUTPUT_CAP),
        );
        let output = captured.map_err(|error| process_failure(tool, error))?;
        if !output.status.success() {
            // The CLI emits {"error": "diagnostic", "code": "…"} as the last
            // stderr line; tracing warnings may precede it. Classify only from
            // that structure, never from prose or stdout.
            if let Ok(refusal) = serde_json::from_slice::<Value>(last_line(&output.stderr))
                && refusal.get("error").is_some_and(Value::is_string)
                && let Some(code) = refusal.get("code").and_then(Value::as_str)
                && !code.is_empty()
                && code.len() <= 64
                && code
                    .bytes()
                    .all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || b == b'_' || b == b'.')
            {
                let error = Error::Refused {
                    code: code.to_string(),
                };
                return Err(if code == "outcome_unknown" {
                    Error::OutcomeUnknown(Box::new(error))
                } else {
                    error
                });
            }
            return Err(indeterminate(
                tool,
                Error::CommandFailed {
                    exit_code: output.status.code(),
                },
            ));
        }
        serde_json::from_slice(&output.stdout)
            .map_err(|_| indeterminate(tool, Error::InvalidResponse))
    }
}

// The last non-empty line of a stream, trimmed.
fn last_line(stream: &[u8]) -> &[u8] {
    stream
        .split(|b| *b == b'\n')
        .map(<[u8]>::trim_ascii)
        .rfind(|line| !line.is_empty())
        .unwrap_or_default()
}

// Common's public error is non-exhaustive. A future supervisor error cannot
// prove the child was never started, so conservatively preserve uncertainty.
#[allow(clippy::wildcard_enum_match_arm)]
fn process_failure(tool: &str, error: office_common::Error) -> Error {
    match error {
        office_common::Error::ProcessSpawn { .. } | office_common::Error::ProcessUnsupported => {
            Error::Process(error)
        }
        other => indeterminate(tool, Error::Process(other)),
    }
}

// A mutation with a missing, malformed or interrupted reply may already have
// committed. Keep that state distinct from a confirmed refusal (STD-03 R31).
fn indeterminate(tool: &str, failure: Error) -> Error {
    if matches!(
        tool,
        "orbit.task.add"
            | "orbit.task.update"
            | "orbit.task.artifact.put"
            | "orbit.friction.add"
            | "orbit.auto_task.add"
            | "orbit.auto_task.update"
    ) {
        Error::OutcomeUnknown(Box::new(failure))
    } else {
        failure
    }
}

impl Orbit for OrbitCallbacks {
    fn gateway_connection_list(&self, input: &Map<String, Value>) -> office_core::Result<Value> {
        Ok(self.call("gateway.connection-list", input)?)
    }
    fn gateway_http_get(&self, input: &Map<String, Value>) -> office_core::Result<Value> {
        Ok(self.call("gateway.http-get", input)?)
    }
    fn task_add(&self, input: &Map<String, Value>) -> office_core::Result<Value> {
        Ok(self.call("orbit.task.add", input)?)
    }
    fn task_update(&self, input: &Map<String, Value>) -> office_core::Result<Value> {
        Ok(self.call("orbit.task.update", input)?)
    }
    fn task_list(&self, input: &Map<String, Value>) -> office_core::Result<Value> {
        Ok(self.call("orbit.task.list", input)?)
    }
    fn task_show(&self, input: &Map<String, Value>) -> office_core::Result<Value> {
        Ok(self.call("orbit.task.show", input)?)
    }
    fn task_artifact_get(&self, input: &Map<String, Value>) -> office_core::Result<Value> {
        Ok(self.call("orbit.task.artifact.get", input)?)
    }
    fn task_artifact_put(&self, input: &Map<String, Value>) -> office_core::Result<Value> {
        Ok(self.call("orbit.task.artifact.put", input)?)
    }
    fn friction_add(&self, input: &Map<String, Value>) -> office_core::Result<Value> {
        Ok(self.call("orbit.friction.add", input)?)
    }
    fn search(&self, input: &Map<String, Value>) -> office_core::Result<Value> {
        Ok(self.call("orbit.search", input)?)
    }
    fn auto_task_add(&self, input: &Map<String, Value>) -> office_core::Result<Value> {
        Ok(self.call("orbit.auto_task.add", input)?)
    }
    fn auto_task_update(&self, input: &Map<String, Value>) -> office_core::Result<Value> {
        Ok(self.call("orbit.auto_task.update", input)?)
    }
    fn auto_task_list(&self, input: &Map<String, Value>) -> office_core::Result<Value> {
        Ok(self.call("orbit.auto_task.list", input)?)
    }
    fn decision_list(&self, input: &Map<String, Value>) -> office_core::Result<Value> {
        Ok(self.call("orbit.decision.list", input)?)
    }
    fn decision_show(&self, input: &Map<String, Value>) -> office_core::Result<Value> {
        Ok(self.call("orbit.decision.show", input)?)
    }
}
