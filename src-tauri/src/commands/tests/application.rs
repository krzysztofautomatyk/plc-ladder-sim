//! Report, MCP, updates and transfers.

use super::*;

/// The only test that empties the log buffer, which the whole process shares.
#[test]
fn clear_logs_is_recorded() {
    let app = app();
    let state = app.state::<AppState>();
    let marker = format!("line to clear {}", uuid::Uuid::new_v4());
    crate::logbuf::push_for_test(&marker);
    let kept = || {
        crate::logbuf::snapshot(usize::MAX, "trace")
            .iter()
            .any(|line| line.message == marker)
    };
    assert!(kept());

    let answer = clear_logs(app.state());

    assert!(answer.ok, "{:?}", answer.error);
    let removed = answer.data.unwrap();
    assert!(removed >= 1);
    assert!(!kept());
    assert_eq!(
        entries(&state),
        [operator("CLEAR_LOGS", &format!("removed={removed}"))]
    );
}

#[test]
fn exported_audit_report_answers_with_its_own_entry() {
    let app = app();
    let state = app.state::<AppState>();
    assert!(set_coil(app.state(), 5, true).ok);

    let answer = export_audit_report(app.state());

    assert!(answer.ok, "{:?}", answer.error);
    let report = answer.data.unwrap();
    let export = operator("EXPORT_AUDIT", "entries=1 valid=true");
    let last = report.entries.last().unwrap();
    assert_eq!(
        (&last.actor, &last.action, &last.detail),
        (&export.0, &export.1, &export.2)
    );
    assert_eq!(report.entry_count, 2);
    assert_eq!(report.entries.len(), 2);
    assert_eq!(entries(&state), [operator("SET_COIL", "Q5=true"), export]);
}

#[test]
fn mcp_commands_change_the_server_and_are_recorded() {
    let app = app();
    let state = app.state::<AppState>();
    let dir = std::env::temp_dir().join(format!("plc-mcp-{}", uuid::Uuid::new_v4()));
    state.mcp.open(dir.join("mcp_config.json"));
    let port = free_port();
    let all = || vec!["*".to_string()];

    assert!(!start_mcp(app.state()).ok);
    assert!(!set_mcp_port(app.state(), 0).ok);
    assert_eq!(set_mcp_port(app.state(), port).data.unwrap().port, port);
    let added = add_mcp_client(app.state(), "claude".into(), Role::Viewer, all(), 30);
    let token = added.data.unwrap().token;
    assert!(!add_mcp_client(app.state(), "claude".into(), Role::Viewer, all(), 30).ok);
    assert!(start_mcp(app.state()).data.unwrap().running);
    assert!(get_mcp_status(app.state()).data.unwrap().running);
    assert_eq!(test_mcp(app.state(), Some(token)).data.unwrap().len(), 8);
    assert!(!stop_mcp(app.state()).data.unwrap().running);
    assert!(!remove_mcp_client(app.state(), "nobody".into()).ok);
    let left = remove_mcp_client(app.state(), "claude".into())
        .data
        .unwrap();
    assert!(serde_json::to_value(&left).unwrap()["clients"] == serde_json::json!([]));
    std::fs::remove_dir_all(&dir).unwrap();

    let own: Vec<String> = entries(&state)
        .into_iter()
        .filter(|(actor, _, _)| actor == "operator")
        .map(|(_, action, _)| action)
        .collect();
    let expected = [
        "MCP_START_FAILED",
        "MCP_SET_PORT",
        "MCP_ADD_CLIENT",
        "MCP_START",
        "MCP_TEST",
        "MCP_STOP",
        "MCP_REMOVE_CLIENT",
    ];
    assert_eq!(own, expected);
}

#[test]
fn install_update_is_recorded() {
    let app = app();
    let state = app.state::<AppState>();
    let guard = app.state::<CloseGuard>();

    let done = install_with(&guard, &state, "1.0.0", Some("2.0.0".into()), || Ok(()));

    assert_eq!(done, Ok(()));
    assert_eq!(
        entries(&state),
        [operator("UPDATE_INSTALL", "from=1.0.0 to=2.0.0")]
    );
}

