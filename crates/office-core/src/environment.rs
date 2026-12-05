//! Process-environment inputs the office program reads.
//!
//! Each variable the program reads is one [`EnvVar`]: its name, what it
//! means, its default and the flag that overrides it. Allowlists and reads
//! use [`EnvVar::name`], so the name is written in this module and nowhere
//! else. [`env_table`] renders [`ENV_VARS`] for the usage guide.
//!
//! Library settings in `.office/config.yaml` are declared on
//! [`crate::domain::settings::Settings`]. They are file configuration, not
//! process environment, and no flag overrides them, so they are not rows in
//! this table.
//!
//! [`CHILD_SETTINGS`] are names Office sets on a child and does not read.
//! They are declared here so the name exists once, and they stay off the
//! usage table: a caller cannot override them.

/// One environment variable, declared once.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct EnvVar {
    name: &'static str,
    meaning: &'static str,
    default: Option<&'static str>,
    flag: Option<&'static str>,
}

impl EnvVar {
    /// A variable named `name`, meaning `meaning` (one sentence, Markdown).
    #[must_use]
    pub const fn new(name: &'static str, meaning: &'static str) -> Self {
        Self {
            name,
            meaning,
            default: None,
            flag: None,
        }
    }

    /// The same declaration, with what applies when the variable is unset
    /// (Markdown).
    #[must_use]
    pub const fn with_default(mut self, default: &'static str) -> Self {
        self.default = Some(default);
        self
    }

    /// The same declaration, naming the flag that overrides it.
    #[must_use]
    pub const fn with_flag(mut self, flag: &'static str) -> Self {
        self.flag = Some(flag);
        self
    }

    /// The variable's name.
    #[must_use]
    pub const fn name(self) -> &'static str {
        self.name
    }

    /// What the variable means.
    #[must_use]
    pub const fn meaning(self) -> &'static str {
        self.meaning
    }

    /// What applies when it is unset, if the declaration says.
    #[must_use]
    pub const fn default(self) -> Option<&'static str> {
        self.default
    }

    /// The flag that overrides it, if any.
    #[must_use]
    pub const fn flag(self) -> Option<&'static str> {
        self.flag
    }
}

/// `ORBIT_BIN`.
pub const ORBIT_BIN: EnvVar = EnvVar::new(
    "ORBIT_BIN",
    "Path of the `orbit` program Office calls. Unset uses `orbit` on `PATH`.",
)
.with_default("`orbit` on `PATH`");

/// `ORBIT_RUN_ID`.
pub const ORBIT_RUN_ID: EnvVar = EnvVar::new(
    "ORBIT_RUN_ID",
    "Prefix of a script run directory when Orbit supplies a safe id. Also forwarded to Orbit callbacks.",
)
.with_default("prefix `run-script`");

/// `PATH`.
pub const PATH: EnvVar = EnvVar::new(
    "PATH",
    "Directories searched for child programs (`orbit`, `git`, `gh`, `uv`, `ffmpeg`, `pdftotext`).",
);

/// `HOME`.
pub const HOME: EnvVar = EnvVar::new(
    "HOME",
    "Home directory. Forwarded to `gh`, shared-library git and Orbit callbacks when set. A `gh` call with it unset uses a scratch directory.",
);

/// `LANG`.
pub const LANG: EnvVar = EnvVar::new(
    "LANG",
    "Locale forwarded to scripts, shared-library git and Orbit callbacks when set.",
);

/// `LC_ALL`.
pub const LC_ALL: EnvVar = EnvVar::new(
    "LC_ALL",
    "Locale override forwarded to Orbit callbacks when set.",
);

/// `TMPDIR`.
pub const TMPDIR: EnvVar = EnvVar::new(
    "TMPDIR",
    "Temporary directory forwarded to Orbit callbacks when set.",
);

/// `TZ`.
pub const TZ: EnvVar = EnvVar::new(
    "TZ",
    "Time zone forwarded to scripts and Orbit callbacks when set.",
);

