//! Transfer of a Siemens project to TIA Portal and back, over TIA Portal Openness.
//!
//! - `model`: the project, and what the transfer reports about it.
//! - `export`, `import`: SimaticML, without TIA Portal and without Windows.
//! - `bridge`: the worker in C# that talks to TIA Portal.
//! - `mirror`: a whole project to look at: devices, networks, blocks of every language.
//! - `sync`: what is different on the two sides, and one program out of both.
//! - `access`: the group of Windows that TIA Portal asks for.
//! - `service`: the steps of a transfer, for the window and for MCP.
//!
//! Only the engineering project is touched: nothing goes online and nothing is
//! downloaded to a PLC. See docs/TIA_PORTAL.md.

#![deny(clippy::unwrap_used, clippy::expect_used, clippy::indexing_slicing)]

pub mod access;
pub mod bridge;
pub mod commands;
pub mod export;
pub mod import;
pub mod mirror;
pub mod model;
pub mod service;
pub mod sync;
mod xml;

#[cfg(test)]
#[allow(clippy::unwrap_used, clippy::expect_used, clippy::indexing_slicing)]
mod station;
#[cfg(test)]
#[allow(clippy::unwrap_used, clippy::expect_used, clippy::indexing_slicing)]
mod tests;