#[test]
fn failed_update_is_recorded() {
    let app = app();
    let state = app.state::<AppState>();
    let guard = app.state::<CloseGuard>();

    let done = install_with(&guard, &state, "1.0.0", Some("2.0.0".into()), || {
        Err("no rights".into())
    });

    assert_eq!(done, Err("no rights".into()));
    assert_eq!(
        entries(&state).last(),
        Some(&("system".into(), "UPDATE_FAILED".into(), "no rights".into()))
    );
}

#[test]
fn install_update_refusal_changes_nothing() {
    let app = app();
    let state = app.state::<AppState>();
    let guard = app.state::<CloseGuard>();
    let before = fingerprint(&state);
    let never = || -> Result<(), String> { panic!("the installer must not start") };

    assert!(install_with(&guard, &state, "1.0.0", None, never).is_err());
    guard.set_unsaved(true);
    assert!(install_with(&guard, &state, "1.0.0", Some("2.0.0".into()), never).is_err());

    assert_eq!(entries(&state), []);
    assert_eq!(fingerprint(&state), before);
}

/// Every attempt to change TIA Portal is in the log, also one that fails, and so is
/// what the user answers to an AI client.
#[test]
fn transfers_to_tia_portal_leave_an_entry() {
    use crate::tia::commands::{tia_create, tia_decide, tia_export, tia_import};
    use crate::tia::model::Project;
    use crate::tia::service::{CpuRef, Direction, NewTiaProject};
    let app = app();
    let handle = || app.handle().clone();
    // No TIA Portal has this version, so nothing outside is touched.
    let cpu = CpuRef {
        process_id: 1,
        version: 99,
        cpu: "PLC_1".into(),
    };
    let new = NewTiaProject {
        version: 99,
        folder: String::new(),
        name: "X".into(),
        cpu: "PLC_1".into(),
        order: "Y".into(),
    };
    let state = app.state::<AppState>();
    let last = || {
        let entry = state.audit.entries().last().cloned().unwrap();
        (entry.action, entry.detail)
    };
    let wait = tauri::async_runtime::block_on::<
        std::pin::Pin<Box<dyn std::future::Future<Output = CommandResult<serde_json::Value>>>>,
    >;
    let export = tia_export(
        handle(),
        Project::default(),
        cpu.clone(),
        "plan".into(),
        true,
        true,
    );
    assert!(!wait(Box::pin(export)).ok);
    assert_eq!(last().0, "TIA_EXPORT_FAILED");
    assert!(!wait(Box::pin(tia_create(handle(), Project::default(), new))).ok);
    assert_eq!(last().0, "TIA_CREATE_FAILED");
    assert!(!wait(Box::pin(tia_import(handle(), cpu.clone(), false))).ok);
    assert_eq!(last().0, "TIA_IMPORT_FAILED");

    let ask = || {
        let (title, text) = ("t".to_string(), "s".to_string());
        state
            .tia
            .ask("claude", Direction::ToTia, cpu.clone(), title, text)
    };
    let id = ask();
    assert!(tia_decide(app.state(), id.clone(), false, "nie".into()).ok);
    assert_eq!(last(), ("TIA_REQUEST_REJECTED".into(), id.clone()));
    // Decided once: a second answer is refused and leaves nothing.
    let entries = state.audit.entries().len();
    assert!(!tia_decide(app.state(), id, true, String::new()).ok);
    assert_eq!(state.audit.entries().len(), entries);
    let id = ask();
    assert!(tia_decide(app.state(), id.clone(), true, String::new()).ok);
    assert_eq!(last(), ("TIA_REQUEST_DONE".into(), id));
}

#[test]
fn windows_is_left_only_without_unsaved_edits() {
    use crate::tia::access::Leave;
    use crate::tia::commands::leave_with;
    let app = app();
    let (state, guard) = (app.state::<AppState>(), app.state::<CloseGuard>());
    let last = || state.audit.entries().last().cloned().unwrap().action;
    guard.set_unsaved(true);
    let never = |_| panic!("the computer would restart");
    assert!(leave_with(&state, &guard, Leave::Restart, never).is_err());
    guard.set_unsaved(false);
    leave_with(&state, &guard, Leave::Restart, |how| {
        assert_eq!(how, Leave::Restart);
        Ok(())
    })
    .unwrap();
    assert_eq!(last(), "LEAVE_WINDOWS");
    assert!(leave_with(&state, &guard, Leave::SignOut, |_| Err("no".into())).is_err());
    assert_eq!(last(), "LEAVE_WINDOWS_FAILED");
}
