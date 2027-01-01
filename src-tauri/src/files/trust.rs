//! Which paths count: those that the user has chosen or agreed to.

use super::said;
use super::*;

/// Windows writes one path in several ways, and TIA Portal another one than its window.
pub(super) fn same(a: &Path, b: &Path) -> bool {
    let plain = |p: &Path| p.to_string_lossy().replace('/', "\\").to_lowercase();
    a == b || cfg!(windows) && plain(a) == plain(b)
}

/// Whether the path is on a drive with a letter. To look at a share (`\\\\server\\folder`) is to
/// sign in there. Other systems have no such paths.
pub(crate) fn on_a_drive(path: &Path) -> bool {
    use std::path::{Component, Prefix};
    if !cfg!(windows) {
        return true;
    }
    matches!(path.components().next(), Some(Component::Prefix(p))
        if matches!(p.kind(), Prefix::Disk(_) | Prefix::VerbatimDisk(_)))
}

/// The window of Linux does not add the ending. It has then not asked about the file that is
/// there under the whole name, so that one is not written over.
pub(super) fn with_its_ending(path: &Path, ending: &str) -> Result<PathBuf, String> {
    if path
        .extension()
        .is_some_and(|e| e.eq_ignore_ascii_case(ending))
    {
        return Ok(path.to_path_buf());
    }
    let mut whole = path.as_os_str().to_os_string();
    whole.push(format!(".{ending}"));
    let whole = PathBuf::from(whole);
    match whole.exists() {
        true => Err(format!(
            "{} is there already. Give its whole name to replace it",
            whole.display()
        )),
        false => Ok(whole),
    }
}

/// Whether the project of TIA Portal at `path` may be opened. One that the user has not chosen
/// here comes from the window or from a project file of somebody else, so they are asked.
pub async fn allow_tia<R: Runtime>(app: &AppHandle<R>, path: &str) -> Result<(), String> {
    let path = Path::new(path.trim());
    let folder = data_folder(app)?;
    if path.as_os_str().is_empty() || app.state::<Files>().known(&folder, path, Kind::Tia).is_ok() {
        return Ok(());
    }
    let question = said(
        "Ten projekt TIA Portal nie był tu jeszcze wybierany. Otworzyć go?",
        "This project of TIA Portal was not chosen here yet. Open it?",
    );
    ask(app, question, path).await?;
    remember_tia(app, path)
}

/// A project that TIA Portal itself has named, or the user.
pub fn remember_tia<R: Runtime>(app: &AppHandle<R>, path: &Path) -> Result<(), String> {
    if path.as_os_str().is_empty() {
        return Ok(());
    }
    let name = path.file_stem().unwrap_or_default().to_string_lossy();
    let folder = data_folder(app)?;
    app.state::<Files>()
        .remember(&folder, path, Kind::Tia, [&name, "", ""]);
    Ok(())
}

/// Whether something new may be written into the folder that the window names.
pub async fn allow_folder<R: Runtime>(app: &AppHandle<R>, folder: &str) -> Result<(), String> {
    let folder = Path::new(folder.trim());
    if folder.as_os_str().is_empty() || on_a_drive(folder) {
        return Ok(());
    }
    if !folder.is_absolute() {
        return Err("give the whole path of the folder".into());
    }
    ask(
        app,
        said(
            "Zapisać nowy projekt w tym folderze sieciowym?",
            "Save the new project in this network folder?",
        ),
        folder,
    )
    .await
}

async fn ask<R: Runtime>(app: &AppHandle<R>, question: &str, path: &Path) -> Result<(), String> {
    let dialog = rfd::AsyncMessageDialog::new()
        .set_title("PLC Ladder Simulator Pro")
        .set_level(rfd::MessageLevel::Warning)
        .set_buttons(rfd::MessageButtons::YesNo)
        .set_description(format!("{question}\n\n{}", path.display()));
    let dialog = match app.get_webview_window("main") {
        Some(window) => dialog.set_parent(&window),
        None => dialog,
    };
    match dialog.show().await {
        rfd::MessageDialogResult::Yes => Ok(()),
        _ => Err("CANCELLED: the user did not allow it".into()),
    }
}