/// `XDG_CONFIG_HOME`.
pub const XDG_CONFIG_HOME: EnvVar = EnvVar::new(
    "XDG_CONFIG_HOME",
    "Config directory forwarded to `gh` so it can find its host and account.",
);

/// `GH_TOKEN`.
pub const GH_TOKEN: EnvVar = EnvVar::new(
    "GH_TOKEN",
    "Token forwarded to `gh` when set. Office does not record the value.",
);

/// `GH_HOST`.
pub const GH_HOST: EnvVar = EnvVar::new("GH_HOST", "GitHub host forwarded to `gh` when set.");

/// `SSH_AUTH_SOCK`.
pub const SSH_AUTH_SOCK: EnvVar = EnvVar::new(
    "SSH_AUTH_SOCK",
    "SSH agent socket forwarded to shared-library git when set.",
);

/// `ORBIT_ROOT`.
pub const ORBIT_ROOT: EnvVar = EnvVar::new(
    "ORBIT_ROOT",
    "Orbit data root, forwarded to callbacks when set.",
);

/// `ORBIT_REGISTRY_ROOT`.
pub const ORBIT_REGISTRY_ROOT: EnvVar = EnvVar::new(
    "ORBIT_REGISTRY_ROOT",
    "Orbit registry root, forwarded to callbacks when set.",
);

/// `ORBIT_WORKSPACE`.
pub const ORBIT_WORKSPACE: EnvVar = EnvVar::new(
    "ORBIT_WORKSPACE",
    "Orbit workspace selector, forwarded to callbacks when set.",
);

/// `ORBIT_WORKTREE_ROOT`.
pub const ORBIT_WORKTREE_ROOT: EnvVar = EnvVar::new(
    "ORBIT_WORKTREE_ROOT",
    "Orbit worktree root, forwarded to callbacks when set.",
);

/// `ORBIT_MANAGED_RUN_CONTEXT`.
pub const ORBIT_MANAGED_RUN_CONTEXT: EnvVar = EnvVar::new(
    "ORBIT_MANAGED_RUN_CONTEXT",
    "Set when the caller is a managed Orbit run. Forwarded to callbacks when set.",
);

/// `ORBIT_AGENT_NAME`.
pub const ORBIT_AGENT_NAME: EnvVar = EnvVar::new(
    "ORBIT_AGENT_NAME",
    "Calling agent name, forwarded to callbacks when set.",
);

/// `ORBIT_AGENT_MODEL`.
pub const ORBIT_AGENT_MODEL: EnvVar = EnvVar::new(
    "ORBIT_AGENT_MODEL",
    "Calling agent model, forwarded to callbacks when set.",
);

/// `ORBIT_SESSION_ID`.
pub const ORBIT_SESSION_ID: EnvVar = EnvVar::new(
    "ORBIT_SESSION_ID",
    "Calling session id, forwarded to callbacks when set.",
);

/// `ORBIT_TASK_ID`.
pub const ORBIT_TASK_ID: EnvVar = EnvVar::new(
    "ORBIT_TASK_ID",
    "Calling task id, forwarded to callbacks when set.",
);

/// `ORBIT_ACTIVE_TASK_ID`.
pub const ORBIT_ACTIVE_TASK_ID: EnvVar = EnvVar::new(
    "ORBIT_ACTIVE_TASK_ID",
    "Active task id, forwarded to callbacks when set.",
);

/// `ORBIT_SCRATCH_DIR`.
pub const ORBIT_SCRATCH_DIR: EnvVar = EnvVar::new(
    "ORBIT_SCRATCH_DIR",
    "Orbit scratch directory, forwarded to callbacks when set.",
);

/// `ORBIT_STEP_INDEX`.
pub const ORBIT_STEP_INDEX: EnvVar = EnvVar::new(
    "ORBIT_STEP_INDEX",
    "Managed-run step index, forwarded to callbacks when set.",
);

/// `ORBIT_TASK_ACTOR_KIND`.
pub const ORBIT_TASK_ACTOR_KIND: EnvVar = EnvVar::new(
    "ORBIT_TASK_ACTOR_KIND",
    "Whether the caller is a person or an agent, forwarded to callbacks when set.",
);

