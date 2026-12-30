//! PLCopen XML to a project.

mod elements;
mod variables;

use super::names::{data_type, from_iec, milliseconds, number_type, place};
use super::ways::{Diagram, Source, Way, RAIL};
use crate::plc::compiler::{
    Address, BistableOp, CmpOp, EdgeOp, FnOp, LadderElement, LadderProgram, MathOp, MemArea,
    NumType, Rung,
};
use crate::plc::memory::{COUNTER_HR_BASE, TIMER_HR_BASE};
use crate::plc::notation::{format_address, parse_address};
use crate::plc::symbols::{DataType, PlcSymbol};
use crate::tia::model::{Finding, Findings, Level, Project, StartValue, Unit, UnitKind};
use crate::tia::xml::{self, Node};
use serde::Serialize;
use std::collections::{BTreeMap, HashMap, HashSet};

#[derive(Debug, Serialize)]
pub struct Imported {
    pub project: Project,
    pub findings: Vec<Finding>,
    pub networks: usize,
    /// Networks that are not here, each with a finding.
    pub skipped: usize,
}

#[derive(Debug, Clone)]
enum Variable {
    At(Address, DataType),
    /// A function block with its number: a timer or a counter.
    Block(bool, u16),
    /// R_TRIG and the like, whose state the element keeps itself.
    Own,
}

#[derive(Default)]
struct Reader {
    findings: Findings,
    project: Project,
    /// By program and name in small letters; the empty program is for all.
    variables: HashMap<(String, String), Variable>,
    taken: HashSet<(MemArea, u16)>,
    timers: HashSet<u16>,
    counters: HashSet<u16>,
    pou: String,
    at: String,
    ids: u32,
    skipped: usize,
    networks: usize,
    /// Blocks of this program that a network has already.
    done: HashMap<u32, Option<Address>>,
}

fn list<'n>(node: Option<&'n Node>, kinds: &'n [&str]) -> impl Iterator<Item = &'n Node> {
    let lists = node.into_iter().flat_map(|n| &n.children);
    let lists = lists.filter(move |n| kinds.contains(&n.name.as_str()));
    lists.flat_map(|n| n.all("variable"))
}

const OWN: [&str; 4] = ["R_TRIG", "F_TRIG", "RS", "SR"];
const TIMERS: [&str; 4] = ["TON", "TOF", "TP", "TONR"];
const COUNTERS: [&str; 3] = ["CTU", "CTD", "CTUD"];
const COMPARE: [(&str, CmpOp); 6] = [
    ("EQ", CmpOp::Eq),
    ("NE", CmpOp::Ne),
    ("GT", CmpOp::Gt),
    ("GE", CmpOp::Ge),
    ("LT", CmpOp::Lt),
    ("LE", CmpOp::Le),
];

fn documentation(node: &Node) -> String {
    fn all(node: &Node, out: &mut String) {
        out.push_str(node.text.trim());
        node.children.iter().for_each(|c| all(c, out));
    }
    let mut out = String::new();
    if let Some(about) = node.child("documentation") {
        all(about, &mut out);
    }
    out
}

impl Reader {
    fn say(&mut self, level: Level, message: impl Into<String>) {
        self.findings.add(level, self.at.clone(), message);
    }

    fn id(&mut self) -> String {
        self.ids += 1;
        format!("po_{}", self.ids)
    }

    /// The lines from `sources` back to `stop`, the first element first.
    fn series(
        &mut self,
        d: &Diagram,
        sources: &[Source],
        stop: u32,
        out: &mut Vec<LadderElement>,
    ) -> Way<()> {
        let joint = d.common(sources, 0)?;
        self.up_to(d, joint, stop, out)?;
        if let [source] = sources {
            let main = ["", "Q", "QU", "Q1", "ENO", "OUT"];
            if !main.contains(&source.pin.as_str()) {
                return Err(format!("the power comes from {}", source.pin));
            }
            return Ok(());
        }
        let mut branches = Vec::new();
        for source in sources {
            let mut branch = Vec::new();
            self.series(d, std::slice::from_ref(source), joint, &mut branch)?;
            if branch.is_empty() {
                return Err("a line without an element bridges the others".into());
            }
            if branch
                .iter()
                .any(|e| matches!(e, LadderElement::ParallelGroup { .. }))
            {
                return Err("parallel branches inside a branch cannot be drawn here".into());
            }
            branches.push(branch);
        }
        out.push(LadderElement::ParallelGroup {
            id: self.id(),
            branches,
        });
        Ok(())
    }

