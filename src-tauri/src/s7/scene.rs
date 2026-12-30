//! What belongs to the simulation of a project besides its program: the machines around the
//! CPU (`plant`) and the drawing of them (`hmi`). Both are JSON in the metadata of the project.
//!
//! An AI client changes them entry by entry and against a revision that it has read, so that
//! nothing of the user gets lost and a big plant does not have to be sent again.

mod change;
mod limits;

pub use change::*;
pub use limits::*;

use super::ir::Program;
use super::plant::{Fault, Goal, Plan, Problem, When};
use serde::{Deserialize, Serialize};
use serde_json::{json, Map, Value};
use sha2::{Digest, Sha256};
use std::collections::{HashMap, HashSet};
use std::sync::LazyLock;

pub const MAX_PLANT: usize = 256 * 1024;

pub const MAX_HMI: usize = 512 * 1024;

pub const MAX_SCREENS: usize = 20;

pub const MAX_ITEMS: usize = 500;

pub const MAX_SYMBOLS: usize = 200;

pub const MAX_SVG: usize = 64 * 1024;

const MAX_ELEMENTS: usize = 1_000;

const MAX_RULES: usize = 40;

const MAX_ENTRIES: usize = 5_000;

/// Marks in one group, and on one screen.
pub const MAX_SIGNALS: usize = 64;

pub const MAX_MARKS: usize = 2_000;

pub const MAX_CONDITION: usize = 8_000;

/// Conditions about the drive that an item shows; the window knows the answers.
pub const OF_DRIVE: [&str; 4] = ["@run", "@ready", "@fault", "@dead"];

pub const SPEED: &str = "@speed";

// ---------------------------------------------------------------------------
// The drawing
// ---------------------------------------------------------------------------

/// While `when` holds, a layer of a symbol or the whole item looks different.
#[derive(Debug, Clone, Default, Deserialize)]
#[serde(default, rename_all = "camelCase", deny_unknown_fields)]
pub struct Rule {
    pub layer: String,
    pub when: String,
    pub fill: Option<String>,
    pub stroke: Option<String>,
    pub text: Option<String>,
    pub opacity: Option<f64>,
    pub hide: Option<bool>,
    pub blink: Option<bool>,
    pub turn: Option<f64>,
    pub dx: Option<f64>,
    pub dy: Option<f64>,
}

#[derive(Debug, Clone, Default, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct Symbol {
    pub id: String,
    pub name: String,
    pub w: f64,
    pub h: f64,
    pub svg: String,
    pub params: Vec<String>,
    pub rules: Vec<Rule>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Do {
    Hold,
    Toggle,
    Set,
    Screen,
    Launch,
    /// Writes the values of a set of the plant.
    Apply,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Act {
    pub r#do: Do,
    #[serde(default)]
    pub to: String,
    #[serde(default)]
    pub value: String,
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Kind {
    #[default]
    Symbol,
    Text,
    Value,
    Track,
    Signals,
}

/// A signal of the plant in a group on the drawing.
#[derive(Debug, Clone, Default, PartialEq, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct Mark {
    pub to: String,
    /// The other channel of the same device.
    pub second: String,
    pub label: String,
    /// The user has looked at it and says that it is about safety: when, and its address then.
    pub confirmed: String,
}

#[derive(Debug, Clone, Default, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct Item {
    pub id: String,
    pub kind: Kind,
    pub name: String,
    pub x: f64,
    pub y: f64,
    pub w: Option<f64>,
    pub h: Option<f64>,
    pub turn: Option<f64>,
    pub rules: Vec<Rule>,
    pub action: Option<Act>,
    pub r#use: String,
    pub with: HashMap<String, String>,
    pub drive: String,
    pub label: String,
    pub text: String,
    pub size: Option<f64>,
    pub color: String,
    pub align: String,
    pub value: String,
    pub unit: String,
    pub decimals: Option<u8>,
    pub track: String,
    pub points: Vec<(f64, f64)>,
    pub width: Option<f64>,
    pub carrier: String,
    pub signals: Vec<Mark>,
    pub columns: Option<u32>,
    /// The application or a client has put it there, and the user has not approved it yet.
    pub proposed: bool,
}

#[derive(Debug, Clone, Default, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct Screen {
    pub id: String,
    pub name: String,
    pub width: f64,
    pub height: f64,
    pub back: String,
    pub items: Vec<Item>,
}

#[derive(Debug, Clone, Default, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct Hmi {
    pub format: u32,
    pub name: String,
    pub symbols: Vec<Symbol>,
    pub screens: Vec<Screen>,
}

/// The symbols that every project has; the window draws the same ones.
pub static LIBRARY: LazyLock<Vec<Symbol>> = LazyLock::new(|| {
    serde_json::from_str(include_str!("../../../src/features/hmi/library.json")).unwrap_or_default()
});

// ---------------------------------------------------------------------------
// Both together, as they are saved
// ---------------------------------------------------------------------------

/// The texts in the metadata of the project; empty where there is none.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize)]
pub struct Texts {
    pub plant: String,
    pub hmi: String,
}
impl Texts {
    /// Says whether two states are the same.
    pub fn revision(&self) -> String {
        let mut sum = Sha256::new();
        sum.update(self.plant.as_bytes());
        sum.update([0]);
        sum.update(self.hmi.as_bytes());
        hex::encode(sum.finalize()).chars().take(12).collect()
    }

    pub fn values(&self) -> Result<(Value, Value), String> {
        let read = |text: &str, fresh: Value| match text.trim() {
            "" => Ok(fresh),
            text => match serde_json::from_str(text) {
                Ok(value @ Value::Object(_)) => Ok(value),
                Ok(_) => Err("BAD_SCENE: the scene is no object".to_string()),
                Err(e) => Err(format!("BAD_SCENE: {e}")),
            },
        };
        Ok((
            read(&self.plant, json!({"name": "Instalacja", "spacing": 1}))?,
            read(
                &self.hmi,
                json!({"format": 1, "name": "Wizualizacja", "symbols": [], "screens": []}),
            )?,
        ))
    }
}
