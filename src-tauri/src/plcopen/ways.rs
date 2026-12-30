//! The lines of a ladder diagram: from a coil back to the rail, as series and parallel branches.

use crate::tia::xml::Node;
use std::collections::HashMap;

/// An output of an element.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord)]
pub(super) struct Source {
    pub(super) id: u32,
    pub(super) pin: String,
}

pub(super) struct Diagram<'n> {
    pub(super) nodes: HashMap<u32, &'n Node>,
    /// In the order of the file.
    pub(super) order: Vec<u32>,
}

/// The rail, whichever element draws it.
pub(super) const RAIL: u32 = 0;

pub(super) type Way<T> = Result<T, String>;

fn number(node: &Node, name: &str) -> Option<u32> {
    // The rail has a number of its own here, so 0 of a file is another one.
    let n: u32 = node.attr(name)?.trim().parse().ok()?;
    n.checked_add(1)
}

fn sources(point: Option<&Node>) -> Vec<Source> {
    let lines = point.into_iter().flat_map(|p| p.all("connection"));
    lines
        .filter_map(|c| {
            Some(Source {
                id: number(c, "refLocalId")?,
                pin: c.attr("formalParameter").unwrap_or_default().to_uppercase(),
            })
        })
        .collect()
}

impl<'n> Diagram<'n> {
    pub(super) fn new(body: &'n Node) -> Self {
        let mut out = Self {
            nodes: HashMap::new(),
            order: Vec::new(),
        };
        for node in &body.children {
            if let Some(id) = number(node, "localId") {
                out.nodes.insert(id, node);
                out.order.push(id);
            }
        }
        out
    }

    pub(super) fn kind(&self, id: u32) -> &str {
        self.nodes.get(&id).map_or("", |n| n.name.as_str())
    }

    /// `TON`, `ADD`; empty for what is no block.
    pub(super) fn block(&self, id: u32) -> String {
        let node = self.nodes.get(&id).filter(|n| n.name == "block");
        let name = node.and_then(|n| n.attr("typeName"));
        name.unwrap_or_default().to_uppercase()
    }

    /// What is connected to an input; for an element with one input `pin` is empty.
    pub(super) fn feeds(&self, id: u32, pin: &str) -> Vec<Source> {
        let Some(node) = self.nodes.get(&id) else {
            return Vec::new();
        };
        if node.name != "block" {
            return sources(node.child("connectionPointIn"));
        }
        let mut inputs = node.child("inputVariables").into_iter();
        let mut inputs = inputs.by_ref().flat_map(|v| v.all("variable"));
        let found = inputs.find(|v| {
            let name = v.attr("formalParameter").unwrap_or_default();
            name.eq_ignore_ascii_case(pin)
        });
        sources(found.and_then(|v| v.child("connectionPointIn")))
    }

    /// The input through which the power goes. `None`: the element begins a line itself.
    fn power_pin(&self, id: u32) -> Option<&'static str> {
        Some(match self.block(id).as_str() {
            "TON" | "TOF" | "TP" | "TONR" => "IN",
            "CTU" | "CTUD" => "CU",
            "CTD" => "CD",
            "R_TRIG" | "F_TRIG" => "CLK",
            "RS" => "S",
            "SR" => "R",
            "AND" => "IN1",
            "" => "",
            _ if self.feeds(id, "EN").is_empty() => return None,
            _ => "EN",
        })
    }

    /// Where its power comes from. A coil passes on what it gets, so it is stepped over.
    pub(super) fn power(&self, id: u32) -> Vec<Source> {
        let Some(pin) = self.power_pin(id) else {
            return vec![Source {
                id: RAIL,
                pin: String::new(),
            }];
        };
        self.real(self.feeds(id, pin), 0)
    }

    fn real(&self, all: Vec<Source>, depth: usize) -> Vec<Source> {
        let mut out: Vec<Source> = Vec::new();
        for source in all {
            let more = match self.kind(source.id) {
                "leftPowerRail" => vec![Source {
                    id: RAIL,
                    pin: String::new(),
                }],
                "coil" if depth < 64 => self.real(self.feeds(source.id, ""), depth + 1),
                _ => vec![source],
            };
            for one in more {
                if !out.contains(&one) {
                    out.push(one);
                }
            }
        }
        out
    }

    /// The elements that every line from here to the rail goes through, the nearest first.
    fn chain(&self, id: u32, depth: usize) -> Way<Vec<u32>> {
        if depth > 500 {
            return Err("the lines go round in a circle".into());
        }
        if id == RAIL {
            return Ok(vec![RAIL]);
        }
        let before = self.common(&self.power(id), depth + 1)?;
        let mut out = vec![id];
        out.extend(self.chain(before, depth + 1)?);
        Ok(out)
    }

    /// The nearest element behind which all these lines begin.
    pub(super) fn common(&self, all: &[Source], depth: usize) -> Way<u32> {
        let mut chains = Vec::new();
        for source in all {
            chains.push(self.chain(source.id, depth + 1)?);
        }
        let mut chains = chains.into_iter();
        let first = chains.next().ok_or("an input is not connected")?;
        let rest: Vec<Vec<u32>> = chains.collect();
        let found = first.iter().find(|id| rest.iter().all(|c| c.contains(id)));
        Ok(found.copied().unwrap_or(RAIL))
    }
}
