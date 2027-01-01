//! Transfer of a Siemens project to TIA Portal and back, over TIA Portal Openness.
//!
//! - `model`: the project, and what the transfer reports about it.
//! - `export`, `import`: SimaticML, without TIA Portal and without Windows.
//! - `bridge`: the worker in C# that talks to TIA Portal.
//! - `mirror`: a whole project to look at: devices, networks, blocks of every language.
//! - `pictures`: how the devices look, from the TIA Portal of the user and from GSD files.
//! - `find`: searching an import, and the report about it.
//! - `panel`: screens, tags and alarms of a panel.
//! - `refs`: calls and uses in an imported project.
//! - `logic`: everything in a block that runs, also inside a GRAPH sequence.
//! - `trace`: where the program sets a variable, also through the pins of blocks.
//! - `sync`: what is different on the two sides, and one program out of both.
//! - `access`: the group of Windows that TIA Portal asks for.
//! - `service`: the steps of a transfer, for the window and for MCP.
//!
//! Only the engineering project is touched: nothing goes online and nothing is
//! downloaded to a PLC. See docs/TIA_PORTAL.md.

pub mod access;
pub mod bridge;
pub mod commands;
pub mod document;
pub mod export;
pub mod find;
pub mod import;
pub mod logic;
pub mod mirror;
pub mod model;
pub mod panel;
pub mod pictures;
pub mod readable;
pub mod refs;
pub mod service;
pub mod starts;
pub mod sync;
pub mod trace;
pub mod write;
pub(crate) mod xml;

#[cfg(test)]
#[allow(clippy::unwrap_used, clippy::expect_used, clippy::indexing_slicing)]
mod station;
#[cfg(test)]
#[allow(clippy::unwrap_used, clippy::expect_used, clippy::indexing_slicing)]
mod tests;
