//! Files of projects and of the workspace.

use super::*;

/// Saves an export in the Downloads folder of the user and gives where it is.
#[tauri::command(async)]
pub fn save_text_file<R: tauri::Runtime>(
    app: tauri::AppHandle<R>,
    name: String,
    content: String,
) -> CommandResult<SavedFile> {
    waiting(|| {
        let folder = app.path().download_dir().map_err(|e| e.to_string());
        let saved = folder.and_then(|folder| desktop::save(&folder, &name, &content));
        if let Ok(saved) = &saved {
            app.state::<LastSaved>().set(&saved.path);
        }
        answer(saved)
    })
}

/// Shows the file that was saved last in the file manager.
#[tauri::command]
pub fn show_saved_file(last: State<'_, LastSaved>) -> CommandResult<()> {
    answer(desktop::show(&last))
}

// ─── Project files ──────────────────────────────────────────────────────────

/// The project files and TIA Portal projects that were used last.
#[tauri::command(async)]
pub fn recent_files<R: tauri::Runtime>(app: tauri::AppHandle<R>) -> CommandResult<Vec<Recent>> {
    waiting(|| answer(files::recent(&app)))
}

#[tauri::command(async)]
pub fn forget_recent_file<R: tauri::Runtime>(
    app: tauri::AppHandle<R>,
    path: PathBuf,
) -> CommandResult<Vec<Recent>> {
    waiting(|| answer(files::forget(&app, &path)))
}

/// Shows the window of the system; `null` when the user gives up.
#[tauri::command]
pub async fn pick_tia_project<R: tauri::Runtime>(
    app: tauri::AppHandle<R>,
) -> CommandResult<Option<PathBuf>> {
    answer(files::pick_tia(&app).await)
}

/// Writes tables into an Excel workbook; a window of the system asks where.
#[tauri::command]
pub async fn save_workbook<R: tauri::Runtime>(
    app: tauri::AppHandle<R>,
    name: String,
    sheets: Vec<Sheet>,
) -> CommandResult<Option<PathBuf>> {
    let saved = files::save_workbook(&app, &name, &sheets).await;
    if let Ok(Some(path)) = &saved {
        app.state::<LastSaved>().set(path);
    }
    answer(saved)
}

/// Opens a project file that the user chooses, or one of the recent ones.
#[tauri::command]
pub async fn open_project_file<R: tauri::Runtime>(
    app: tauri::AppHandle<R>,
    path: Option<PathBuf>,
    import: bool,
) -> CommandResult<Option<Opened>> {
    let tia = Arc::clone(&app.state::<AppState>().tia);
    let opened = files::open(&app, &tia, path, import).await;
    if let Ok(Some(file)) = &opened {
        let state = app.state::<AppState>();
        let detail = format!("path={}", file.path.display());
        let hash = state.memory.program_hash();
        state
            .audit
            .record("operator", "OPEN_PROJECT_FILE", detail, hash);
    }
    answer(opened)
}

/// Writes the project into its file; a window of the system asks where when there is none.
#[tauri::command]
pub async fn write_project_file<R: tauri::Runtime>(
    app: tauri::AppHandle<R>,
    json: String,
    ask: Ask,
) -> CommandResult<Option<PathBuf>> {
    let tia = Arc::clone(&app.state::<AppState>().tia);
    let saved = files::save(&app, &tia, &json, ask).await;
    if let Ok(Some(path)) = &saved {
        let state = app.state::<AppState>();
        let detail = format!("path={}", path.display());
        let hash = state.memory.program_hash();
        state
            .audit
            .record("operator", "SAVE_PROJECT_FILE", detail, hash);
        app.state::<LastSaved>().set(path);
    }
    answer(saved)
}

/// Saves the whole project (program, tags, map, allocation, seeds, watch tables)
/// in the app data folder, so that it is restored on the next start.
#[tauri::command(async)]
pub fn save_project_file<R: tauri::Runtime>(
    app: tauri::AppHandle<R>,
    state: State<'_, AppState>,
    json: String,
) -> CommandResult<String> {
    waiting(|| {
        let saved = storage::save_project(&app, &json);
        if let Ok(path) = &saved {
            state.audit.record(
                "operator",
                "SAVE_PROJECT",
                format!("bytes={} path={path}", json.len()),
                state.memory.program_hash(),
            );
        }
        answer(saved)
    })
}

/// Returns the project JSON saved in the app data folder, if there is one.
#[tauri::command(async)]
pub fn load_project_file<R: tauri::Runtime>(
    app: tauri::AppHandle<R>,
) -> CommandResult<Option<String>> {
    waiting(|| answer(storage::load_project(&app)))
}

/// Saves the whole workspace catalog (projects, favorites, last project).
#[tauri::command(async)]
pub fn save_workspace_file<R: tauri::Runtime>(
    app: tauri::AppHandle<R>,
    state: State<'_, AppState>,
    json: String,
) -> CommandResult<String> {
    waiting(|| {
        let saved = storage::save_workspace(&app, &json);
        if let Ok(path) = &saved {
            state.audit.record(
                "operator",
                "SAVE_WORKSPACE",
                format!("bytes={} path={path}", json.len()),
                state.memory.program_hash(),
            );
        }
        answer(saved)
    })
}

/// Returns the saved workspace catalog, restoring its backup after damage.
#[tauri::command(async)]
pub fn load_workspace_file<R: tauri::Runtime>(
    app: tauri::AppHandle<R>,
) -> CommandResult<Option<String>> {
    waiting(|| answer(storage::load_workspace(&app)))
}

/// Keeps what is typed in S7 blocks and not applied yet. Without an entry in the audit
/// trail: it comes every few seconds and changes neither the project nor the simulation.
#[tauri::command(async)]
pub fn save_block_drafts<R: tauri::Runtime>(
    app: tauri::AppHandle<R>,
    json: String,
) -> CommandResult<()> {
    waiting(|| answer(storage::save_drafts(&app, &json)))
}

/// The drafts that the last run has left behind.
#[tauri::command(async)]
pub fn load_block_drafts<R: tauri::Runtime>(
    app: tauri::AppHandle<R>,
) -> CommandResult<Option<String>> {
    waiting(|| answer(storage::load_drafts(&app)))
}
