//! Every input and output of a project with what is known about it: its module, whether it is
//! about safety and how sure that is, and where the screens of the panels show its device.
//! From this come the marks of the signals on the drawing of the plant.
//!
//! Nothing here guesses a place. A signal without one stays out and is counted, and what is
//! only a name never counts as configured safety.

mod drawing;
mod inventory;
mod select;

pub use drawing::*;
pub use inventory::*;
pub use select::*;

use super::scene::{self, Texts};
use crate::tia::mirror::{in_language, Mirror, Screen, Tag, Thing};
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use std::collections::{BTreeMap, HashMap, HashSet};

/// The screen that the map of the signals makes, and what the ids of its drawings begin with.
pub const MAP: &str = "sygnaly";

const DRAWN: &str = "mapa_";

/// The shortest name of a device that is looked for on a screen.
const LEAST: usize = 5;

const MAX_TILES: usize = 20;

const GAP: f64 = 60.0;

const CELL: f64 = 24.0;

#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Signal {
    /// As conditions write it: `"Tag"`.
    pub name: String,
    /// The other channel of the same device.
    pub second: String,
    pub r#type: String,
    pub address: String,
    pub comment: String,
    /// `input`, `output`, `value` or `net`.
    pub shape: &'static str,
    pub device: String,
    pub module: String,
    /// `config`: its module is a fail-safe one. `name`: only its name or comment says so.
    pub safety: &'static str,
    /// `estop`, `rope`, `enabling`, `curtain`, `bypass`, `gate`, `sto`, `power`, `status` or
    /// nothing.
    pub what: &'static str,
    /// The device of the plant in its name, such as `03M1` of `03M1SG2`.
    pub unit: String,
    pub spare: bool,
}
impl Signal {
    /// Its tags: two of a device with two channels.
    pub fn count(&self) -> usize {
        1 + usize::from(!self.second.is_empty())
    }
}
