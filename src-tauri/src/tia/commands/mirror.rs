//! The read project of TIA Portal.

use super::*;

/// Reads a whole project: devices, networks and the blocks of all languages.
#[tauri::command]
pub async fn tia_mirror<R: Runtime>(
    app: AppHandle<R>,
    origin: Origin,
    scope: Scope,
) -> CommandResult<Archived> {
    if let Err(e) = crate::files::allow_tia(&app, &origin.path).await {
        return CommandResult::err(e);
    }
    let handle = app.clone();
    let result = run(app, move |tia, stage| tia.mirror(&origin, &scope, stage)).await;
    let state = handle.state::<AppState>();
    match (&result.data, &result.error) {
        (Some(found), _) => {
            let items: usize = found.mirror.cpus.iter().map(|c| c.items.len()).sum();
            let detail = format!(
                "project={} items={items} id={}",
                found.mirror.name, found.id
            );
            record(&state, "TIA_MIRROR", detail);
            // So that it can be read again when TIA Portal is closed.
            let path = std::path::Path::new(&found.mirror.path);
            if let Err(e) = crate::files::remember_tia(&handle, path) {
                tracing::warn!(error = %e, "the project was not remembered");
            }
        }
        (_, error) => record(
            &state,
            "TIA_MIRROR_FAILED",
            error.clone().unwrap_or_default(),
        ),
    }
    result
}

#[tauri::command]
pub async fn tia_mirror_index<R: Runtime>(app: AppHandle<R>, id: String) -> CommandResult<Mirror> {
    run(app, move |tia, _| tia.mirror_index(&id)).await
}

#[tauri::command]
pub async fn tia_mirror_item<R: Runtime>(
    app: AppHandle<R>,
    id: String,
    item: usize,
) -> CommandResult<Item> {
    run(app, move |tia, _| tia.mirror_item(&id, item)).await
}

/// An edited import, and what the simulator thinks of the block.
#[derive(Debug, Serialize)]
pub struct Edited {
    pub archived: Archived,
    pub item: usize,
    pub notes: Vec<crate::s7::ir::Note>,
}

fn edited(tia: &TiaService, (archived, item): (Archived, usize)) -> Result<Edited, TiaError> {
    let mirror = tia.mirrored(&archived.id)?;
    let cpu = mirror
        .cpus
        .iter()
        .find(|c| c.items.iter().any(|i| i.id == item));
    let notes = cpu.map(|cpu| crate::s7::build::build(&mirror, cpu).notes);
    let notes = notes
        .unwrap_or_default()
        .into_iter()
        .filter(|n| n.item == item);
    Ok(Edited {
        notes: notes.collect(),
        archived,
        item,
    })
}

/// Takes over a block from the editor. The project in TIA Portal stays as it is.
#[tauri::command]
pub async fn tia_edit<R: Runtime>(
    app: AppHandle<R>,
    id: String,
    draft: Draft,
) -> CommandResult<Edited> {
    let name = draft.name.clone();
    let handle = app.clone();
    let result = run(app, move |tia, _| edited(tia, tia.edit(&id, draft)?)).await;
    if result.ok {
        record(&handle.state::<AppState>(), "TIA_EDIT_BLOCK", name);
    }
    result
}

/// Several blocks that were edited together.
#[derive(Debug, Serialize)]
pub struct EditedAll {
    pub archived: Archived,
    pub items: Vec<usize>,
    pub notes: Vec<crate::s7::ir::Note>,
}

/// Takes over several blocks from the editor as one change of the project.
#[tauri::command]
pub async fn tia_edit_all<R: Runtime>(
    app: AppHandle<R>,
    id: String,
    drafts: Vec<Draft>,
) -> CommandResult<EditedAll> {
    let names: Vec<String> = drafts.iter().map(|d| d.name.clone()).collect();
    let handle = app.clone();
    let result = run(app, move |tia, _| {
        let (archived, items) = tia.edit_all(&id, drafts)?;
        let mirror = tia.mirrored(&archived.id)?;
        let ours = |c: &&MirrorCpu| c.items.iter().any(|i| items.contains(&i.id));
        let cpus = mirror.cpus.iter().filter(ours);
        let notes = cpus.flat_map(|cpu| crate::s7::build::build(&mirror, cpu).notes);
        Ok(EditedAll {
            notes: notes.filter(|n| items.contains(&n.item)).collect(),
            archived,
            items,
        })
    })
    .await;
    if result.ok {
        record(
            &handle.state::<AppState>(),
            "TIA_EDIT_BLOCK",
            names.join(", "),
        );
    }
    result
}

/// Goes back to the block as TIA Portal has it, or removes one that was made here.
#[tauri::command]
pub async fn tia_revert<R: Runtime>(
    app: AppHandle<R>,
    id: String,
    item: usize,
) -> CommandResult<Edited> {
    let handle = app.clone();
    let result = run(app, move |tia, _| edited(tia, tia.revert(&id, item)?)).await;
    if result.ok {
        record(
            &handle.state::<AppState>(),
            "TIA_REVERT_BLOCK",
            format!("item={item}"),
        );
    }
    result
}

/// What sending changed blocks to TIA Portal would do.
#[tauri::command]
pub async fn tia_plan_blocks<R: Runtime>(
    app: AppHandle<R>,
    id: String,
    items: Vec<usize>,
    target: CpuRef,
) -> CommandResult<Preview> {
    run(app, move |tia, stage| {
        tia.plan_blocks(&id, &items, &target, stage)
    })
    .await
}

