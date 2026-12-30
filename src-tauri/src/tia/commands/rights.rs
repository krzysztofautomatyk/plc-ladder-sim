//! The rights to TIA Portal.

use super::*;

/// Whether Windows lets this user reach TIA Portal.
#[tauri::command]
pub async fn tia_access<R: Runtime>(app: AppHandle<R>) -> CommandResult<Access> {
    run(app, |_, _| access::look()).await
}

/// Adds this user to the group; Windows asks for the consent of an administrator.
#[tauri::command]
pub async fn tia_add_access<R: Runtime>(app: AppHandle<R>) -> CommandResult<Access> {
    let handle = app.clone();
    let result = run(app, |_, _| {
        crate::tia::service::allowed()?;
        access::add()
    })
    .await;
    let state = handle.state::<AppState>();
    match (&result.data, &result.error) {
        (Some(access), _) => record(
            &state,
            "TIA_ACCESS_ADDED",
            format!("{} in {}", access.user, access::GROUP),
        ),
        (_, error) => record(
            &state,
            "TIA_ACCESS_FAILED",
            error.clone().unwrap_or_default(),
        ),
    }
    result
}
