//! =============================================================================
//! PLC Ladder Simulator Pro — Tauri v2 application library entry.
//! =============================================================================
#![forbid(unsafe_code)]
#![cfg_attr(
    not(test),
    deny(clippy::unwrap_used, clippy::expect_used, clippy::indexing_slicing)
)]

mod audit;
mod autostart;
mod close_guard;
mod commands;
mod desktop;
#[cfg(all(feature = "dev-mcp", debug_assertions))]
mod dev_mcp;
mod fault;
mod files;
mod github;
mod industrial_mcp;
mod keychain;
mod logbuf;
mod one_instance;
mod plc;
mod plcopen;
mod policy;
mod retain;
mod s7;
mod stamp;
mod storage;
mod support;
mod tia;
mod updates;
#[cfg(windows)]
mod windows;
mod xlsx;

use audit::AuditTrail;
use close_guard::{CloseDecision, CloseGuard, CLOSE_REQUESTED_EVENT};
use commands::AppState;
use industrial_mcp::{McpController, Workshop};
use plc::compiler::{compile, demo_program};
use plc::engine::{PlcEngine, ScanEvents};
use plc::memory::PlcMemory;
use plc::modbus::ModbusController;
use plc::modbus_map::ModbusMap;
use plc::symbols::SymbolTable;
use std::sync::Arc;
use std::time::Instant;
use tauri::{AppHandle, Emitter, Manager, RunEvent, Runtime, WindowEvent};
use tracing::{error, info};
use tracing_subscriber::{fmt, layer::SubscriberExt, util::SubscriberInitExt, EnvFilter};