/// Writes changed blocks into the open project of TIA Portal, as the plan with this hash
/// has shown it.
#[tauri::command]
#[allow(clippy::too_many_arguments)]
pub async fn tia_send_blocks<R: Runtime>(
    app: AppHandle<R>,
    id: String,
    items: Vec<usize>,
    target: CpuRef,
    hash: String,
    save: bool,
    keep_old: bool,
) -> CommandResult<GivenBack> {
    let handle = app.clone();
    let what = format!(
        "cpu={} blocks={} backup={keep_old} plan={hash}",
        target.cpu,
        items.len()
    );
    let result = run(app, move |tia, stage| {
        tia.send_blocks(&id, &items, &target, &hash, save, keep_old, stage)
    })
    .await;
    let told = CommandResult {
        ok: result.ok,
        data: result.data.as_ref().map(|d| d.result.clone()),
        error: result.error.clone(),
        fault: None,
    };
    log_transfer(&handle, "TIA_SEND_BLOCKS", &what, &told);
    result
}

/// The program as one text for an AI chat: that of the editor, and the import beside it.
#[tauri::command]
pub async fn export_for_ai<R: Runtime>(
    app: AppHandle<R>,
    project: Project,
    siemens: bool,
    mirror: Option<String>,
    wanted: Wanted,
) -> CommandResult<Document> {
    let map = app.state::<AppState>().modbus.map().snapshot();
    let handle = app.clone();
    let result = run(app, move |tia, _| {
        let mirror = mirror.map(|id| tia.mirrored(&id)).transpose()?;
        document::write(&project, siemens, &map, mirror.as_deref(), &wanted)
            .map_err(|e| TiaError::new("NO_BLOCK", e))
    })
    .await;
    if let Some(document) = &result.data {
        let detail = format!("blocks={} bytes={}", document.blocks, document.text.len());
        record(&handle.state::<AppState>(), "EXPORT_FOR_AI", detail);
    }
    result
}

/// Asks a reading of a whole project to stop.
#[tauri::command]
pub fn tia_mirror_cancel(state: State<'_, AppState>) -> CommandResult<bool> {
    CommandResult::ok(state.tia.cancel())
}

#[tauri::command]
pub async fn tia_mirror_search<R: Runtime>(
    app: AppHandle<R>,
    id: String,
    wanted: String,
    language: String,
) -> CommandResult<Vec<Hit>> {
    run(app, move |tia, _| tia.search(&id, &wanted, &language)).await
}

/// What looks wrong in the program of an import.
#[tauri::command]
pub async fn tia_mirror_problems<R: Runtime>(
    app: AppHandle<R>,
    id: String,
) -> CommandResult<Vec<Problem>> {
    run(app, move |tia, _| tia.problems(&id)).await
}

#[tauri::command]
pub async fn tia_mirror_tags<R: Runtime>(
    app: AppHandle<R>,
    id: String,
) -> CommandResult<Vec<Item>> {
    run(app, move |tia, _| tia.plc_tags(&id)).await
}

/// Tags and screens of the panels that show an operand of the program.
#[tauri::command]
pub async fn tia_mirror_panels<R: Runtime>(
    app: AppHandle<R>,
    id: String,
    operand: String,
) -> CommandResult<Vec<Hit>> {
    run(app, move |tia, _| tia.on_panels(&id, &operand)).await
}

/// Adds the alarms of a panel from a workbook that the user chooses.
#[tauri::command]
pub async fn tia_mirror_alarms<R: Runtime>(
    app: AppHandle<R>,
    id: String,
    panel: String,
) -> CommandResult<Option<Archived>> {
    let data = match crate::files::pick_workbook(&app).await {
        Ok(Some(data)) => data,
        Ok(None) => return CommandResult::ok(None),
        Err(e) => return CommandResult::err(e),
    };
    run(app, move |tia, _| {
        tia.add_alarms(&id, &panel, &data).map(Some)
    })
    .await
}

/// Which block calls which, for the way through the hierarchy.
#[tauri::command]
pub async fn tia_mirror_calls<R: Runtime>(
    app: AppHandle<R>,
    id: String,
) -> CommandResult<Vec<Call>> {
    run(app, move |tia, _| tia.mirror_calls(&id)).await
}

/// Every place where an operand of an imported project is used.
#[tauri::command]
pub async fn tia_mirror_uses<R: Runtime>(
    app: AppHandle<R>,
    id: String,
    operand: String,
    inside: Option<usize>,
) -> CommandResult<Vec<Use>> {
    run(app, move |tia, _| tia.mirror_uses(&id, &operand, inside)).await
}

/// The user has decided about the start values that an AI client has changed in the open import.
#[tauri::command(async)]
pub fn tia_decide_import(
    state: State<'_, AppState>,
    to: String,
    taken: bool,
) -> CommandResult<bool> {
    waiting(|| {
        // The window takes it up itself, and hands the project over then.
        let known = match taken {
            true => state.tia.offered_import().is_some_and(|s| s.to == to),
            false => state.tia.decline_import(&to),
        };
        if known {
            let action = if taken {
                "TIA_CLIENT_CHANGE_TAKEN"
            } else {
                "TIA_CLIENT_CHANGE_REJECTED"
            };
            record(&state, action, to);
        }
        CommandResult::ok(known)
    })
}
