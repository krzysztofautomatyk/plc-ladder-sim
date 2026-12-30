//! One application for one data folder. Two at once would each write their own list of
//! projects over that of the other.

use std::fs::{File, TryLockError};
use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};
use tauri::plugin::{Builder, TauriPlugin};
use tauri::{AppHandle, Manager, Runtime};
use tracing::{info, warn};

const LOCK_FILE: &str = "application.lock";
/// Made by a second application: the first one shows its window and removes it.
const SHOW_FILE: &str = "application.show";
/// How often the first one looks.
const LOOK: Duration = Duration::from_millis(400);
/// How long the second one waits for that.
const ANSWER: Duration = Duration::from_secs(2);
/// After an update the new application starts while the old one is still closing.
const PATIENCE: Duration = Duration::from_secs(3);

/// The place is taken as long as this lives. The system gives it back when the
/// process ends, also after a crash.
struct Place(#[allow(dead_code)] File);

#[derive(Debug)]
enum Refused {
    Taken,
    /// The disk cannot tell, for example a network drive without locks.
    Unknown(std::io::Error),
}

fn take(folder: &Path, patience: Duration) -> Result<Place, Refused> {
    std::fs::create_dir_all(folder).map_err(Refused::Unknown)?;
    let file = File::options()
        .create(true)
        .truncate(false)
        .write(true)
        .open(folder.join(LOCK_FILE))
        .map_err(Refused::Unknown)?;
    let end = Instant::now() + patience;
    loop {
        match file.try_lock() {
            Ok(()) => return Ok(Place(file)),
            Err(TryLockError::Error(e)) => return Err(Refused::Unknown(e)),
            Err(TryLockError::WouldBlock) if Instant::now() >= end => return Err(Refused::Taken),
            Err(TryLockError::WouldBlock) => std::thread::sleep(Duration::from_millis(50)),
        }
    }
}

/// Asks the application that is open to show itself. Whether it did.
fn ask_to_show(folder: &Path, patience: Duration) -> bool {
    let file = folder.join(SHOW_FILE);
    if std::fs::write(&file, b"").is_err() {
        return false;
    }
    let end = Instant::now() + patience;
    while Instant::now() < end {
        std::thread::sleep(Duration::from_millis(50));
        if !file.exists() {
            return true;
        }
    }
    let _ = std::fs::remove_file(&file);
    false
}

/// Whether a second application has asked since the last look.
fn asked_to_show(folder: &Path) -> bool {
    std::fs::remove_file(folder.join(SHOW_FILE)).is_ok()
}

fn show_when_asked<R: Runtime>(app: AppHandle<R>, folder: PathBuf) {
    let look = move || loop {
        std::thread::sleep(LOOK);
        // Without a window yet the other one goes on waiting.
        let Some(window) = app.get_webview_window("main") else {
            continue;
        };
        if asked_to_show(&folder) {
            let shown = window.unminimize().and_then(|()| window.show());
            if let Err(e) = shown.and_then(|()| window.set_focus()) {
                warn!(error = %e, "the window was not brought forward");
            }
        }
    };
    let made = std::thread::Builder::new()
        .name("one-instance".into())
        .spawn(look);
    if let Err(e) = made {
        warn!(error = %e, "a second application cannot show this one");
    }
}

/// Runs before the first window is made, so a second application reads and writes nothing.
pub fn plugin<R: Runtime>() -> TauriPlugin<R> {
    Builder::new("one-instance")
        .setup(|app, _| {
            let folder = app.path().app_data_dir()?;
            match take(&folder, PATIENCE) {
                Ok(place) => {
                    app.manage(place);
                    // Of an application that gave up before.
                    asked_to_show(&folder);
                    show_when_asked(app.clone(), folder);
                }
                // Better two applications than none: the user can see both.
                Err(Refused::Unknown(e)) => {
                    warn!(error = %e, "cannot tell whether the application is open already");
                }
                Err(Refused::Taken) => {
                    info!("the application is open already, so this one ends");
                    if ask_to_show(&folder, ANSWER) {
                        std::process::exit(0);
                    }
                    // Two languages: the one of the window is not known yet.
                    rfd::MessageDialog::new()
                        .set_level(rfd::MessageLevel::Info)
                        .set_title("PLC Ladder Simulator Pro")
                        .set_description(
                            "Aplikacja jest już otwarta. Przejdź do jej okna.\n\n\
                             The application is open already. Go to its window.",
                        )
                        .show();
                    std::process::exit(0);
                }
            }
            Ok(())
        })
        .build()
}

#[cfg(test)]
mod tests {
    #![allow(clippy::unwrap_used)]

    use super::*;

    struct Folder(std::path::PathBuf);

    impl Folder {
        fn new() -> Self {
            let name = format!("plc-one-instance-{}", uuid::Uuid::new_v4());
            Self(std::env::temp_dir().join(name))
        }
    }

    impl Drop for Folder {
        fn drop(&mut self) {
            let _ = std::fs::remove_dir_all(&self.0);
        }
    }

    #[test]
    fn a_second_application_gets_no_place_until_the_first_ends() {
        let folder = Folder::new();
        let first = take(&folder.0, Duration::ZERO).unwrap();
        let second = take(&folder.0, Duration::from_millis(120));
        assert!(matches!(second, Err(Refused::Taken)));
        drop(first);
        assert!(take(&folder.0, Duration::ZERO).is_ok());
    }

    #[test]
    fn after_an_update_it_waits_for_the_old_one_to_close() {
        let folder = Folder::new();
        let old = take(&folder.0, Duration::ZERO).unwrap();
        let closing = std::thread::spawn(move || {
            std::thread::sleep(Duration::from_millis(200));
            drop(old);
        });
        assert!(take(&folder.0, Duration::from_secs(10)).is_ok());
        closing.join().unwrap();
    }

    #[test]
    fn a_second_application_learns_whether_the_first_has_shown_itself() {
        let folder = Folder::new();
        std::fs::create_dir_all(&folder.0).unwrap();
        assert!(!ask_to_show(&folder.0, Duration::from_millis(120)));
        assert!(!asked_to_show(&folder.0), "no question stays behind");
        let path = folder.0.clone();
        let first = std::thread::spawn(move || {
            while !asked_to_show(&path) {
                std::thread::sleep(Duration::from_millis(5));
            }
        });
        assert!(ask_to_show(&folder.0, Duration::from_secs(10)));
        first.join().unwrap();
    }

    #[test]
    fn another_data_folder_is_another_application() {
        let (one, two) = (Folder::new(), Folder::new());
        let _one = take(&one.0, Duration::ZERO).unwrap();
        assert!(take(&two.0, Duration::ZERO).is_ok());
    }
}