/// `ORBIT_PLUGIN`.
pub const ORBIT_PLUGIN: EnvVar = EnvVar::new(
    "ORBIT_PLUGIN",
    "Plugin name for this call, forwarded to callbacks when set.",
);

/// `ORBIT_PLUGIN_CALLBACK_FD`.
pub const ORBIT_PLUGIN_CALLBACK_FD: EnvVar = EnvVar::new(
    "ORBIT_PLUGIN_CALLBACK_FD",
    "Descriptor Orbit opened for callback authentication. Forwarded by name; Office does not read the descriptor.",
);

/// `ORBIT_PLUGIN_BROKER`.
pub const ORBIT_PLUGIN_BROKER: EnvVar = EnvVar::new(
    "ORBIT_PLUGIN_BROKER",
    "Plugin broker address, forwarded to callbacks when set.",
);

/// Every variable the office program reads, in usage-table order.
///
/// No flag overrides one of these. Child allowlists are subsets of this list.
pub const ENV_VARS: &[EnvVar] = &[
    ORBIT_BIN,
    ORBIT_RUN_ID,
    PATH,
    HOME,
    LANG,
    LC_ALL,
    TMPDIR,
    TZ,
    XDG_CONFIG_HOME,
    GH_TOKEN,
    GH_HOST,
    SSH_AUTH_SOCK,
    ORBIT_ROOT,
    ORBIT_REGISTRY_ROOT,
    ORBIT_WORKSPACE,
    ORBIT_WORKTREE_ROOT,
    ORBIT_MANAGED_RUN_CONTEXT,
    ORBIT_AGENT_NAME,
    ORBIT_AGENT_MODEL,
    ORBIT_SESSION_ID,
    ORBIT_TASK_ID,
    ORBIT_ACTIVE_TASK_ID,
    ORBIT_SCRATCH_DIR,
    ORBIT_STEP_INDEX,
    ORBIT_TASK_ACTOR_KIND,
    ORBIT_PLUGIN,
    ORBIT_PLUGIN_CALLBACK_FD,
    ORBIT_PLUGIN_BROKER,
];

/// `GH_PROMPT_DISABLED`. Office sets it on `gh`; it is not read.
pub const GH_PROMPT_DISABLED: EnvVar = EnvVar::new(
    "GH_PROMPT_DISABLED",
    "Set on `gh` so a missing credential fails instead of prompting.",
)
.with_default("`1`");

/// `ORBIT_PLUGIN_CALLBACK`. Office sets it on callback children; it is not read.
pub const ORBIT_PLUGIN_CALLBACK: EnvVar = EnvVar::new(
    "ORBIT_PLUGIN_CALLBACK",
    "Set on Orbit callback children so a missing descriptor is refused instead of treated as a user command.",
)
.with_default("`descriptor-required`");

/// `GIT_TERMINAL_PROMPT`. Office sets it on git children; it is not read.
pub const GIT_TERMINAL_PROMPT: EnvVar = EnvVar::new(
    "GIT_TERMINAL_PROMPT",
    "Set on git children so a missing credential fails instead of prompting.",
)
.with_default("`0`");

/// Value of [`GIT_TERMINAL_PROMPT`] on every git child.
pub const GIT_TERMINAL_PROMPT_VALUE: &str = "0";

/// `GIT_CONFIG_NOSYSTEM`. Office sets it on Library git; it is not read.
pub const GIT_CONFIG_NOSYSTEM: EnvVar = EnvVar::new(
    "GIT_CONFIG_NOSYSTEM",
    "Set on Library git so system git config is ignored.",
)
.with_default("`1`");

/// `GIT_CONFIG_GLOBAL`. Office sets it on Library git; it is not read.
pub const GIT_CONFIG_GLOBAL: EnvVar = EnvVar::new(
    "GIT_CONFIG_GLOBAL",
    "Set on Library git so the user git config is ignored.",
)
.with_default("`/dev/null`");

