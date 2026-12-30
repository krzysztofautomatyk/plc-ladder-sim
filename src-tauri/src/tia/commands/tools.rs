//! Tools, pictures and GSD files.

use super::*;

/// Lets TIA Portal read or write several things. Files need a folder, which is asked for.
#[tauri::command]
pub async fn tia_tools<R: Runtime>(
    app: AppHandle<R>,
    id: String,
    origin: Origin,
    what: Vec<String>,
    language: String,
) -> CommandResult<Option<ToolsDone>> {
    const FILES: [&str; 3] = ["aml", "texts", "archive"];
    if let Err(e) = crate::files::allow_tia(&app, &origin.path).await {
        return CommandResult::err(e);
    }
    let out = if what.iter().any(|w| FILES.contains(&w.as_str())) {
        match crate::files::pick_folder(
            &app,
            crate::files::said(
                "Folder na pliki z TIA Portal",
                "Folder for the files from TIA Portal",
            ),
        )
        .await
        {
            Ok(Some(folder)) => Some(folder),
            Ok(None) => return CommandResult::ok(None),
            Err(e) => return CommandResult::err(e),
        }
    } else {
        None
    };
    run(app, move |tia, stage| {
        tia.tools(&origin, &id, &what, &language, out.as_deref(), stage)
            .map(Some)
    })
    .await
}

#[tauri::command]
pub async fn tia_mirror_table<R: Runtime>(
    app: AppHandle<R>,
    id: String,
    key: String,
) -> CommandResult<Table> {
    run(app, move |tia, _| tia.table(&id, &key)).await
}

/// The present state becomes the one to compare with, for example after an acceptance.
#[tauri::command]
pub async fn tia_mirror_base<R: Runtime>(
    app: AppHandle<R>,
    id: String,
    key: String,
) -> CommandResult<Archived> {
    run(app, move |tia, _| tia.set_base(&id, &key)).await
}

/// Takes devices (AML) or texts (Excel) into the open project of TIA Portal, unsaved.
#[tauri::command]
pub async fn tia_take<R: Runtime>(
    app: AppHandle<R>,
    origin: Origin,
    what: String,
) -> CommandResult<Option<Value>> {
    let ending = if what == "aml" { "aml" } else { "xlsx" };
    let file = match crate::files::pick_file(
        &app,
        crate::files::said("Plik do TIA Portal", "File for TIA Portal"),
        ending,
    )
    .await
    {
        Ok(Some(file)) => file,
        Ok(None) => return CommandResult::ok(None),
        Err(e) => return CommandResult::err(e),
    };
    let handle = app.clone();
    let about = format!("what={what} file={}", file.display());
    let result = run(app, move |tia, stage| {
        tia.take(&origin, &what, &file, stage).map(Some)
    })
    .await;
    let outcome = if result.ok { "ok" } else { "refused" };
    let state = handle.state::<AppState>();
    record(&state, "TIA_TAKE", format!("{about} result={outcome}"));
    result
}

#[tauri::command]
pub async fn tia_interfaces<R: Runtime>(
    app: AppHandle<R>,
    origin: Origin,
) -> CommandResult<Vec<Interface>> {
    if let Err(e) = crate::files::allow_tia(&app, &origin.path).await {
        return CommandResult::err(e);
    }
    run(app, move |tia, stage| tia.interfaces(&origin, stage)).await
}

/// Goes online to a real PLC, reads its program and compares it.
#[tauri::command]
pub async fn tia_compare_online<R: Runtime>(
    app: AppHandle<R>,
    id: String,
    origin: Origin,
    way: Interface,
) -> CommandResult<ToolsDone> {
    if let Err(e) = crate::files::allow_tia(&app, &origin.path).await {
        return CommandResult::err(e);
    }
    let handle = app.clone();
    let about = format!("cpu={} interface={}", way.cpu, way.pc);
    let result = run(app, move |tia, stage| {
        tia.compare_online(&origin, &id, &way, stage)
    })
    .await;
    let outcome = if result.ok { "ok" } else { "refused" };
    let state = handle.state::<AppState>();
    record(
        &state,
        "TIA_COMPARE_ONLINE",
        format!("{about} result={outcome}"),
    );
    result
}

/// Drawings of the devices, from the TIA Portal of the user and from GSD files.
#[tauri::command]
pub async fn tia_pictures<R: Runtime>(
    app: AppHandle<R>,
    id: String,
    models: Vec<String>,
) -> CommandResult<BTreeMap<String, Picture>> {
    run(app, move |tia, _| tia.pictures(&id, &models)).await
}

#[tauri::command]
pub async fn tia_gsd<R: Runtime>(app: AppHandle<R>, id: String) -> CommandResult<Vec<GsdFacts>> {
    run(app, move |tia, _| tia.gsd_facts(&id)).await
}

/// Writes the GSD files of an import into a folder that the user chooses.
#[tauri::command]
pub async fn tia_save_gsd<R: Runtime>(app: AppHandle<R>, id: String) -> CommandResult<Value> {
    let found = run(app.clone(), move |tia, _| tia.gsd_contents(&id)).await;
    let Some(contents) = found.data else {
        return CommandResult::err(found.error.unwrap_or_default());
    };
    match crate::files::save_gsd(&app, contents).await {
        Ok(folder) => CommandResult::ok(json!(folder)),
        Err(e) => CommandResult::err(e),
    }
}
