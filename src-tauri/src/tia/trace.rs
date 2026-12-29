//! Where the program sets a variable, and under which condition.
//!
//! A signal is often set far away from its name: inside a function block it is `#out`, and in
//! a function it is a pin that a call has connected. This goes through the pins, and gives
//! the condition back with names that the whole program knows, so that the simulated CPU can
//! say what it is now.
//!
//! It is a help to find the place and no proof: pointers, absolute addresses and the branches
//! of a text around an assignment are not followed.

mod calls;
mod reader;
mod text;

pub use calls::*;
use text::*;

use super::mirror::{Body, Graph, Item, MirrorCpu, Part};
use super::readable::{same, Bond, Ex};
use serde::Serialize;
use std::cell::Cell;
use std::collections::{BTreeMap, HashMap, HashSet};

const MAX_WRITERS: usize = 60;

const MAX_NEEDS: usize = 40;

const MAX_TEXT: usize = 300;

/// Blocks inside each other.
const MAX_DEPTH: usize = 8;

/// Boxes of one condition; a branch that many use would grow without an end.
const MAX_BOXES: u32 = 2_000;

/// A place that sets the variable.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize)]
pub struct Writer {
    pub item: usize,
    /// Counted from 1; 0 is not in a network.
    pub network: usize,
    /// `assign`, `set`, `reset`, `value`, `text` or `step`.
    pub how: &'static str,
    /// The box and its pin, or the step.
    pub at: String,
    /// The variable as it is called there.
    pub operand: String,
    /// When it is TRUE, set or reset; empty if this cannot be told.
    pub condition: String,
    /// It takes a change of the condition, for one scan.
    pub edge: bool,
    /// Variables that go into it.
    pub needs: Vec<String>,
    /// The line of a text, and what stands there.
    pub line: usize,
    pub text: String,
}

#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize)]
pub struct Origin {
    pub writers: Vec<Writer>,
    /// The block that sets it has no code in the import, such as one of Safety.
    pub closed: String,
}

/// What the local names of a block are outside of it.
#[derive(Debug, Clone, Default)]
struct Bound {
    /// The instance; empty if it is not known or there is none.
    instance: String,
    pins: BTreeMap<String, String>,
}

struct Site<'a> {
    item: &'a Item,
    graph: &'a Graph,
    part: &'a Part,
}

struct Tracer<'a> {
    cpu: &'a MirrorCpu,
    names: HashMap<String, &'a Item>,
    /// Calls by the name of the block, and by a global instance.
    calls: HashMap<String, Vec<Site<'a>>>,
    seen: HashSet<String>,
    out: Origin,
}

/// A graph that is being read, in the block that it is in.
struct Reader<'t, 'a> {
    tracer: &'t Tracer<'a>,
    item: &'a Item,
    graph: &'a Graph,
    bound: &'t Bound,
    edge: Cell<bool>,
    boxes: Cell<u32>,
}
impl<'a> Tracer<'a> {
    fn new(cpu: &'a MirrorCpu) -> Self {
        let blocks = || {
            cpu.items
                .iter()
                .filter(|i| i.kind == "block" || i.kind == "system")
        };
        let mut calls: HashMap<String, Vec<Site>> = HashMap::new();
        for item in blocks() {
            for graph in item.body.iter().flat_map(graphs).filter_map(|(_, _, g)| g) {
                for part in graph.parts.iter().filter(|p| !p.call.is_empty()) {
                    let mut add = |key: String| {
                        calls
                            .entry(key)
                            .or_default()
                            .push(Site { item, graph, part });
                    };
                    add(part.name.to_lowercase());
                    if part.instance.starts_with('"') {
                        add(part.instance.to_lowercase());
                    }
                }
            }
        }
        Self {
            cpu,
            names: blocks().map(|i| (i.name.to_lowercase(), i)).collect(),
            calls,
            seen: HashSet::new(),
            out: Origin::default(),
        }
    }

    fn full(&self, item: &Item, bound: &Bound, operand: &str) -> String {
        if !operand.starts_with('#') {
            return operand.to_string();
        }
        let Some((name, rest)) = first_name(operand) else {
            return operand.to_string();
        };
        if let Some(outside) = bound.pins.get(&name.to_lowercase()) {
            let simple = end_of(outside) == outside.len();
            match (rest.is_empty(), simple) {
                (_, true) => return format!("{outside}{rest}"),
                (true, false) => return format!("({outside})"),
                _ => {}
            }
        }
        let held = item.body.iter().flat_map(|b| &b.sections).any(|s| {
            !matches!(s.name.as_str(), "Temp" | "Constant" | "Return")
                && s.members.iter().any(|m| same(&m.name, name))
        });
        match bound.instance.is_empty() || !held {
            true => operand.to_string(),
            false => {
                let inner = operand.strip_prefix('#').unwrap_or(operand);
                format!("{}.{inner}", bound.instance)
            }
        }
    }