    /// Everything up to the element `id`, which is the last one.
    fn up_to(&mut self, d: &Diagram, id: u32, stop: u32, out: &mut Vec<LadderElement>) -> Way<()> {
        if id == stop || id == RAIL {
            return Ok(());
        }
        match self.done.get(&id).cloned() {
            // Its output is known by now: the block itself stands in another network.
            Some(Some(address)) => {
                out.push(LadderElement::ContactNo {
                    id: self.id(),
                    address,
                });
                return Ok(());
            }
            // A calculation passes the power on; it is not done a second time.
            Some(None) => return self.series(d, &d.power(id), stop, out),
            None => {}
        }
        self.series(d, &d.power(id), stop, out)?;
        let made = self.element(d, id)?;
        match made.as_slice() {
            [LadderElement::Bistable { address, .. }] => {
                self.done.insert(id, Some(address.clone()));
            }
            [LadderElement::Math { .. }
            | LadderElement::Move { .. }
            | LadderElement::Convert { .. }
            | LadderElement::Function { .. }] => {
                self.done.insert(id, None);
            }
            [LadderElement::Edge { .. }] => {
                self.done.insert(id, None);
            }
            [one] => {
                if let Some(q) = output_of(one) {
                    self.done.insert(id, Some(q));
                }
            }
            _ => {}
        }
        out.extend(made);
        Ok(())
    }

    fn coil(&mut self, node: &Node) -> Way<LadderElement> {
        let text = node.child("variable").map(|v| v.text.trim());
        let address = self.bit(text.ok_or("a coil has no variable")?)?;
        let id = self.id();
        let not = node.attr("negated") == Some("true");
        if node.attr("edge").unwrap_or("none") != "none" {
            return Err("a coil with an edge does not exist here".into());
        }
        Ok(match (node.attr("storage").unwrap_or("none"), not) {
            ("set", false) => LadderElement::CoilSet { id, address },
            ("reset", false) => LadderElement::CoilReset { id, address },
            ("none", true) => LadderElement::CoilNegated { id, address },
            ("none", false) => LadderElement::Coil { id, address },
            _ => return Err("a negated coil that keeps its value does not exist here".into()),
        })
    }

