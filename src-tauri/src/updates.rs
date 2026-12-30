//! Updates from the GitHub releases of the project: check, download and install.
//!
//! The only code that talks to the network on its own; `github.rs` does it when the user asks. A package is used only
//! when its signature matches the public key in `tauri.conf.json`; the updater
//! plugin checks that while it downloads. Nothing is installed without a
//! command from the window.

use parking_lot::Mutex;
use serde::Serialize;
use std::time::Duration;
use tauri::{AppHandle, Emitter, Runtime};
use tauri_plugin_updater::{Update, UpdaterExt};

/// Bytes of the package received so far, for the progress bar.
pub const PROGRESS_EVENT: &str = "app://update-progress";
/// For one request, the download of the package included.
const TIMEOUT: Duration = Duration::from_secs(600);

#[derive(Debug, Clone, Serialize)]
pub struct UpdateInfo {
    pub version: String,
    pub current_version: String,
    pub notes: String,
}

#[derive(Debug, Clone, Serialize)]
struct Progress {
    downloaded: usize,
    total: Option<u64>,
}

#[derive(Default)]
pub struct Updates {
    /// One step at a time: a second download would only take the same bytes again.
    turn: tokio::sync::Mutex<()>,
    found: Mutex<Option<Update>>,
    /// The version and the verified bytes of the downloaded package.
    package: Mutex<Option<(String, Vec<u8>)>>,
}

fn info(update: &Update) -> UpdateInfo {
    UpdateInfo {
        version: update.version.clone(),
        current_version: update.current_version.clone(),
        notes: update.body.clone().unwrap_or_default(),
    }
}

impl Updates {
    /// `before_exit` runs before the installer of Windows ends this process.
    pub async fn check<R: Runtime>(
        &self,
        app: &AppHandle<R>,
        before_exit: impl Fn() + Send + Sync + 'static,
    ) -> Result<Option<UpdateInfo>, String> {
        crate::policy::allow(|p| p.updates)?;
        let _turn = self.turn.lock().await;
        let found = app
            .updater_builder()
            .timeout(TIMEOUT)
            .on_before_exit(before_exit)
            .build()
            .map_err(|e| e.to_string())?
            .check()
            .await
            .map_err(|e| e.to_string())?;
        let answer = found.as_ref().map(info);
        // A package of another version is of no use any more, and it is large.
        let version = found.as_ref().map(|u| &u.version);
        self.package.lock().take_if(|(v, _)| Some(&*v) != version);
        *self.found.lock() = found;
        Ok(answer)
    }

    pub async fn download<R: Runtime>(&self, app: &AppHandle<R>) -> Result<UpdateInfo, String> {
        crate::policy::allow(|p| p.updates)?;
        let _turn = self.turn.lock().await;
        let update = self.found()?;
        let answer = info(&update);
        if matches!(&*self.package.lock(), Some((version, _)) if *version == update.version) {
            return Ok(answer);
        }
        let mut downloaded = 0_usize;
        let mut reported = 0_usize;
        let bytes = update
            .download(
                |chunk, total| {
                    downloaded = downloaded.saturating_add(chunk);
                    // Not one event for every piece of the file.
                    if downloaded.saturating_sub(reported) >= 256 * 1024
                        || total == Some(downloaded as u64)
                    {
                        reported = downloaded;
                        let _ = app.emit(PROGRESS_EVENT, Progress { downloaded, total });
                    }
                },
                || {},
            )
            .await
            .map_err(|e| e.to_string())?;
        *self.package.lock() = Some((update.version.clone(), bytes));
        Ok(answer)
    }

    /// The version of the downloaded package, if it is the one last found.
    pub fn ready(&self) -> Option<String> {
        let found = self.found().ok()?.version;
        match &*self.package.lock() {
            Some((version, _)) if *version == found => Some(found),
            _ => None,
        }
    }

    /// Starts the installer of the downloaded package. On Windows this does not
    /// return; elsewhere the caller restarts the application.
    pub fn install(&self) -> Result<(), String> {
        crate::policy::allow(|p| p.updates)?;
        let turn = self.turn.try_lock();
        let _turn = turn.map_err(|_| "an update is being looked for or downloaded")?;
        let update = self.found()?;
        match &*self.package.lock() {
            Some((version, bytes)) if *version == update.version => {
                update.install(bytes).map_err(|e| e.to_string())
            }
            _ => Err("the update is not downloaded yet".into()),
        }
    }

    fn found(&self) -> Result<Update, String> {
        self.found
            .lock()
            .clone()
            .ok_or_else(|| "no update has been found".into())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn nothing_is_installed_before_a_check() {
        assert_eq!(Updates::default().ready(), None);
        assert!(Updates::default().install().is_err());
    }
}
