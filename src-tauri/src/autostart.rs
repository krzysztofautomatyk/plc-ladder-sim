//! A start without a user: a project that runs on its own after the computer has started.
//!
//! Off unless the environment asks for it, so nothing changes for anybody else: no server starts and
//! no client may write. `PLC_SIM_AUTOSTART` is the path of a `.plcproj`. Whoever can set it for this
//! process could as well press the buttons. The window does the steps (`src/app/autostart.ts`).

use serde::Serialize;
use std::ffi::OsString;
use std::path::PathBuf;

const PROJECT: &str = "PLC_SIM_AUTOSTART";
const RETAIN: &str = "PLC_SIM_AUTOSTART_RETAIN";
const PORT: &str = "PLC_SIM_AUTOSTART_PORT";
const CYCLE_MS: &str = "PLC_SIM_AUTOSTART_CYCLE_MS";

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Autostart {
    pub path: PathBuf,
    /// The project file.
    pub text: String,
    /// The Modbus port; none for the usual one.
    pub port: Option<u16>,
    /// The scan cycle; none for the usual one.
    pub cycle_ms: Option<u32>,
    /// The file of the retained memory (`retain.rs`); none: every start begins anew.
    pub retain: Option<PathBuf>,
}

/// What the environment asks for. The variables are read again each time, and so is the file.
pub fn from_environment(
    read: impl Fn(&str) -> Option<OsString>,
) -> Result<Option<Autostart>, String> {
    let given = |name: &str| read(name).filter(|value| !value.is_empty());
    let Some(path) = given(PROJECT).map(PathBuf::from) else {
        return Ok(None);
    };
    // A wrong number must not end up as another port than the one that clients look for.
    let number = |name: &str, from: u32, to: u32| match given(name) {
        None => Ok(None),
        Some(text) => text
            .to_str()
            .and_then(|text| text.trim().parse::<u32>().ok())
            .filter(|n| (from..=to).contains(n))
            .map(Some)
            .ok_or_else(|| format!("{name} must be a number from {from} to {to}")),
    };
    let port = number(PORT, 1, u16::MAX.into())?.and_then(|n| u16::try_from(n).ok());
    let cycle_ms = number(CYCLE_MS, 5, 100)?;
    Ok(Some(Autostart {
        text: crate::files::read(&path)?,
        path,
        port,
        cycle_ms,
        retain: given(RETAIN).map(PathBuf::from),
    }))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn with(pairs: &[(&str, &str)]) -> Result<Option<Autostart>, String> {
        from_environment(|name| {
            let found = pairs.iter().find(|(key, _)| *key == name);
            found.map(|(_, value)| value.into())
        })
    }

    #[test]
    fn nothing_starts_unless_it_is_asked_for() {
        assert_eq!(with(&[]), Ok(None));
        assert_eq!(with(&[(PROJECT, "")]), Ok(None));
        assert_eq!(with(&[(PORT, "502"), (CYCLE_MS, "20")]), Ok(None));
    }

    #[test]
    fn the_file_is_read_and_the_numbers_are_checked() {
        let path = std::env::temp_dir().join(format!("autostart-{}.plcproj", uuid::Uuid::new_v4()));
        std::fs::write(&path, "{}").unwrap();
        let file = path.to_str().unwrap();
        let usual = with(&[(PROJECT, file)]).unwrap().unwrap();
        assert_eq!((usual.text.as_str(), usual.port), ("{}", None));
        assert_eq!(usual.retain, None);
        let keeps = with(&[(PROJECT, file), (RETAIN, "kept.json")]).unwrap();
        assert_eq!(keeps.unwrap().retain, Some("kept.json".into()));
        let own = with(&[(PROJECT, file), (PORT, "15020"), (CYCLE_MS, "100")]);
        let own = own.unwrap().unwrap();
        assert_eq!((own.port, own.cycle_ms), (Some(15020), Some(100)));
        for (name, wrong) in [(PORT, "0"), (PORT, "65536"), (PORT, "x"), (CYCLE_MS, "4")] {
            assert!(with(&[(PROJECT, file), (name, wrong)]).is_err(), "{wrong}");
        }
        std::fs::remove_file(&path).unwrap();
        assert!(with(&[(PROJECT, file)]).is_err());
    }
}
