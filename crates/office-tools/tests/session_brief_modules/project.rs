use super::*;

#[test]
fn stored_handoffs_lead_no_project_section() {
    let l = FakeLibrary::initialized();
    let add = |spec: &str| one(&l, spec);
    add("src-a|2608|project-a/claude|09 handoff: A handoff for ORB-111.\n");
    add("src-b|2708|project-b/codex|09 handoff: B handoff — for ORB-222.\n");
    let response = brief_empty(l, json!({"project": "project-a", "orchestrator": "claude"}));
    assert!(section(&response, "handoff").is_none(), "{response}");
    assert!(section(&response, "other_sessions").is_none(), "{response}");
}

#[test]
fn a_project_without_an_scr_has_no_handoff_section() {
    let l = FakeLibrary::initialized();
    let add = |spec: &str| one(&l, spec);
    add("src-a-old|2608|project-a/claude|09 handoff: Older A handoff.\n");
    add("src-a-new|2708|project-a/claude|09 decision: New A decision, no handoff.\n");
    let response = brief_empty(l, json!({"project": "project-a", "orchestrator": "claude"}));
    assert!(section(&response, "handoff").is_none(), "{response}");
    assert_eq!(items(&response, "since")[0]["id"], "src-a-new");
}

#[test]
fn two_orchestrators_in_one_project_have_no_legacy_handoffs() {
    let l = FakeLibrary::initialized();
    let add = |spec: &str| one(&l, spec);
    add("src-claude|2608|project-a/claude|09 handoff: Claude thread for ORB-111.\n");
    add("src-codex|2708|project-a/codex|09 handoff: Codex thread for ORB-222.\n");
    let response = brief_empty(l, json!({"project": "project-a", "orchestrator": "claude"}));
    assert!(section(&response, "handoff").is_none(), "{response}");
    assert!(section(&response, "other_sessions").is_none(), "{response}");
}

#[test]
fn since_is_scoped_to_the_project_and_no_project_keeps_todays_output() {
    let build = || {
        let l = FakeLibrary::initialized();
        let add = |spec: &str| one(&l, spec);
        add("src-a|2608|project-a/claude|09 handoff: A handoff for ORB-111.\n");
        add("src-b|2708|project-b/codex|09 handoff: B handoff for ORB-222.\n");
        fixture(l, json!([done("finished-between", "2026-10-26T12:00:00Z")]))
    };
    let (ports, _, _) = build();
    let scoped = brief(
        &ports,
        json!({"project": "project-a", "orchestrator": "claude"}),
    );
    assert_eq!(items(&scoped, "since")[0]["id"], "src-a");
    assert_eq!(items(&scoped, "since")[0]["time"], "2026-10-26T09:00:00Z");
    // Work finished after project A's last session counts as since then.
    expect_ids(&scoped, "agents_working_on|finished-between");
    let (ports, _, _) = build();
    let unscoped = brief(&ports, json!({}));
    assert!(section(&unscoped, "handoff").is_none(), "{unscoped}");
    assert_eq!(items(&unscoped, "since")[0]["id"], "src-b");
    assert!(section(&unscoped, "other_sessions").is_none());
    assert!(items(&unscoped, "agents_working_on").is_empty());
}

#[test]
fn other_sessions_never_lists_legacy_threads() {
    let l = FakeLibrary::initialized();
    let add = |spec: &str| one(&l, spec);
    add("src-a|2708|project-a/claude|09 handoff: A handoff for ORB-111.\n");
    for n in 0..7 {
        let row =
            format!("src-other-{n}|2608|project-x{n}/codex|09 handoff: Other {n} for ORB-30{n}.\n");
        one(&l, &row);
    }
    let response = brief_empty(l, json!({"project": "project-a", "orchestrator": "claude"}));
    assert!(section(&response, "other_sessions").is_none(), "{response}");
    assert!(section(&response, "handoff").is_none(), "{response}");
}

fn globals_library() -> FakeLibrary {
    let l = FakeLibrary::initialized();
    let add = |spec: &str| one(&l, spec);
    add(
        "src-a|3008|orbit-office/claude|09 handoff: (global) Upgrade orbit to 0.9 on every host.\n09:01 handoff: (global until 2026-10-31T00:00:00Z) Drain paused until Friday.\n09:02 handoff: (global) Orbit defect: rerun drains with --resume.\n09:03 handoff: (global) Local scope note.\n09:04 resolved: #L4 closed here.\n09:05 handoff: Office next: ship the brief.\n",
    );
    add(
        "src-b|3010|orbit/claude|10:01 resolved: src-a#L3 — fixed in orbit 0.9.1.\n10:02 resolved: src-a#L30 is another entry.\n10:03 handoff: Orbit next: cut 0.9.2.\n",
    );
    l
}

#[test]
fn stored_global_handoffs_reach_no_project() {
    for project in ["orbit-office", "orbit"] {
        let response = brief_at_empty(
            globals_library(),
            "2026-10-30T12:00:00Z",
            json!({"project": project, "orchestrator": "claude"}),
        );
        assert!(section(&response, "global").is_none(), "{response}");
        assert!(section(&response, "handoff").is_none(), "{response}");
        assert!(section(&response, "other_sessions").is_none(), "{response}");
    }
    let response = brief_at_empty(globals_library(), "2026-11-01T00:00:00Z", json!({}));
    assert!(section(&response, "global").is_none(), "{response}");
    assert!(section(&response, "handoff").is_none(), "{response}");
}