/// The application is closing. The process ends right after this, without any
/// `Drop`, so everything that runs is ended here, and what still waits for the audit
/// trail is recorded. Every step does nothing the second time: an installer of Windows
/// asks for this before the end of the event loop does.
fn on_exit<R: Runtime>(app: &AppHandle<R>) {
    if let Some(state) = app.try_state::<AppState>() {
        // Before the stop, which takes its time; the values stay as they are then.
        if let Some(retention) = app.try_state::<retain::Retention>() {
            retention.end(true);
        }
        state.engine.stop();
        state.s7.unload();
        // Clients go before the trail ends: each may still have something to record.
        state.modbus.shut_down();
        state.mcp.shut_down();
        state.audit.close();
    }
    info!("PLC Ladder Simulator Pro ends");
    support::close();
}

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    let filter = EnvFilter::try_from_default_env()
        .unwrap_or_else(|_| EnvFilter::new("info,plc_ladder_sim_lib=debug"));

    tracing_subscriber::registry()
        .with(filter)
        .with(industrial_mcp::sdk_log_filter())
        .with(fmt::layer().with_target(true).with_thread_ids(true))
        .with(logbuf::layer())
        .init();

    support::catch_crashes();
    info!(
        version = env!("CARGO_PKG_VERSION"),
        "PLC Ladder Simulator Pro starting"
    );

    let app = tauri::Builder::default()
        // The first of all: a second application must not touch the data.
        .plugin(one_instance::plugin())
        // On the builder, so the state exists before the first window does.
        .manage(CloseGuard::default())
        .manage(desktop::LastSaved::default())
        .manage(updates::Updates::default())
        .manage(retain::Retention::default())
        .plugin(tauri_plugin_updater::Builder::new().build())
        .on_window_event(|window, event| {
            let WindowEvent::CloseRequested { api, .. } = event else {
                return;
            };
            let guard = window.state::<CloseGuard>();
            if guard.on_close_requested(Instant::now()) == CloseDecision::Close {
                return;
            }
            api.prevent_close();
            // A minimized window would ask where nobody can see it.
            if let Err(e) = window.unminimize().and_then(|()| window.set_focus()) {
                error!(error = %e, "window not brought forward for the close question");
            }
            if let Err(e) = window.emit(CLOSE_REQUESTED_EVENT, ()) {
                error!(error = %e, "close request not sent to the window");
            }
        })
        .setup(|app| {
            keychain::belong_to(&app.config().identifier);
            let folder = app.path().app_log_dir().map_err(|e| e.to_string());
            if let Err(e) = folder.and_then(|f| support::open(&f).map_err(|e| e.to_string())) {
                error!(error = %e, "the log is only in memory");
            }
            #[cfg(target_os = "macos")]
            if let Err(e) = close_guard::replace_quit_item(app) {
                error!(error = %e, "default Quit kept: it does not ask about unsaved edits");
            }

            let memory = PlcMemory::new().into_arc();
            memory.set_cycle_ms(20);

            let engine = PlcEngine::new(Arc::clone(&memory));
            let audit = AuditTrail::new();
            let (log, image) = (Arc::clone(&audit), Arc::clone(&memory));
            engine.on_forces_released(move |forces| {
                let text = commands::forces_text(forces);
                log.record("system", "RELEASE_FORCE", text, image.program_hash());
            });
            let map = ModbusMap::new();
            let modbus =
                ModbusController::new(Arc::clone(&memory), Arc::clone(&map), Arc::clone(&audit));
            let symbols = SymbolTable::new();
            let mem_config = plc::memconfig::MemoryConfigStore::new();

            // Reads the log of earlier sessions, so that the hash chain
            // continues across restarts, and records a break it finds there.
            let (restored, log_state) = audit.open(
                app.path().app_data_dir().map_err(|e| e.to_string()),
                memory.program_hash(),
            );
            audit.write_in_background(keychain::audit_key);

            if let Ok(compiled) = compile(demo_program()) {
                engine.load_program(compiled);
            }

            audit.record(
                "system",
                "APPLICATION_START",
                format!("PLC Ladder Simulator Pro boot (restored={restored}, log={log_state})"),
                memory.program_hash(),
            );

            // Modbus is off by default. The user enables it in the Modbus TCP view, or
            // asks for it in the environment (`autostart.rs`).
            info!(
                port = modbus.status().port,
                "Modbus controller ready (disabled until started)"
            );

            let workshop = Workshop::new(
                Arc::clone(&engine),
                Arc::clone(&symbols),
                modbus.map(),
                Arc::clone(&mem_config),
                Arc::clone(&memory),
            );
            let tia = Arc::clone(&workshop.tia);
            let s7 = Arc::clone(&workshop.s7);
            let (ladder, window) = (Arc::clone(&engine), app.handle().clone());
            let (image, screen) = (Arc::clone(&memory), app.handle().clone());
            let _ = workshop.desk.set(industrial_mcp::Desk {
                modbus: Arc::clone(&modbus),
                start: Box::new(move || ladder.start(window.clone()).map_err(|e| e.to_string())),
                show: Box::new(move || screen.memory(&image.snapshot_ui())),
            });
            let mcp = McpController::new(
                Arc::clone(&memory),
                Arc::clone(&symbols),
                Arc::clone(&audit),
                workshop,
            );
            industrial_mcp::open(app.handle(), &mcp);

            match app.path().app_local_data_dir() {
                Ok(folder) => tia.open(folder),
                Err(e) => error!(error = %e, "no TIA Portal transfer: no data folder"),
            }
            app.manage(files::Files::default());
            let data = app.path().app_data_dir();
            match data.map(|data| github::GitHub::open(&data)) {
                Ok(Ok(github)) => drop(app.manage(Arc::new(github))),
                Ok(Err(e)) => error!(error = %e, "no GitHub: the connection was not prepared"),
                Err(e) => error!(error = %e, "no GitHub: no data folder"),
            }
            app.manage(AppState {
                s7,
                tia,
                mcp,
                memory,
                engine,
                audit,
                modbus,
                symbols,
                mem_config,
            });

            #[cfg(all(feature = "dev-mcp", debug_assertions))]
            dev_mcp::start_from_env(app.handle().clone());

            Ok(())
        })
        .invoke_handler(tauri::generate_handler![
            commands::update_program,
            commands::check_program,
            commands::grade_exercise,
            commands::load_demo_program,
            commands::start_simulation,
            commands::stop_simulation,
            commands::get_memory_snapshot,
            commands::get_status,
            commands::set_cycle_ms,
            commands::set_discrete_input,
            commands::set_coil,
            commands::set_holding_register,
            commands::set_memory_bit,
            commands::set_memory_word,
            commands::set_force_value,
            commands::release_force_value,
            commands::release_all_forces,
            commands::get_forces,
            commands::set_trace_points,
            commands::read_trace,
            commands::export_program_json,
            commands::import_program_json,
            commands::export_program_bytecode,
            commands::import_program_bytecode,
            commands::reset_memory,
            commands::export_audit_report,
            commands::get_audit_entries,
            commands::verify_audit_chain,
            commands::get_audit_status,
            commands::get_program,
            commands::get_active_elements,
            commands::get_symbols,
            commands::set_symbols,
            commands::upsert_symbol,
            commands::remove_symbol,
            commands::get_modbus_status,
            commands::start_modbus,
            commands::stop_modbus,
            commands::set_modbus_port,
            commands::set_modbus_write_enabled,
            commands::get_modbus_map,
            commands::set_modbus_map,
            commands::get_mcp_status,
            commands::start_mcp,
            commands::stop_mcp,
            commands::set_mcp_port,
            commands::add_mcp_client,
            commands::remove_mcp_client,
            commands::test_mcp,
            commands::get_mcp_proposals,
            commands::decide_mcp_proposal,
            commands::get_logs,
            commands::clear_logs,
            commands::get_start_notices,
            commands::get_autostart,
            commands::restore_retained,
            commands::log_window_error,
            commands::save_diagnostics,
            commands::get_memory_config,
            commands::set_memory_config,
            commands::get_app_info,
            commands::set_zoom,
            commands::set_language,
            commands::export_plcopen,
            commands::import_plcopen,
            commands::open_project_link,
            commands::save_text_file,
            commands::show_saved_file,
            commands::save_project_file,
            commands::load_project_file,
            commands::save_workspace_file,
            commands::load_workspace_file,
            commands::save_block_drafts,
            commands::load_block_drafts,
            commands::set_unsaved_changes,
            commands::discard_and_close,
            commands::check_update,
            commands::download_update,
            commands::install_update,
            tia::commands::tia_status,
            tia::commands::tia_inspect,
            tia::commands::tia_set_project,
            tia::commands::export_for_ai,
            tia::commands::tia_check,
            tia::commands::tia_preview,
            tia::commands::tia_export,
            tia::commands::tia_create,
            tia::commands::tia_import,
            tia::commands::tia_requests,
            tia::commands::tia_mirror,
            tia::commands::tia_mirror_index,
            tia::commands::tia_mirror_item,
            tia::commands::tia_mirror_cancel,
            tia::commands::tia_edit,
            tia::commands::tia_edit_all,
            tia::commands::tia_revert,
            tia::commands::tia_decide_import,
            tia::commands::tia_plan_blocks,
            tia::commands::tia_send_blocks,
            tia::commands::tia_tools,
            tia::commands::tia_mirror_table,
            tia::commands::tia_mirror_base,
            tia::commands::tia_take,
            tia::commands::tia_interfaces,
            tia::commands::tia_compare_online,
            tia::commands::tia_mirror_search,
            tia::commands::tia_mirror_problems,
            tia::commands::tia_mirror_tags,
            tia::commands::tia_mirror_panels,
            tia::commands::tia_mirror_alarms,
            commands::save_workbook,
            tia::commands::tia_mirror_calls,
            tia::commands::tia_mirror_uses,
            tia::commands::tia_pictures,
            tia::commands::tia_gsd,
            tia::commands::tia_save_gsd,
            commands::recent_files,
            commands::forget_recent_file,
            commands::pick_tia_project,
            commands::open_project_file,
            commands::write_project_file,
            tia::commands::tia_compare,
            tia::commands::tia_merge,
            tia::commands::tia_open_created,
            tia::commands::tia_side_by_side,
            tia::commands::tia_default_folder,
            tia::commands::tia_access,
            tia::commands::tia_add_access,
            tia::commands::leave_windows,
            tia::commands::tia_decide,
            s7::commands::s7_example,
            s7::commands::s7_load,
            s7::commands::s7_change,
            s7::commands::s7_trial,
            s7::commands::s7_unload,
            s7::commands::s7_status,
            s7::commands::s7_notes,
            s7::commands::s7_control,
            s7::commands::s7_settings,
            s7::commands::s7_read,
            s7::commands::s7_curves,
            s7::commands::s7_record,
            s7::commands::s7_recording,
            s7::commands::s7_write,
            s7::commands::s7_force,
            s7::commands::s7_release_all,
            s7::commands::s7_probes,
            s7::commands::s7_live,
            s7::commands::s7_plant,
            s7::commands::s7_plant_picture,
            s7::commands::s7_ask,
            s7::commands::s7_scene_offered,
            s7::commands::s7_scene_close,
            s7::commands::s7_scene_check,
            s7::commands::s7_scene_imported,
            s7::commands::s7_origins,
            s7::commands::s7_signals,
            s7::commands::s7_signal_map,
            s7::commands::s7_effects,
            s7::commands::s7_signal_confirmed,
            s7::commands::s7_plant_launch,
            s7::commands::s7_apply_set,
            s7::commands::s7_set_back,
            s7::commands::s7_set_approved,
            s7::commands::s7_plant_carry,
            s7::commands::s7_plant_trip,
            github::commands::github_status,
            github::commands::github_sign_in,
            github::commands::github_sign_in_tool,
            github::commands::github_device,
            github::commands::github_device_done,
            github::commands::github_device_stop,
            github::commands::github_sign_out,
            github::commands::github_repositories,
            github::commands::github_contents,
            github::commands::github_create,
            github::commands::github_connect,
            github::commands::github_commit,
            github::commands::github_push,
            github::commands::github_fetch,
            github::commands::github_merge,
            github::commands::github_accept,
            github::commands::github_history,
            github::commands::github_changes,
            github::commands::github_branches,
            github::commands::github_compare,
            github::commands::github_version,
            github::commands::github_visit,
            github::commands::github_arrive,
            github::commands::github_save_version,
            github::commands::github_arrived,
            github::commands::github_unlink,
            github::commands::github_page,
        ])
        .build(tauri::generate_context!());
    match app {
        // `Exit`, not `ExitRequested`: Quit from the Dock of macOS skips that one.
        Ok(app) => app.run(|app, event| {
            if let RunEvent::Exit = event {
                on_exit(app);
            }
        }),
        Err(e) => {
            // There is no window that could say it.
            error!(error = %e, "PLC Ladder Simulator Pro cannot start");
            support::close();
            rfd::MessageDialog::new()
                .set_level(rfd::MessageLevel::Error)
                .set_title("PLC Ladder Simulator Pro")
                .set_description(format!(
                    "Nie udało się uruchomić aplikacji.\nThe application cannot start.\n\n{e}"
                ))
                .show();
            std::process::exit(1);
        }
    }
}
