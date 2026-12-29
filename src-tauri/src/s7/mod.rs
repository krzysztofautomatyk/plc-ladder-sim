//! Simulates a CPU of Siemens: runs the blocks of an imported project of TIA Portal.
//!
//! `scl`, `graph`, `stl` and `seq` read the languages, `lower` and `lib` find what names
//! and instructions mean, `ir` is what comes out, and `exec` runs it.
//!
//! A simulator to learn and to try things with. It takes the place of no real CPU and of
//! no test on it, least of all for a safety program.

pub mod build;
pub mod commands;
pub mod drive;
pub mod effects;
pub mod example;
pub mod exec;
pub mod fast;
pub mod find;
pub mod graph;
pub mod ir;
pub mod lean;
pub mod lib;
pub mod lower;
pub mod mem;
pub mod plant;
pub mod scene;
pub mod scl;
pub mod seq;
pub mod signals;
pub mod sim;
pub mod stl;
pub mod trial;
pub mod types;
pub mod value;

#[cfg(test)]
#[allow(clippy::unwrap_used, clippy::indexing_slicing)]
mod set_tests;
#[cfg(test)]
#[allow(clippy::unwrap_used, clippy::indexing_slicing)]
mod signal_tests;
#[cfg(test)]
#[allow(clippy::unwrap_used, clippy::indexing_slicing)]
mod tests;