#[test]
fn stored_globals_are_never_listed_or_capped() {
    let l = FakeLibrary::initialized();
    let add = |spec: &str| one(&l, spec);
    let globals: String = (0..7)
        .map(|n| format!("0{n}:00 handoff: (global) Global note {n}.\n"))
        .collect();
    ps(&l, "src-g", "2900", "orbit/claude", &globals);
    add(
        "src-p|3000|orbit-office/claude|01 handoff: Next: follow src-g#L1 and src-g#L7 before shipping.\n",
    );
    let response = noon_brief(
        l,
        json!({"project": "orbit-office", "orchestrator": "claude"}),
    );
    assert!(section(&response, "handoff").is_none(), "{response}");
    assert!(section(&response, "global").is_none(), "{response}");
}

#[test]
fn session_start_modes_list_no_legacy_projects() {
    let manual = mode_library("manual");
    write_office_orbit(&manual);
    let input = json!({"project": "orbit-office", "orchestrator": "claude", "session_start": true});
    let response = noon_brief(manual, input.clone());
    assert!(section(&response, "handoff").is_none(), "{response}");
    assert!(section(&response, "global").is_none(), "{response}");
    assert!(section(&response, "projects").is_none(), "{response}");
    let auto = FakeLibrary::initialized();
    write_office_orbit(&auto);
    let response = noon_brief(auto, input);
    assert!(section(&response, "handoff").is_none(), "{response}");
    assert!(section(&response, "projects").is_none(), "{response}");
    // Mode governs only the SessionStart brief: explicit request likewise
    // finds no handoff without an SCR.
    let manual = mode_library("manual");
    write_office_orbit(&manual);
    let response = noon_brief(
        manual,
        json!({"project": "orbit-office", "orchestrator": "claude"}),
    );
    assert!(section(&response, "handoff").is_none(), "{response}");
}

#[test]
fn auto_without_a_project_falls_back_to_the_open_assignment_or_to_manual_output() {
    let write = |l: &FakeLibrary| {
        one(
            l,
            "src-orbit|3000|orbit/claude|01 handoff: ORB-77: next, land the drain fix.\n",
        );
        one(
            l,
            "src-office|3002|orbit-office/claude|03 handoff: Office next.\n",
        );
    };
    // The caller's open assignment names the thread's project.
    let l = FakeLibrary::initialized();
    write(&l);
    let (ports, orbit) = at(
        l,
        "2026-10-30T12:00:00Z",
        vec![
            Ok(json!({"id":"ORB-77","status":"in-progress"})),
            empty_tasks(),
        ],
    );
    let input = json!({"orchestrator": "claude", "session_start": true, "task": "ORB-77"});
    // The assignment fallback reads SCR Next citations only: a legacy
    // handoff citing the task no longer names its project.
    let response = brief(&ports, input.clone());
    assert!(section(&response, "handoff").is_none(), "{response}");
    assert!(section(&response, "projects").is_none(), "{response}");
    assert_eq!(orbit.calls()[0].input["id"], "ORB-77");
    // A finished, unknown or unreadable assignment falls back to manual.
    for reply in [
        Ok(json!({"id":"ORB-77","status":"done"})),
        Err(office_core::Error::OrbitUnavailable),
    ] {
        let l = FakeLibrary::initialized();
        write(&l);
        let response = brief_at(
            l,
            "2026-10-30T12:00:00Z",
            vec![reply, empty_tasks()],
            input.clone(),
        );
        assert!(section(&response, "handoff").is_none(), "{response}");
        assert!(section(&response, "projects").is_none(), "{response}");
    }
    // No assignment at all: manual output, and no Orbit task lookup.
    let l = FakeLibrary::initialized();
    write(&l);
    let (ports, orbit) = at(l, "2026-10-30T12:00:00Z", vec![empty_tasks()]);
    let response = brief(
        &ports,
        json!({"orchestrator": "claude", "session_start": true}),
    );
    assert!(section(&response, "handoff").is_none(), "{response}");
    assert!(section(&response, "projects").is_none(), "{response}");
    assert_eq!(orbit.calls().len(), 1);
    // `task` is only the SessionStart fallback.
    let (ports, _) = at(FakeLibrary::initialized(), "2026-10-30T12:00:00Z", vec![]);
    let response = call(&ports, json!({"task": "ORB-77"}));
    assert_eq!(response["error"]["code"], "invalid_argument", "{response}");
}

#[test]
fn handoffs_view_returns_the_merged_handoff_or_the_projects_without_task_reads() {
    let l = office_orbit_library();
    let (ports, orbit) = at(l, "2026-10-30T12:00:00Z", vec![]);
    let response = brief(
        &ports,
        json!({"view": "handoffs", "project": "orbit", "orchestrator": "claude"}),
    );
    assert_eq!(response["output"], json!({"sections":[]}), "{response}");
    let response = brief(&ports, json!({"view": "handoffs"}));
    assert_eq!(response["output"], json!({"sections":[]}), "{response}");
    assert!(orbit.calls().is_empty(), "the handoff view reads no tasks");
    for input in [
        json!({"view": "handoffs", "session_start": true}),
        json!({"view": "everything"}),
    ] {
        let response = call(&ports, input);
        assert_eq!(response["error"]["code"], "invalid_argument", "{response}");
    }
}
