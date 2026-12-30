//! Every command is sorted: it changes state and is recorded, or it does not.

/// Commands that change the state of the simulator: each one leaves an entry and
/// has a test of the change.
const STATE_CHANGING: [&str; 40] = [
    "tia_add_access",
    "leave_windows",
    "update_program",
    "load_demo_program",
    "import_program_json",
    "import_program_bytecode",
    "start_simulation",
    "stop_simulation",
    "reset_memory",
    "set_cycle_ms",
    "set_discrete_input",
    "set_coil",
    "set_holding_register",
    "set_memory_bit",
    "set_memory_word",
    "set_force_value",
    "release_force_value",
    "release_all_forces",
    "set_symbols",
    "upsert_symbol",
    "remove_symbol",
    "start_modbus",
    "stop_modbus",
    "set_modbus_port",
    "set_modbus_write_enabled",
    "set_modbus_map",
    "start_mcp",
    "stop_mcp",
    "set_mcp_port",
    "add_mcp_client",
    "remove_mcp_client",
    "decide_mcp_proposal",
    "set_memory_config",
    "clear_logs",
    "install_update",
    "tia_export",
    "tia_send_blocks",
    "tia_create",
    "tia_import",
    "tia_decide",
];

/// The other commands: they read, export, or act on the window only.
const OTHER: [&str; 137] = [
    "github_status",
    "github_sign_in",
    "github_sign_in_tool",
    "github_device",
    "github_device_done",
    "github_device_stop",
    "github_sign_out",
    "github_repositories",
    "github_create",
    "github_connect",
    "github_commit",
    "github_push",
    "github_fetch",
    "github_merge",
    "github_accept",
    "github_history",
    "github_changes",
    "github_branches",
    "github_compare",
    "github_version",
    "github_arrive",
    "github_arrived",
    "github_unlink",
    "github_page",
    "s7_apply_set",
    "s7_set_back",
    "s7_set_approved",
    "export_for_ai",
    "s7_plant_launch",
    "tia_edit",
    "tia_revert",
    "tia_plan_blocks",
    "s7_plant",
    "s7_plant_picture",
    "s7_ask",
    "s7_scene_offered",
    "s7_scene_close",
    "tia_decide_import",
    "s7_scene_check",
    "s7_scene_imported",
    "s7_origins",
    "s7_signals",
    "s7_signal_map",
    "s7_effects",
    "s7_signal_confirmed",
    "s7_plant_carry",
    "s7_plant_trip",
    "grade_exercise",
    "s7_example",
    "s7_load",
    "s7_unload",
    "s7_status",
    "s7_notes",
    "s7_control",
    "s7_settings",
    "s7_read",
    "s7_write",
    "s7_force",
    "s7_release_all",
    "s7_probes",
    "s7_live",
    "tia_tools",
    "tia_mirror_table",
    "tia_mirror_base",
    "tia_take",
    "tia_interfaces",
    "tia_compare_online",
    "tia_mirror_cancel",
    "tia_mirror_search",
    "tia_mirror_problems",
    "tia_mirror_tags",
    "tia_mirror_panels",
    "tia_mirror_alarms",
    "save_workbook",
    "save_diagnostics",
    "tia_mirror_calls",
    "tia_mirror_uses",
    "tia_pictures",
    "tia_gsd",
    "tia_save_gsd",
    "recent_files",
    "forget_recent_file",
    "pick_tia_project",
    "open_project_file",
    "write_project_file",
    "tia_side_by_side",
    "tia_mirror",
    "tia_mirror_index",
    "tia_mirror_item",
    "tia_compare",
    "tia_merge",
    "tia_open_created",
    "tia_default_folder",
    "tia_access",
    "check_program",
    "get_memory_snapshot",
    "get_status",
    "get_forces",
    "set_trace_points",
    "read_trace",
    "export_program_json",
    "export_program_bytecode",
    "export_audit_report",
    "get_audit_entries",
    "verify_audit_chain",
    "get_audit_status",
    "get_program",
    "get_active_elements",
    "get_symbols",
    "get_modbus_status",
    "get_modbus_map",
    "get_mcp_status",
    "test_mcp",
    "get_mcp_proposals",
    "get_app_info",
    "get_start_notices",
    "log_window_error",
    "set_zoom",
    "open_project_link",
    "save_text_file",
    "show_saved_file",
    "save_project_file",
    "load_project_file",
    "save_workspace_file",
    "load_workspace_file",
    "get_logs",
    "get_memory_config",
    "set_unsaved_changes",
    "discard_and_close",
    "check_update",
    "download_update",
    "tia_status",
    "tia_inspect",
    "tia_set_project",
    "tia_check",
    "tia_preview",
    "tia_requests",
];

/// A new command has to be sorted into one of the two lists, so that nobody adds
/// one that changes the state without an audit entry.
#[test]
fn every_registered_command_is_sorted() {
    // Read from here: in `lib.rs` the test would find its own text.
    let lib = include_str!("../../lib.rs");
    let code: Vec<&str> = lib
        .lines()
        .map(|line| line.split_once("//").map_or(line, |(code, _)| code))
        .collect();
    let code = code.join("\n");
    let parts: Vec<&str> = code.split("generate_handler![").collect();
    assert_eq!(parts.len(), 2, "lib.rs must have one generate_handler![");
    let (list, _) = parts[1].split_once(']').expect("the end of the list");
    let mut registered: Vec<&str> = list
        .split(',')
        .map(str::trim)
        .filter(|element| !element.is_empty())
        .map(|element| {
            let name = element.strip_prefix("tia::").unwrap_or(element);
            let name = name.strip_prefix("s7::").unwrap_or(name);
            let name = name.strip_prefix("github::").unwrap_or(name);
            name.strip_prefix("commands::").unwrap_or_else(|| {
                panic!("`{element}` in generate_handler! is not a plain `commands::name`")
            })
        })
        .collect();
    let mut sorted: Vec<&str> = STATE_CHANGING.iter().chain(&OTHER).copied().collect();
    registered.sort_unstable();
    sorted.sort_unstable();

    for (place, names) in [("lib.rs", &registered), ("the two lists", &sorted)] {
        let twice: Vec<_> = names.windows(2).filter(|w| w[0] == w[1]).collect();
        assert!(twice.is_empty(), "named twice in {place}: {twice:?}");
    }
    let unsorted: Vec<_> = registered.iter().filter(|n| !sorted.contains(n)).collect();
    assert!(
        unsorted.is_empty(),
        "registered in lib.rs but in neither list: {unsorted:?}. Add each one to \
         STATE_CHANGING or OTHER. A command that changes the state also needs an \
         audit entry (`AuditTrail::record`) and a test of the change, the entry \
         and the refusal."
    );
    let gone: Vec<_> = sorted.iter().filter(|n| !registered.contains(n)).collect();
    assert!(
        gone.is_empty(),
        "in a list but not registered in lib.rs: {gone:?}"
    );
}
