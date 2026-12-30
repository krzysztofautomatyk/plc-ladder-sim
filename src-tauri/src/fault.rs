//! Errors as a code with its values, so that the window can say them in its own language
//! and find the network without reading an English sentence. The sentence stays beside it
//! for the logs, the audit trail and AI clients.

use serde::Serialize;
use std::collections::BTreeMap;

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Fault {
    pub code: &'static str,
    #[serde(skip_serializing_if = "BTreeMap::is_empty")]
    pub params: BTreeMap<&'static str, String>,
}

impl Fault {
    pub fn new<const N: usize>(code: &'static str, params: [(&'static str, String); N]) -> Self {
        Self {
            code,
            params: params.into_iter().collect(),
        }
    }
}

pub trait Coded: std::fmt::Display {
    fn fault(&self) -> Fault;
}