    fn ladder(&mut self, d: &Diagram) -> Vec<Rung> {
        self.done.clear();
        // What gives its power to nobody ends a network; a coil always does.
        let givers: HashSet<u32> = d
            .order
            .iter()
            .filter(|id| !matches!(d.kind(**id), "rightPowerRail" | "outVariable"))
            .flat_map(|id| {
                let second = match d.block(*id).as_str() {
                    "AND" => d.feeds(*id, "IN2"),
                    _ => Vec::new(),
                };
                d.power(*id).into_iter().chain(second)
            })
            .map(|s| s.id)
            .collect();
        let mut groups: Vec<(Vec<Source>, Vec<u32>)> = Vec::new();
        for id in &d.order {
            let coil = d.kind(*id) == "coil";
            if !coil && (d.kind(*id) != "block" || givers.contains(id)) {
                continue;
            }
            let mut from = d.power(*id);
            if !coil {
                from = vec![Source {
                    id: *id,
                    pin: String::new(),
                }];
            }
            from.sort();
            match groups.iter_mut().find(|(known, _)| *known == from) {
                Some((_, sinks)) if coil => sinks.push(*id),
                _ => groups.push((from, if coil { vec![*id] } else { vec![] })),
            }
        }
        let mut comments: Vec<(usize, String)> = Vec::new();
        for (i, id) in d.order.iter().enumerate() {
            if let Some(node) = d.nodes.get(id).filter(|n| n.name == "comment") {
                let mut text = String::new();
                fn all(node: &Node, out: &mut String) {
                    out.push_str(node.text.trim());
                    node.children.iter().for_each(|c| all(c, out));
                }
                all(node, &mut text);
                comments.push((i, text));
            }
        }
        let mut rungs = Vec::new();
        for (n, (from, sinks)) in groups.into_iter().enumerate() {
            self.at = format!("{}, Network {n}", self.pou);
            let before = self.done.clone();
            let made = self.rung(d, &from, &sinks);
            let last = from.iter().map(|s| s.id).chain(sinks).max();
            let place = d.order.iter().position(|id| Some(*id) == last);
            let near = comments.iter().rposition(|(i, _)| Some(*i) < place);
            let comment = near.map(|i| comments.remove(i).1).unwrap_or_default();
            match made {
                Ok(mut elements) => {
                    let mut or_branches = Vec::new();
                    if let Some(LadderElement::ParallelGroup { branches, .. }) = elements.first() {
                        or_branches = branches.clone();
                        elements.remove(0);
                    }
                    self.networks += 1;
                    rungs.push(Rung {
                        id: self.id(),
                        comment,
                        elements,
                        or_branches,
                        enabled: true,
                    });
                }
                Err(why) => {
                    self.done = before;
                    self.skipped += 1;
                    self.say(Level::Warning, format!("this network was left out: {why}"));
                }
            }
        }
        rungs
    }

    fn rung(&mut self, d: &Diagram, from: &[Source], sinks: &[u32]) -> Way<Vec<LadderElement>> {
        let mut out = Vec::new();
        self.series(d, from, RAIL, &mut out)?;
        for id in sinks {
            let node = d.nodes.get(id).copied().ok_or("a coil is gone")?;
            out.push(self.coil(node)?);
        }
        Ok(out)
    }

    fn unit(&mut self, node: &Node, name: &str) -> Option<Unit> {
        self.pou = name.to_string();
        self.at = name.to_string();
        let interface = node.child("interface");
        let own = [
            "localVars",
            "tempVars",
            "inputVars",
            "outputVars",
            "inOutVars",
        ];
        for variable in list(interface, &own) {
            self.declare(name, variable);
        }
        // Outside variables that nobody declares.
        for variable in list(interface, &["externalVars", "globalVars"]) {
            let name = variable.attr("name").unwrap_or_default();
            if self.find(name).is_none() {
                self.declare("", variable);
            }
        }
        let bodies = node.all("body").flat_map(|b| &b.children);
        let mut rungs = Vec::new();
        for body in bodies {
            match body.name.as_str() {
                "LD" => {
                    let made = self.ladder(&Diagram::new(body));
                    rungs.extend(made);
                }
                other @ ("ST" | "IL" | "FBD" | "SFC") => {
                    self.at = name.to_string();
                    self.skipped += 1;
                    self.say(
                        Level::Warning,
                        format!("is written in {other}; only LD can be read"),
                    );
                }
                _ => {}
            }
        }
        (!rungs.is_empty()).then(|| Unit {
            id: format!("po_{}", self.id()),
            name: name.chars().take(60).collect(),
            kind: UnitKind::Program,
            description: documentation(node),
            calls: Vec::new(),
            program: program(name, rungs),
        })
    }
}

fn program(name: &str, rungs: Vec<Rung>) -> LadderProgram {
    LadderProgram {
        name: name.into(),
        version: "1.0.0".into(),
        description: String::new(),
        rungs,
        metadata: BTreeMap::new(),
    }
}