/// `GIT_LITERAL_PATHSPECS`. Office sets it on Library git; it is not read.
pub const GIT_LITERAL_PATHSPECS: EnvVar = EnvVar::new(
    "GIT_LITERAL_PATHSPECS",
    "Set on Library git so pathspecs are literal.",
)
.with_default("`1`");

/// `GIT_INDEX_FILE`. Office sets it on Library git when a scaffold index is in use.
pub const GIT_INDEX_FILE: EnvVar = EnvVar::new(
    "GIT_INDEX_FILE",
    "Set on Library git to the scaffold index for one command.",
);

/// `UV_CACHE_DIR`. Office sets it on script runs; it is not read.
pub const UV_CACHE_DIR: EnvVar = EnvVar::new(
    "UV_CACHE_DIR",
    "Set on script runs to the plugin dependency cache.",
);

/// `UV_PYTHON_DOWNLOADS`. Office sets it on script runs; it is not read.
pub const UV_PYTHON_DOWNLOADS: EnvVar = EnvVar::new(
    "UV_PYTHON_DOWNLOADS",
    "Set on script runs so `uv` does not download Python.",
)
.with_default("`never`");

/// `GIT_AUTHOR_NAME`. Office sets it on a Library scaffold commit; it is not read.
pub const GIT_AUTHOR_NAME: EnvVar = EnvVar::new(
    "GIT_AUTHOR_NAME",
    "Author name Office sets on a Library scaffold commit.",
);

/// `GIT_AUTHOR_EMAIL`. Office sets it on a Library scaffold commit; it is not read.
pub const GIT_AUTHOR_EMAIL: EnvVar = EnvVar::new(
    "GIT_AUTHOR_EMAIL",
    "Author email Office sets on a Library scaffold commit.",
);

/// `GIT_COMMITTER_NAME`. Office sets it on a Library scaffold commit; it is not read.
pub const GIT_COMMITTER_NAME: EnvVar = EnvVar::new(
    "GIT_COMMITTER_NAME",
    "Committer name Office sets on a Library scaffold commit.",
);

/// `GIT_COMMITTER_EMAIL`. Office sets it on a Library scaffold commit; it is not read.
pub const GIT_COMMITTER_EMAIL: EnvVar = EnvVar::new(
    "GIT_COMMITTER_EMAIL",
    "Committer email Office sets on a Library scaffold commit.",
);

/// Names Office sets on a child and does not read. Not part of [`ENV_VARS`].
pub const CHILD_SETTINGS: &[EnvVar] = &[
    GH_PROMPT_DISABLED,
    ORBIT_PLUGIN_CALLBACK,
    GIT_TERMINAL_PROMPT,
    GIT_CONFIG_NOSYSTEM,
    GIT_CONFIG_GLOBAL,
    GIT_LITERAL_PATHSPECS,
    GIT_INDEX_FILE,
    UV_CACHE_DIR,
    UV_PYTHON_DOWNLOADS,
    GIT_AUTHOR_NAME,
    GIT_AUTHOR_EMAIL,
    GIT_COMMITTER_NAME,
    GIT_COMMITTER_EMAIL,
];

/// The Markdown table of [`ENV_VARS`]: name, meaning, default and overriding
/// flag. An absent default or flag is `—`. `README.md` holds this table.
#[must_use]
pub fn env_table() -> String {
    let header = "| Variable | Meaning | Default | Flag |\n|---|---|---|---|";
    let rows = ENV_VARS.iter().map(|var| {
        format!(
            "| `{}` | {} | {} | {} |",
            var.name(),
            cell(var.meaning()),
            var.default().map_or_else(|| "—".to_owned(), cell),
            var.flag()
                .map_or_else(|| "—".to_owned(), |flag| format!("`{}`", cell(flag))),
        )
    });
    std::iter::once(header.to_owned())
        .chain(rows)
        .collect::<Vec<_>>()
        .join("\n")
}

/// `text` safe inside a table cell: a `|` escaped, and a line break written
/// as `<br>`, so a declaration stays on one row.
fn cell(text: &str) -> String {
    text.replace('|', "\\|")
        .replace("\r\n", "<br>")
        .replace(['\n', '\r'], "<br>")
}
