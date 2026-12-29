//! What the tools do in the application.

use super::*;

/// A call that the app answers itself, without JavaScript.
#[derive(Debug, Clone, PartialEq)]
pub(super) enum AppCall {
    WindowState,
    WindowClose,
    WindowMinimize,
    WindowRestore,
    WindowFocus,
    WindowResize { width: u32, height: u32 },
    MenuList,
    MenuQuit,
    Logs { limit: usize, level: String },
    PlcState,
}

/// The window is looked up on every call, so a closed window is an error reply.
pub(super) fn webview_eval(app: AppHandle) -> EvalFn {
    Arc::new(move |script, callback| {
        let window = app
            .get_webview_window("main")
            .ok_or_else(|| "the main window is not available".to_string())?;
        window
            .eval_with_callback(script, callback)
            .map_err(|e| e.to_string())
    })
}

pub(super) fn app_control(app: AppHandle) -> AppFn {
    Arc::new(move |call| match call {
        AppCall::MenuList => {
            let menu = app.menu().ok_or("there is no menu")?;
            menu_items(menu.items().map_err(|e| e.to_string())?)
        }
        AppCall::MenuQuit => close_guard::request_quit(&app)
            .map(|()| Value::Null)
            .map_err(|e| e.to_string()),
        AppCall::Logs { limit, level } => {
            serde_json::to_value(logbuf::snapshot(limit, &level)).map_err(|e| e.to_string())
        }
        AppCall::PlcState => plc_state(&app),
        window_call => {
            let window = app
                .get_webview_window("main")
                .ok_or("the main window is not available")?;
            control_window(&window, &window_call).map_err(|e| e.to_string())
        }
    })
}

/// Every action answers with the state of the window after it, except `close`,
/// after which there may be no window.
fn control_window(window: &WebviewWindow, call: &AppCall) -> tauri::Result<Value> {
    match call {
        AppCall::WindowClose => return window.close().map(|()| Value::Null),
        AppCall::WindowMinimize => window.minimize()?,
        AppCall::WindowRestore => window.unminimize()?,
        AppCall::WindowFocus => window.set_focus()?,
        AppCall::WindowResize { width, height } => {
            window.set_size(LogicalSize::new(*width, *height))?;
        }
        _ => {}
    }
    let size = window
        .inner_size()?
        .to_logical::<u32>(window.scale_factor()?);
    Ok(json!({
        "title": window.title()?,
        "width": size.width,
        "height": size.height,
        "visible": window.is_visible()?,
        "minimized": window.is_minimized()?,
        "focused": window.is_focused()?,
    }))
}

fn menu_items(items: Vec<MenuItemKind<Wry>>) -> Result<Value, String> {
    let describe = |item: MenuItemKind<Wry>| {
        let (kind, text) = match &item {
            MenuItemKind::Submenu(menu) => {
                let items = menu_items(menu.items().map_err(|e| e.to_string())?)?;
                let text = menu.text().map_err(|e| e.to_string())?;
                return Ok(json!({"text": text, "items": items}));
            }
            MenuItemKind::MenuItem(own) => ("own", own.text()),
            MenuItemKind::Predefined(system) => ("system", system.text()),
            MenuItemKind::Check(check) => ("check", check.text()),
            MenuItemKind::Icon(icon) => ("icon", icon.text()),
        };
        Ok(json!({"text": text.map_err(|e| e.to_string())?, "kind": kind}))
    };
    items.into_iter().map(describe).collect()
}

fn plc_state(app: &AppHandle) -> Result<Value, String> {
    let state = app
        .try_state::<AppState>()
        .ok_or("the app is still starting")?;
    let snapshot = state.memory.snapshot();
    let outputs_on: Vec<usize> = snapshot
        .coils
        .iter()
        .enumerate()
        .filter_map(|(index, on)| on.then_some(index))
        .collect();
    Ok(json!({
        "run_state": snapshot.run_state,
        "scan_count": snapshot.scan_count,
        "cycle_ms": snapshot.cycle_ms,
        "program_hash": snapshot.program_hash,
        "fault_code": snapshot.fault_code,
        "fault_message": snapshot.fault_message,
        "outputs_on": outputs_on,
        "modbus": state.modbus.status(),
    }))
}
