//! A project to PLCopen XML.

mod elements;

use super::names::{constant, identifier, iec_address, instance_of, number_type, type_of};
use super::{SPACE, XHTML};
use crate::plc::compiler::{
    Address, BistableOp, CmpOp, EdgeOp, FnOp, LadderElement, MathOp, MemArea, NumType, Rung,
};
use crate::plc::notation::format_address;
use crate::plc::symbols::DataType;
use crate::tia::model::{Findings, Level, Project, Unit, UnitKind};
use crate::tia::xml::Node;
use serde::Serialize;
use std::collections::{BTreeMap, BTreeSet, HashSet};

#[derive(Debug, Serialize)]
pub struct Exported {
    pub xml: String,
    pub findings: Vec<crate::tia::model::Finding>,
    pub networks: usize,
}

/// A variable of all programs.
struct Global {
    name: String,
    data_type: &'static str,
    /// A function block instead of a number.
    block: bool,
    address: Option<String>,
    own: String,
    comment: String,
    start: Option<String>,
}

/// Where the power comes from: elements with their outputs. More than one are parallel branches.
type Power = Vec<(u32, &'static str)>;

struct Writer<'p> {
    project: &'p Project,
    findings: Findings,
    globals: BTreeMap<String, Global>,
    /// Names by address, and the types of numbers that have no tag.
    names: BTreeMap<(MemArea, u16), String>,
    taken: HashSet<String>,
    /// What this program uses.
    used: BTreeSet<String>,
    at: String,
    nodes: Vec<Node>,
    last: u32,
    x: u32,
    y: u32,
    edges: u32,
}

fn position(x: u32, y: u32) -> Node {
    Node::new(
        "position",
        &[("x", &x.to_string()), ("y", &y.to_string())],
        vec![],
    )
}

fn text(content: &str) -> Node {
    Node::leaf("xhtml:p", &[("xmlns:xhtml", XHTML)], content)
}

fn from(power: &Power) -> Node {
    let point = Node::new("relPosition", &[("x", "0"), ("y", "0")], vec![]);
    let lines = power.iter().map(|(id, pin)| {
        let id = id.to_string();
        let mut attrs = vec![("refLocalId", id.as_str())];
        if !pin.is_empty() {
            attrs.push(("formalParameter", *pin));
        }
        Node::new("connection", &attrs, vec![])
    });
    Node::new(
        "connectionPointIn",
        &[],
        std::iter::once(point).chain(lines).collect(),
    )
}

fn out() -> Node {
    let point = Node::new("relPosition", &[("x", "0"), ("y", "0")], vec![]);
    Node::new("connectionPointOut", &[], vec![point])
}