/// `Q` of a timer or a counter as a bit.
fn output_of(e: &LadderElement) -> Option<Address> {
    use LadderElement as E;
    let index = match e {
        E::Ton { timer_index: n, .. }
        | E::Tof { timer_index: n, .. }
        | E::Tp { timer_index: n, .. }
        | E::Rto { timer_index: n, .. } => TIMER_HR_BASE + 2 * n + 1,
        E::Ctu {
            counter_index: n, ..
        }
        | E::Ctd {
            counter_index: n, ..
        }
        | E::Ctud {
            counter_index: n, ..
        } => COUNTER_HR_BASE + 2 * n + 1,
        _ => return None,
    };
    Some(place(MemArea::Holding, index))
}

pub fn read(text: &str) -> Result<Imported, String> {
    let root = xml::parse(text)?;
    if root.name != "project" || root.child("types").is_none() {
        return Err("this is no PLCopen file".into());
    }
    let mut r = Reader::default();
    let header = root.child("contentHeader").and_then(|h| h.attr("name"));
    r.project.name = header.unwrap_or_default().trim().to_string();
    if r.project.name.is_empty() {
        r.project.name = "PLCopen".into();
    }
    let configurations = root
        .child("instances")
        .and_then(|i| i.child("configurations"));
    let configurations: Vec<&Node> = configurations
        .into_iter()
        .flat_map(|c| c.all("configuration"))
        .collect();
    let resources: Vec<&Node> = configurations
        .iter()
        .flat_map(|c| c.all("resource"))
        .collect();
    r.at = "globals".into();
    // Those with an address of their own first, so that no other variable takes it.
    let globals: Vec<&Node> = configurations
        .iter()
        .chain(&resources)
        .flat_map(|c| list(Some(c), &["globalVars"]))
        .collect();
    let (placed, free): (Vec<&Node>, Vec<&Node>) = globals.into_iter().partition(|v| {
        v.attr("address").is_some()
            || parse_address(documentation(v).split(' ').next().unwrap_or_default()).is_some()
    });
    for variable in placed.into_iter().chain(free) {
        r.declare("", variable);
    }
    let pous = root.child("types").and_then(|t| t.child("pous"));
    let pous: Vec<&Node> = pous.into_iter().flat_map(|p| p.all("pou")).collect();
    let mut units = BTreeMap::new();
    for pou in &pous {
        let name = pou.attr("name").unwrap_or_default().to_string();
        r.at.clone_from(&name);
        if pou.attr("pouType") != Some("program") {
            r.skipped += 1;
            r.say(
                Level::Warning,
                "functions and function blocks of a project are not read, only programs",
            );
            continue;
        }
        if let Some(unit) = r.unit(pou, &name) {
            units.insert(name, unit);
        }
    }
    // In the order of the tasks; the programs that none calls come behind them.
    let tasks = resources.iter().flat_map(|res| {
        let of_tasks = res.all("task").flat_map(|t| t.all("pouInstance"));
        of_tasks.chain(res.all("pouInstance"))
    });
    let mut wanted: Vec<String> = tasks
        .filter_map(|i| i.attr("typeName").map(str::to_string))
        .collect();
    wanted.extend(
        pous.iter()
            .filter_map(|p| p.attr("name").map(str::to_string)),
    );
    let mut programs = Vec::new();
    let mut calls = Vec::new();
    for name in wanted {
        if let Some(unit) = units.remove(&name) {
            calls.push(unit.id.clone());
            programs.push(unit);
        }
    }
    if programs.is_empty() {
        let first = r.findings.0.first();
        let why = first.map_or(String::new(), |f| format!(": {}: {}", f.at, f.message));
        return Err(format!("there is no ladder program in the file{why}"));
    }
    programs.insert(
        0,
        Unit {
            id: "main".into(),
            name: "Main".into(),
            kind: UnitKind::Main,
            description: String::new(),
            calls,
            program: program("Main", Vec::new()),
        },
    );
    r.project.programs = programs;
    Ok(Imported {
        project: r.project,
        findings: r.findings.0,
        networks: r.networks,
        skipped: r.skipped,
    })
}
