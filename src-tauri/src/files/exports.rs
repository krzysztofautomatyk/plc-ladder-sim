//! Files that are written beside the project: workbooks, archives, old versions and GSD files.

use super::*;

/// GSD files of all languages and their bitmaps. An import can name anything else.
const GSD_ENDINGS: [&str; 12] = [
    "gsd", "gse", "gsg", "gsf", "gsi", "gsp", "gss", "xml", "gsdml", "bmp", "dib", "png",
];

/// Writes tables into an Excel workbook that the user names.
pub async fn save_workbook<R: Runtime>(
    app: &AppHandle<R>,
    name: &str,
    sheets: &[Sheet],
) -> Result<Option<PathBuf>, String> {
    let data = crate::xlsx::write(sheets)?;
    let what = (
        said("Zapisz arkusz Excela", "Save the Excel workbook"),
        "Excel",
        "xlsx",
    );
    save_as(app, what, name, &data).await
}

/// Writes a project file beside the open project, for example an old version of it.
pub async fn save_copy<R: Runtime>(
    app: &AppHandle<R>,
    name: &str,
    content: &str,
) -> Result<Option<PathBuf>, String> {
    let what = (
        said("Zapisz wersję projektu", "Save the version of the project"),
        said(
            "Projekt PLC Ladder Simulator",
            "PLC Ladder Simulator project",
        ),
        "plcproj",
    );
    save_as(app, what, name, content.as_bytes()).await
}

/// Writes a ZIP file that the user names.
pub async fn save_archive<R: Runtime>(
    app: &AppHandle<R>,
    name: &str,
    data: &[u8],
) -> Result<Option<PathBuf>, String> {
    save_as(
        app,
        (
            said("Zapisz diagnostykę", "Save the diagnostics"),
            "ZIP",
            "zip",
        ),
        name,
        data,
    )
    .await
}

/// Asks where to write a file; `(title, kind, ending)` say what it is.
async fn save_as<R: Runtime>(
    app: &AppHandle<R>,
    (title, kind, ending): (&str, &str, &str),
    name: &str,
    data: &[u8],
) -> Result<Option<PathBuf>, String> {
    let (stem, _) = safe_name(&format!("{name}.json"))?;
    let dialog = dialog(app, title)
        .add_filter(kind, &[ending])
        .set_file_name(format!("{stem}.{ending}"));
    let start = app.path().document_dir().ok();
    let Some(file) = begin_in(dialog, start).save_file().await else {
        return Ok(None);
    };
    let path = with_its_ending(file.path(), ending)?;
    storage::replace(&path, data, false)?;
    Ok(Some(path))
}

/// Writes the GSD files of an imported project into a folder that the user chooses.
pub async fn save_gsd<R: Runtime>(
    app: &AppHandle<R>,
    files: Vec<(String, Vec<u8>)>,
) -> Result<Option<PathBuf>, String> {
    let start = app.path().document_dir().ok();
    let dialog = dialog(app, "Folder na pliki GSD");
    let Some(folder) = begin_in(dialog, start).pick_folder().await else {
        return Ok(None);
    };
    let folder = folder.path().to_path_buf();
    for (name, content) in files {
        // Only the name of a file, whatever the import says.
        let name = Path::new(&name).file_name().ok_or("a file has no name")?;
        let ending = Path::new(name).extension().and_then(|e| e.to_str());
        if !ending.is_some_and(|e| GSD_ENDINGS.contains(&e.to_ascii_lowercase().as_str())) {
            tracing::warn!(name = %name.to_string_lossy(), "not a GSD file, so it was not written");
            continue;
        }
        if crate::desktop::is_device(&name.to_string_lossy()) {
            tracing::warn!("a GSD file has the name of a device of Windows, so it was not written");
            continue;
        }
        let path = folder.join(name);
        if !path.exists() {
            storage::replace(&path, &content, false)?;
        }
    }
    Ok(Some(folder))
}