impl Writer<'_> {
    fn say(&mut self, level: Level, message: impl Into<String>) {
        self.findings.add(level, self.at.clone(), message);
    }

    fn id(&mut self) -> u32 {
        self.last += 1;
        self.last
    }

    fn put(&mut self, name: &str, id: u32, attrs: &[(&str, &str)], children: Vec<Node>) {
        let id = id.to_string();
        let mut all = vec![("localId", id.as_str())];
        all.extend(attrs);
        let mut inside = vec![position(self.x, self.y)];
        inside.extend(children);
        self.nodes.push(Node::new(name, &all, inside));
        self.x += 100;
    }

    // -- variables -----------------------------------------------------------------

    fn free(&mut self, wanted: &str) -> String {
        let stem = identifier(wanted);
        let mut name = stem.clone();
        let mut n = 1;
        while !self.taken.insert(name.to_ascii_lowercase()) {
            n += 1;
            name = format!("{stem}_{n}");
        }
        name
    }

    /// The variable at an address; `data_type` counts when no tag tells it.
    fn variable(&mut self, a: &Address, data_type: DataType) -> String {
        if let Some((name, pin)) = instance_of(a) {
            self.used.insert(name.clone());
            return format!("{name}.{pin}");
        }
        let key = (a.area, a.index);
        let known = self.names.get(&key).cloned();
        let name = known.unwrap_or_else(|| {
            let plain = Address {
                bit: None,
                ..a.clone()
            };
            let own = format_address(&plain);
            let tag = self.project.tags.iter();
            let tag = tag.clone().find(|t| (t.area, t.index) == key).cloned();
            let wanted = tag.as_ref().map_or(own.clone(), |t| t.name.clone());
            let name = self.free(&wanted);
            let of = tag.as_ref().map_or(data_type, |t| t.data_type);
            let seeds = |i: u16| {
                let mut all = self.project.seeds.iter();
                all.find(|s| s.area == a.area && s.index == i)
                    .map(|s| s.value)
            };
            let start = match (of, seeds(a.index)) {
                (DataType::Bool, Some(v)) => Some(if v == 0 { "FALSE" } else { "TRUE" }.into()),
                (DataType::DInt | DataType::Real, high) => {
                    let low = seeds(a.index.saturating_add(1));
                    (high.is_some() || low.is_some()).then(|| {
                        let value = Address {
                            area: MemArea::Constant,
                            index: low.unwrap_or(0),
                            bit: None,
                            high: Some(high.unwrap_or(0)),
                        };
                        constant(number_type(of), &value)
                    })
                }
                (_, Some(v)) => {
                    let value = Address {
                        area: MemArea::Constant,
                        index: v,
                        bit: None,
                        high: None,
                    };
                    Some(constant(number_type(of), &value))
                }
                _ => None,
            };
            let global = Global {
                name: name.clone(),
                data_type: type_of(of),
                block: false,
                address: iec_address(a.area, a.index),
                own,
                comment: tag.map(|t| t.comment).unwrap_or_default(),
                start,
            };
            self.globals.insert(name.clone(), global);
            self.names.insert(key, name.clone());
            name
        });
        self.used.insert(name.clone());
        match a.bit {
            Some(bit) => {
                self.say(
                    Level::Info,
                    format!("{name}.{bit} is a bit of a word, which not every tool reads"),
                );
                format!("{name}.{bit}")
            }
            None => name,
        }
    }

    fn bit(&mut self, a: &Address) -> String {
        self.variable(a, DataType::Bool)
    }

    fn number(&mut self, a: &Address, data_type: NumType) -> String {
        if a.area == MemArea::Constant {
            return constant(data_type, a);
        }
        let of = match data_type {
            NumType::Word => DataType::Word,
            NumType::Int => DataType::Int,
            NumType::DInt => DataType::DInt,
            NumType::Real => DataType::Real,
        };
        self.variable(a, of)
    }

    fn instance(&mut self, name: String, kind: &'static str) -> String {
        self.used.insert(name.clone());
        self.globals.entry(name.clone()).or_insert(Global {
            name: name.clone(),
            data_type: kind,
            block: true,
            address: None,
            own: String::new(),
            comment: String::new(),
            start: None,
        });
        name
    }

    // -- networks and programs -----------------------------------------------------

    fn network(&mut self, rung: &Rung) {
        self.x = 20;
        if !rung.comment.trim().is_empty() {
            let id = self.id();
            let content = Node::new("content", &[], vec![text(rung.comment.trim())]);
            self.put(
                "comment",
                id,
                &[("height", "20"), ("width", "400")],
                vec![content],
            );
            self.x = 20;
            self.y += 40;
        }
        let rail = self.id();
        let mut point = out();
        point.set("formalParameter", "");
        self.put("leftPowerRail", rail, &[], vec![point]);
        let mut power = vec![(rail, "")];
        if !rung.or_branches.is_empty() {
            power = self.parallel(&rung.or_branches, &power);
        }
        let power = self.series(&rung.elements, power);
        let id = self.id();
        self.put("rightPowerRail", id, &[], vec![from(&power)]);
        let tall = |e: &LadderElement| match e {
            LadderElement::ParallelGroup { branches, .. } => branches.len(),
            _ => 1,
        };
        let rows = rung
            .elements
            .iter()
            .map(tall)
            .chain([rung.or_branches.len()]);
        self.y += 100 + 60 * rows.max().unwrap_or(1) as u32;
    }

    fn unit(&mut self, unit: &Unit, name: &str) -> (Node, usize) {
        (self.nodes, self.last, self.y) = (Vec::new(), 0, 20);
        self.used.clear();
        let mut count = 0;
        for (i, rung) in unit.program.rungs.iter().enumerate() {
            self.at = format!("{}, Network {i}", unit.name);
            if !rung.enabled {
                self.say(Level::Warning, "is switched off here and was left out");
                continue;
            }
            count += 1;
            self.network(rung);
        }
        let used: Vec<Node> = self
            .used
            .iter()
            .filter_map(|name| self.globals.get(name))
            .map(|g| Node::new("variable", &[("name", &g.name)], vec![type_node(g)]))
            .collect();
        let mut inside = Vec::new();
        if !used.is_empty() {
            inside.push(Node::new("externalVars", &[], used));
        }
        let mut children = vec![
            Node::new("interface", &[], inside),
            Node::new(
                "body",
                &[],
                vec![Node::new("LD", &[], std::mem::take(&mut self.nodes))],
            ),
        ];
        if !unit.description.trim().is_empty() {
            let about = vec![text(unit.description.trim())];
            children.push(Node::new("documentation", &[], about));
        }
        (
            Node::new("pou", &[("name", name), ("pouType", "program")], children),
            count,
        )
    }
}

fn type_node(g: &Global) -> Node {
    let of = match g.block {
        true => Node::new("derived", &[("name", g.data_type)], vec![]),
        false => Node::new(g.data_type, &[], vec![]),
    };
    Node::new("type", &[], vec![of])
}

