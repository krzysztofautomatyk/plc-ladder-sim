//! One application for one data folder. Two at once would each write their own list of
//! projects over that of the other.

#![deny(clippy::unwrap_used, clippy::expect_used, clippy::indexing_slicing)]

use std::fs::{File, TryLockError};
use std::path::Path;
use std::time::{Duration, Instant};
use tauri::plugin::{Builder, TauriPlugin};
use tauri::{Manager, Runtime};
use tracing::{info, warn};

const LOCK_FILE: &str = "application.lock";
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

/// Runs before the first window is made, so a second application reads and writes nothing.
pub fn plugin<R: Runtime>() -> TauriPlugin<R> {
    Builder::new("one-instance")
        .setup(|app, _| {
            match take(&app.path().app_data_dir()?, PATIENCE) {
                Ok(place) => drop(app.manage(place)),
                Err(Refused::Unknown(e)) => {
                    warn!(error = %e, "cannot tell whether the application is open already");
                }
                Err(Refused::Taken) => {
                    info!("the application is open already, so this one ends");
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
    fn another_data_folder_is_another_application() {
        let (one, two) = (Folder::new(), Folder::new());
        let _one = take(&one.0, Duration::ZERO).unwrap();
        assert!(take(&two.0, Duration::ZERO).is_ok());
    }
}