    fn reader<'t>(&'t self, item: &'a Item, graph: &'a Graph, bound: &'t Bound) -> Reader<'t, 'a> {
        Reader {
            tracer: self,
            item,
            graph,
            bound,
            edge: Cell::new(false),
            boxes: Cell::new(0),
        }
    }

    /// What a call connects to the pins of the block that it calls.
    fn at_call(&self, site: &Site<'a>, bound: &Bound) -> Bound {
        let reader = self.reader(site.item, site.graph, bound);
        let function = site.part.call == "FC";
        let mut pins = BTreeMap::new();
        for (pin, section, _) in &site.part.pins {
            let outside = match section.as_str() {
                "Input" if !function => None,
                "Output" | "Return" => {
                    let all = site.part.writes.iter().find(|(name, _)| same(name, pin));
                    let first = all.and_then(|(_, all)| all.first()).filter(|_| function);
                    first.map(|o| reader.full(o))
                }
                _ => reader.input(site.part, pin).map(|e| e.text),
            };
            if let Some(outside) = outside.filter(|o| o.len() < 2_000) {
                pins.insert(pin.to_lowercase(), outside);
            }
        }
        let instance = match site.part.instance.is_empty() {
            true => String::new(),
            false => reader.full(&site.part.instance),
        };
        Bound { instance, pins }
    }

    /// The bound of a block that is there once: a function with one call, a function block
    /// with one instance. Of any other nobody knows which one is meant.
    fn only(&self, item: &'a Item, depth: usize) -> Bound {
        if depth > MAX_DEPTH {
            return Bound::default();
        }
        if let Some([site]) = self.calls.get(&item.name.to_lowercase()).map(Vec::as_slice) {
            let outer = self.only(site.item, depth + 1);
            let bound = self.at_call(site, &outer);
            // `#name` as an instance is one of several, as long as its owner is not known.
            if !bound.instance.starts_with('#') {
                return bound;
            }
        }
        Bound::default()
    }

    /// The block and the pins of an instance that has a data block of its own.
    fn of_instance(&self, name: &str) -> Bound {
        let sites = self.calls.get(&format!("\"{name}\"").to_lowercase());
        let mut bound = match sites.map(Vec::as_slice) {
            Some([site, ..]) => self.at_call(site, &self.only(site.item, 1)),
            _ => Bound::default(),
        };
        bound.instance = format!("\"{name}\"");
        bound
    }

    fn add(&mut self, mut writer: Writer) {
        if writer.condition.contains('?') || writer.condition.len() > 8_000 {
            writer.condition.clear();
        }
        writer.needs.truncate(MAX_NEEDS);
        if self.out.writers.len() < MAX_WRITERS && !self.out.writers.contains(&writer) {
            self.out.writers.push(writer);
        }
    }

    /// Everything in a block that sets `wanted`, as it is called in this block.
    fn search(&mut self, item: &'a Item, wanted: &str, bound: &Bound, depth: usize) {
        let key = format!("{}|{}|{bound:?}", item.id, wanted.to_lowercase());
        let Some(body) = item.body.as_ref() else {
            return;
        };
        if depth > MAX_DEPTH || !self.seen.insert(key) {
            return;
        }
        for (network, language, graph) in graphs(body) {
            match graph {
                Some(graph) => {
                    for part in &graph.parts {
                        self.part(&Site { item, graph, part }, network, wanted, bound, depth);
                    }
                }
                None => {
                    if let Some(text) = text_of(body, network) {
                        self.text(item, network, language == "STL", text, wanted, bound);
                    }
                }
            }
        }
        for step in body.sequence.iter().flat_map(|q| &q.steps) {
            for (qualifier, text) in &step.actions {
                if !qualifier.is_empty() && !places(text, wanted).is_empty() {
                    self.add(Writer {
                        item: item.id,
                        how: "step",
                        at: format!("S{} {}", step.number, step.name),
                        operand: wanted.into(),
                        text: cut(&format!("{qualifier} {text}")),
                        ..Writer::default()
                    });
                }
            }
        }
        self.inside(item, wanted, bound, depth);
    }

    /// A member that is an instance itself: `#Timer.Out` is `#Out` in the block of it.
    fn inside(&mut self, item: &'a Item, wanted: &str, bound: &Bound, depth: usize) {
        let Some((name, rest)) = first_name(wanted).filter(|_| wanted.starts_with('#')) else {
            return;
        };
        let mut members = item
            .body
            .iter()
            .flat_map(|b| &b.sections)
            .flat_map(|s| &s.members);
        let Some(member) = members.find(|m| same(&m.name, name)) else {
            return;
        };
        let of = member.r#type.trim_matches('"').to_lowercase();
        let block = self.names.get(&of).copied().filter(|b| b.class == "FB");
        let (Some(block), Some((_, _))) = (block, first_name(rest)) else {
            return;
        };
        let whole = wanted.get(..wanted.len() - rest.len()).unwrap_or_default();
        let site = body_sites(item, whole);
        let mut inner = match site {
            Some(site) => self.at_call(&site, bound),
            None => Bound::default(),
        };
        inner.instance = self.full(item, bound, whole);
        self.closed(block);
        self.search(
            block,
            &format!("#{}", rest.trim_start_matches('.')),
            &inner,
            depth + 1,
        );
    }

    fn closed(&mut self, block: &Item) {
        let open = |b: &Body| !b.networks.is_empty() || b.sequence.is_some();
        if block.protected || !block.body.as_ref().is_some_and(open) {
            self.out.closed.clone_from(&block.name);
        }
    }

    fn part(&mut self, site: &Site<'a>, network: usize, wanted: &str, bound: &Bound, depth: usize) {
        let Site { item, graph, part } = *site;
        let kind = part.name.to_lowercase();
        let mut found: Vec<Writer> = Vec::new();
        let mut deeper: Vec<(&'a Item, String, Bound)> = Vec::new();
        {
            let reader = self.reader(item, graph, bound);
            let writer = |how, at: String, operand: &str, condition: Option<Ex>| {
                let condition = condition.map(|e| e.text).unwrap_or_default();
                Writer {
                    item: item.id,
                    network,
                    how,
                    at,
                    operand: operand.into(),
                    needs: match condition.is_empty() {
                        true => reader.inputs(part),
                        false => variables(&condition),
                    },
                    condition,
                    edge: reader.edge.replace(false),
                    ..Writer::default()
                }
            };
            let at = |pin: &str| format!("{}.{pin}", part.name);
            let block = || self.names.get(&part.name.to_lowercase()).copied();
            let meets = |operand: &str| {
                behind(wanted, operand).is_some() || behind(operand, wanted).is_some()
            };

            let operand = part.reads.iter().find(|(name, _)| same(name, "operand"));
            if let Some((_, operand)) = operand.filter(|(_, o)| meets(o)) {
                match kind.as_str() {
                    "sr" | "rs" => {
                        let (s, r) = if kind == "sr" {
                            ("s", "r1")
                        } else {
                            ("s1", "r")
                        };
                        let set = reader.input(part, s).or_else(|| reader.input(part, "in"));
                        for (how, ex) in [("set", set), ("reset", reader.input(part, r))] {
                            if let Some(ex) = ex {
                                found.push(writer(how, part.name.clone(), operand, Some(ex)));
                            }
                        }
                    }
                    "coil" | "negcoil" | "scoil" | "rcoil" | "pcoil" | "ncoil" => {
                        let how = match kind.as_str() {
                            "scoil" => "set",
                            "rcoil" => "reset",
                            _ => "assign",
                        };
                        let ex = Reader::turned(part, "operand", reader.flow(part));
                        reader
                            .edge
                            .set(reader.edge.get() || matches!(kind.as_str(), "pcoil" | "ncoil"));
                        let ex = if matches!(kind.as_str(), "negcoil" | "ncoil") {
                            ex.not()
                        } else {
                            ex
                        };
                        found.push(writer(how, part.name.clone(), operand, Some(ex)));
                    }
                    k if !k.ends_with("contact") => {
                        found.push(writer("value", part.name.clone(), operand, None));
                    }
                    _ => {}
                }
            }
            for (pin, operands) in &part.writes {
                for operand in operands.iter().filter(|o| meets(o)) {
                    let rest = behind(wanted, operand).unwrap_or_default();
                    if part.call == "FC" {
                        if let Some(block) = block() {
                            deeper.push((
                                block,
                                format!("#{pin}{rest}"),
                                self.at_call(site, bound),
                            ));
                            continue;
                        }
                    }
                    if !part.instance.is_empty() {
                        let ex = Ex::one(format!("{}.{pin}{rest}", reader.full(&part.instance)));
                        found.push(writer(
                            "assign",
                            at(pin),
                            operand,
                            Some(Reader::turned(part, pin, ex)),
                        ));
                    } else if logic(&kind) {
                        let ex = reader.output(part, pin);
                        found.push(writer("assign", at(pin), operand, Some(ex)));
                    } else {
                        found.push(writer("value", at(pin), operand, None));
                    }
                }
            }
            for (pin, ..) in part
                .pins
                .iter()
                .filter(|p| p.1 == "InOut" && !part.call.is_empty())
            {
                let operand = part.reads.iter().find(|(name, _)| same(name, pin));
                let rest = operand.and_then(|(_, o)| behind(wanted, o));
                if let (Some(rest), Some(block)) = (rest, block()) {
                    deeper.push((block, format!("#{pin}{rest}"), self.at_call(site, bound)));
                }
            }
            let pin = behind(wanted, &part.instance).and_then(first_name);
            if let Some((pin, rest)) = pin {
                let input = reader.input(part, pin).filter(|_| rest.is_empty());
                if let Some(ex) = input {
                    found.push(writer("assign", at(pin), wanted, Some(ex)));
                } else if part.call.is_empty() {
                    // A timer or a counter: what starts it.
                    let ex = ["in", "cu", "clk"]
                        .iter()
                        .find_map(|p| reader.input(part, p));
                    found.push(Writer {
                        how: "value",
                        ..writer("value", at(pin), wanted, ex)
                    });
                }
            }
        }
        for one in found {
            self.add(one);
        }
        for (block, wanted, bound) in deeper {
            self.closed_if_called(block, &wanted);
            self.search(block, &wanted, &bound, depth + 1);
        }
    }

    /// An output of a block without code comes from nowhere that one can see.
    fn closed_if_called(&mut self, block: &Item, wanted: &str) {
        let name = first_name(wanted).map(|(name, _)| name).unwrap_or_default();
        let output = block
            .body
            .iter()
            .flat_map(|b| &b.sections)
            .any(|s| s.name != "Input" && s.members.iter().any(|m| same(&m.name, name)));
        if output {
            self.closed(block);
        }
    }

    fn text(
        &mut self,
        item: &Item,
        network: usize,
        stl: bool,
        text: &str,
        wanted: &str,
        bound: &Bound,
    ) {
        let text = without_comments(text);
        let writer = |at: usize, shown: &str, needs: &str| Writer {
            item: item.id,
            network,
            how: "text",
            operand: wanted.into(),
            line: text.get(..at).unwrap_or_default().matches('\n').count() + 1,
            text: cut(shown),
            needs: variables(needs)
                .iter()
                .map(|n| self.full(item, bound, n))
                .collect(),
            ..Writer::default()
        };
        let mut found = Vec::new();
        // The variable itself, or a whole that it is a part of.
        let mut whole = wanted;
        loop {
            for at in places(&text, whole) {
                let after = text.get(at + whole.len()..).unwrap_or_default();
                let before = text.get(..at).unwrap_or_default().trim_end();
                let line = text
                    .get(..at)
                    .unwrap_or_default()
                    .rsplit('\n')
                    .next()
                    .unwrap_or_default();
                if stl {
                    let word = line.trim().rsplit([':', ' ']).next().unwrap_or_default();
                    if matches!(word, "=" | "S" | "R" | "T") {
                        found.push(writer(at, &format!("{word} {whole}"), ""));
                    }
                } else if before.ends_with("=>") {
                    found.push(writer(at, &format!("{} {whole}", line.trim()), ""));
                } else if let Some(value) = after.trim_start().strip_prefix(":=") {
                    // Not the pin of a call that has the same name.
                    let value = until(value, &[';']);
                    found.push(writer(at, &format!("{whole} := {value}"), value));
                }
            }
            let Some(at) = whole.rfind('.').filter(|at| *at > 1) else {
                break;
            };
            let member = wanted.get(at..).unwrap_or_default();
            whole = whole.get(..at).unwrap_or_default();
            // An input that a call of the instance gives: `"Inst"(In := x)`.
            for at in item_calls(&text, whole) {
                let inside = until(text.get(at..).unwrap_or_default(), &[')']);
                let Some((pin, "")) = first_name(member) else {
                    continue;
                };
                for p in places(inside, pin) {
                    let after = inside.get(p + pin.len()..).unwrap_or_default().trim_start();
                    if let Some(value) = after.strip_prefix(":=") {
                        let value = until(value, &[',']);
                        found.push(writer(at + p, &format!("{whole}({pin} := {value})"), value));
                    }
                }
            }
        }
        for one in found {
            self.add(one);
        }
    }
}

#[cfg(test)]
#[allow(clippy::unwrap_used, clippy::indexing_slicing)]
mod tests;