/// The programs in the order in which they run: one, and then what it calls.
fn order(project: &Project) -> Vec<&Unit> {
    fn add<'p>(project: &'p Project, id: &str, done: &mut Vec<&'p Unit>) {
        let found = project.programs.iter().find(|u| u.id == id);
        if let Some(unit) = found.filter(|u| !done.iter().any(|d| d.id == u.id)) {
            done.push(unit);
            unit.calls.iter().for_each(|id| add(project, id, done));
        }
    }
    let mut done = Vec::new();
    let main = project.programs.iter().find(|u| u.kind == UnitKind::Main);
    if let Some(main) = main {
        add(project, &main.id, &mut done);
    }
    done
}

/// `now` is the time for the header, as `2026-12-30T12:00:00`.
pub fn write(project: &Project, now: &str) -> Exported {
    let mut w = Writer {
        project,
        findings: Findings::default(),
        globals: BTreeMap::new(),
        names: BTreeMap::new(),
        taken: HashSet::new(),
        used: BTreeSet::new(),
        at: String::new(),
        nodes: Vec::new(),
        last: 0,
        x: 0,
        y: 0,
        edges: 0,
    };
    // Tags may not take the names of timers and counters.
    for n in 0..256 {
        w.taken.extend([format!("t{n}"), format!("c{n}")]);
    }
    let ordered = order(project);
    for unit in &project.programs {
        if !ordered.iter().any(|u| u.id == unit.id) {
            w.at = unit.name.clone();
            w.say(Level::Warning, "is not called by Main and was left out");
        }
    }
    let (mut pous, mut calls, mut networks) = (Vec::new(), Vec::new(), 0);
    for unit in ordered {
        if unit.program.rungs.is_empty() {
            continue;
        }
        let name = w.free(&unit.name);
        let (pou, count) = w.unit(unit, &name);
        networks += count;
        pous.push(pou);
        let instance = format!("run_{name}");
        calls.push(Node::new(
            "pouInstance",
            &[("name", &instance), ("typeName", &name)],
            vec![],
        ));
    }
    // Tags that no network uses are kept too.
    w.at = "tags".into();
    for tag in &project.tags {
        w.variable(&super::names::place(tag.area, tag.index), tag.data_type);
    }
    let globals = w.globals.values().map(|g| {
        let mut children = vec![type_node(g)];
        if let Some(start) = &g.start {
            let value = Node::new("simpleValue", &[("value", start)], vec![]);
            children.push(Node::new("initialValue", &[], vec![value]));
        }
        let about = [g.own.as_str(), g.comment.trim()].map(|t| (!t.is_empty()).then_some(t));
        let about: Vec<&str> = about.into_iter().flatten().collect();
        if !about.is_empty() {
            children.push(Node::new(
                "documentation",
                &[],
                vec![text(&about.join(" · "))],
            ));
        }
        let mut attrs = vec![("name", g.name.as_str())];
        attrs.extend(g.address.as_ref().map(|a| ("address", a.as_str())));
        Node::new("variable", &attrs, children)
    });
    let globals = Node::new("globalVars", &[], globals.collect());
    let task = [
        ("name", "Cyclic"),
        ("interval", "T#20ms"),
        ("priority", "0"),
    ];
    let task = Node::new("task", &task, calls);
    let resource = Node::new("resource", &[("name", "PLC")], vec![task]);
    let configuration = Node::new(
        "configuration",
        &[("name", "Configuration")],
        vec![resource, globals],
    );
    let scale = |name| {
        let scaling = Node::new("scaling", &[("x", "1"), ("y", "1")], vec![]);
        Node::new(name, &[], vec![scaling])
    };
    let header = [
        ("companyName", ""),
        ("productName", "PLC Ladder Simulator Pro"),
        ("productVersion", env!("CARGO_PKG_VERSION")),
        ("creationDateTime", now),
    ];
    let coordinates = Node::new(
        "coordinateInfo",
        &[],
        ["fbd", "ld", "sfc"].map(scale).into(),
    );
    let root = Node::new(
        "project",
        &[("xmlns", SPACE)],
        vec![
            Node::new("fileHeader", &header, vec![]),
            Node::new(
                "contentHeader",
                &[("name", &project.name)],
                vec![coordinates],
            ),
            Node::new(
                "types",
                &[],
                vec![
                    Node::new("dataTypes", &[], vec![]),
                    Node::new("pous", &[], pous),
                ],
            ),
            Node::new(
                "instances",
                &[],
                vec![Node::new("configurations", &[], vec![configuration])],
            ),
        ],
    );
    Exported {
        xml: format!(
            "<?xml version=\"1.0\" encoding=\"utf-8\"?>\n{}",
            root.write()
        ),
        findings: w.findings.0,
        networks,
    }
}
