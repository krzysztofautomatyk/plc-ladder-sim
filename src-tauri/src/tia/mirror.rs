//! A whole project of TIA Portal, to look at: devices, networks, every block in its own
//! language, data types, tags and watch tables. The worker writes the files of TIA
//! Portal; here they become a compact form that the window can draw. `write` makes a file
//! of a changed block again.

mod blocks;
mod build;
mod changes;
mod edits;
mod graph;
mod scl;
mod sequence;
mod statements;
mod types;

pub use blocks::*;
pub use build::*;
pub use changes::*;
pub use edits::*;
pub use graph::*;
pub(in crate::tia) use scl::*;
pub(in crate::tia) use sequence::*;
pub(in crate::tia) use statements::*;
pub use types::*;

use super::import::access_of;
use super::pictures::Gsd;
use super::xml::{self, Node};
use serde::{Deserialize, Serialize};
use serde_json::Value;
use std::collections::{BTreeMap, HashMap};

// ---------------------------------------------------------------------------
// The answer of the worker
// ---------------------------------------------------------------------------

fn text_at(v: &Value, key: &str) -> String {
    v.get(key).and_then(Value::as_str).unwrap_or("").to_string()
}

fn list_at(v: &Value, key: &str) -> Vec<Value> {
    let list = v.get(key).and_then(Value::as_array);
    list.cloned().unwrap_or_default()
}

#[cfg(test)]
#[allow(clippy::unwrap_used, clippy::indexing_slicing)]
mod tests;
