//! Projects as PLCopen XML (IEC 61131-10, the scheme TC6 2.01), which CODESYS, OpenPLC and other tools
//! read and write. Only ladder diagrams: a network that cannot be said the other way round is left out
//! and named, never changed in silence.
//!
//! Inputs and outputs have IEC addresses. Markers and registers go as variables without one, because
//! `%M` of the standard lays bits and words over each other and the simulator does not; our own address
//! stands in the documentation of the variable, so a file of ours comes back as it was.

mod names;
mod ways;

mod read;
mod write;

pub use read::{read, Imported};
pub use write::{write, Exported};

/// Of the scheme; the namespace names the version.
const SPACE: &str = "http://www.plcopen.org/xml/tc6_0201";
const XHTML: &str = "http://www.w3.org/1999/xhtml";

#[cfg(test)]
#[allow(clippy::unwrap_used, clippy::indexing_slicing)]
mod tests;
