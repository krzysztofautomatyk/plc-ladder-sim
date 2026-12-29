//! Where the program sets a variable, and under which condition.
//!
//! A signal is often set far away from its name: inside a function block it is `#out`, and in
//! a function it is a pin that a call has connected. This goes through the pins, and gives
//! the condition back with names that the whole program knows, so that the simulated CPU can
//! say what it is now.
//!
//! It is a help to find the place and no proof: pointers, absolute addresses and the branches
//! of a text around an assignment are not followed.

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

/// What of `path` is behind `whole`: `Some("")` if they are the same.
fn behind<'p>(path: &'p str, whole: &str) -> Option<&'p str> {
    let head = path.get(..whole.len())?;
    let rest = path.get(whole.len()..)?;
    (!whole.is_empty()
        && head.to_lowercase() == whole.to_lowercase()
        && (rest.is_empty() || rest.starts_with(['.', '['])))
    .then_some(rest)
}

/// The first name of a path behind its `#`, without quotes, and what follows it.
fn first_name(path: &str) -> Option<(&str, &str)> {
    let path = path.strip_prefix(['#', '.']).unwrap_or(path);
    if let Some(quoted) = path.strip_prefix('"') {
        let end = quoted.find('"')?;
        return Some((quoted.get(..end)?, quoted.get(end + 1..)?));
    }
    let end = path.find(['.', '[']).unwrap_or(path.len());
    Some((path.get(..end)?, path.get(end..)?)).filter(|(name, _)| !name.is_empty())
}

/// All variables in an expression, without the blocks that it calls.
fn variables(text: &str) -> Vec<String> {
    let mut out: Vec<String> = Vec::new();
    let mut rest = text;
    while let Some(at) = rest.find(['"', '#', '\'']) {
        let from = rest.get(at..).unwrap_or_default();
        let before = rest.get(..at).unwrap_or_default();
        // `T#5s` and `16#FF` are values.
        let literal = from.starts_with('#') && before.ends_with(|c: char| c.is_alphanumeric());
        if from.starts_with('\'') || literal {
            let skip = from.get(1..).unwrap_or_default();
            let end = match literal {
                true => skip
                    .find(|c: char| !c.is_alphanumeric() && c != '_')
                    .unwrap_or(skip.len()),
                false => skip.find('\'').map_or(skip.len(), |e| e + 1),
            };
            rest = skip.get(end..).unwrap_or_default();
            continue;
        }
        let end = end_of(from);
        let name = from.get(..end).unwrap_or_default();
        rest = from.get(end.max(1)..).unwrap_or_default();
        let known = out.iter().any(|o| o == name);
        if name.len() > 1 && !known && !rest.trim_start().starts_with('(') {
            out.push(name.to_string());
        }
    }
    out
}

/// Where a variable ends that a text begins with.
fn end_of(text: &str) -> usize {
    let (mut quoted, mut depth) = (false, 0usize);
    for (at, c) in text.char_indices() {
        match c {
            '"' => quoted = !quoted,
            _ if quoted => {}
            '#' if at == 0 || depth > 0 => {}
            '[' => depth += 1,
            ']' if depth > 0 => depth -= 1,
            _ if depth > 0 => {}
            '.' => {
                // A range or the end of a sentence is no member.
                let next = text.get(at + 1..).and_then(|r| r.chars().next());
                if !next.is_some_and(|n| n.is_alphanumeric() || n == '_' || n == '"' || n == '%') {
                    return at;
                }
            }
            c if c.is_alphanumeric() || c == '_' || c == '%' => {}
            _ => return at,
        }
    }
    text.len()
}

fn cut(text: &str) -> String {
    let words: Vec<&str> = text.split_whitespace().collect();
    words.join(" ").chars().take(MAX_TEXT).collect()
}

/// Blanks where a text has comments, so that every place stays where it is.
fn without_comments(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    let (mut block, mut line) = (false, false);
    let mut quote = None;
    let mut all = text.chars().peekable();
    while let Some(c) = all.next() {
        let next = all.peek().copied();
        if c == '\n' {
            line = false;
            quote = None;
            out.push(c);
            continue;
        }
        if block || line {
            if block && c == '*' && next == Some(')') {
                all.next();
                block = false;
                out.push_str("  ");
            } else {
                out.extend(std::iter::repeat_n(' ', c.len_utf8()));
            }
            continue;
        }
        match (quote, c, next) {
            (Some(q), ..) => {
                if c == q {
                    quote = None;
                }
                out.push(c);
            }
            (None, '"' | '\'', _) => {
                quote = Some(c);
                out.push(c);
            }
            (None, '/', Some('/')) => {
                line = true;
                out.push(' ');
            }
            (None, '(', Some('*')) => {
                all.next();
                block = true;
                out.push_str("  ");
            }
            _ => out.push(c),
        }
    }
    out
}

/// Every place where a text names exactly this variable.
fn places(text: &str, name: &str) -> Vec<usize> {
    let (low, wanted) = (text.to_ascii_lowercase(), name.to_ascii_lowercase());
    let found = low.match_indices(&wanted).map(|(at, _)| at);
    found
        .filter(|at| {
            let before = low.get(..*at).unwrap_or_default();
            let after = low.get(at + wanted.len()..).unwrap_or_default();
            !before.ends_with(|c: char| c.is_alphanumeric() || matches!(c, '_' | '.' | '#'))
                && !after.starts_with(|c: char| c.is_alphanumeric() || matches!(c, '_' | '.' | '['))
        })
        .collect()
}

/// An expression up to where it ends: at one of these outside of all brackets.
fn until<'t>(text: &'t str, ends: &[char]) -> &'t str {
    let (mut depth, mut quoted) = (0usize, false);
    for (at, c) in text.char_indices() {
        match c {
            '"' => quoted = !quoted,
            _ if quoted => {}
            c if depth == 0 && ends.contains(&c) => return text.get(..at).unwrap_or_default(),
            '(' | '[' => depth += 1,
            ')' | ']' => depth = depth.saturating_sub(1),
            _ => {}
        }
    }
    text
}

fn logic(kind: &str) -> bool {
    matches!(
        kind,
        "a" | "o"
            | "x"
            | "not"
            | "contact"
            | "pbox"
            | "nbox"
            | "pcontact"
            | "ncontact"
            | "eq"
            | "ne"
            | "gt"
            | "ge"
            | "lt"
            | "le"
            | "sr"
            | "rs"
    )
}

impl Reader<'_, '_> {
    fn full(&self, operand: &str) -> String {
        self.tracer.full(self.item, self.bound, operand)
    }

    fn part(&self, id: u32) -> Option<&Part> {
        self.graph.parts.iter().find(|p| p.id == id)
    }

    fn turned(part: &Part, pin: &str, ex: Ex) -> Ex {
        match part.negated.iter().any(|n| same(n, pin)) {
            true => ex.not(),
            false => ex,
        }
    }

    fn read(&self, part: &Part, pin: &str) -> Option<String> {
        let found = part.reads.iter().find(|(name, _)| same(name, pin));
        found.map(|(_, text)| self.full(text))
    }

    fn input(&self, part: &Part, pin: &str) -> Option<Ex> {
        let wires = self.graph.wires.iter();
        let feeds: Vec<Ex> = wires
            .filter(|w| w.2 == part.id && same(&w.3, pin))
            .map(|(from, out, ..)| match (from, self.part(*from)) {
                (0, _) => Ex::one("TRUE"),
                (_, Some(from)) => self.output(from, out),
                _ => Ex::one("?"),
            })
            .collect();
        let ex = match feeds.is_empty() {
            true => Ex::one(self.read(part, pin)?),
            false => Ex::join(feeds, Bond::Or),
        };
        Some(Self::turned(part, pin, ex))
    }

    fn flow(&self, part: &Part) -> Ex {
        let pre = self.input(part, "pre").or_else(|| self.input(part, "in"));
        pre.unwrap_or_else(|| Ex::one("TRUE"))
    }

    fn output(&self, part: &Part, pin: &str) -> Ex {
        self.boxes.set(self.boxes.get() + 1);
        if self.boxes.get() > MAX_BOXES {
            return Ex::one("?");
        }
        let kind = part.name.to_lowercase();
        let relation = match kind.as_str() {
            "eq" => "=",
            "ne" => "<>",
            "gt" => ">",
            "ge" => ">=",
            "lt" => "<",
            "le" => "<=",
            _ => "",
        };
        let operand = || self.input(part, "operand").unwrap_or_else(|| Ex::one("?"));
        let ex = match kind.as_str() {
            _ if !part.call.is_empty() => self.of_box(part, pin),
            "contact" => Ex::join(vec![self.flow(part), operand()], Bond::And),
            "not" => self.flow(part).not(),
            "a" | "o" | "x" => {
                let count = part.card.unwrap_or(2).clamp(1, 1000);
                let all = (1..=count).filter_map(|i| self.input(part, &format!("in{i}")));
                let bond = match kind.as_str() {
                    "a" => Bond::And,
                    "o" => Bond::Or,
                    _ => Bond::Xor,
                };
                Ex::join(all.collect(), bond)
            }
            "pbox" | "nbox" => {
                self.edge.set(true);
                let ex = self.flow(part);
                if kind == "nbox" {
                    ex.not()
                } else {
                    ex
                }
            }
            "pcontact" | "ncontact" => {
                self.edge.set(true);
                let of = operand();
                let of = if kind == "ncontact" { of.not() } else { of };
                Ex::join(vec![self.flow(part), of], Bond::And)
            }
            "sr" | "rs" => operand(),
            k if k.ends_with("coil") => self.flow(part),
            _ if !relation.is_empty() => {
                let side = |pin| self.input(part, pin).unwrap_or_else(|| Ex::one("?")).text;
                let text = format!("({} {relation} {})", side("in1"), side("in2"));
                Ex::join(vec![self.flow(part), Ex::one(text)], Bond::And)
            }
            _ => self.of_box(part, pin),
        };
        Self::turned(part, pin, ex)
    }

    /// What a box gives has a name when the box has an instance.
    fn of_box(&self, part: &Part, pin: &str) -> Ex {
        match part.instance.is_empty() {
            true => Ex::one("?"),
            false => Ex::one(format!("{}.{pin}", self.full(&part.instance))),
        }
    }

    fn inputs(&self, part: &Part) -> Vec<String> {
        let wired = self.graph.wires.iter().filter(|w| w.2 == part.id);
        let pins: Vec<&String> = wired.map(|w| &w.3).chain(part.reads.keys()).collect();
        let mut out = Vec::new();
        for pin in pins {
            for name in self
                .input(part, pin)
                .iter()
                .flat_map(|e| variables(&e.text))
            {
                if !out.contains(&name) {
                    out.push(name);
                }
            }
        }
        out.truncate(MAX_NEEDS);
        out
    }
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

/// Behind the bracket of every call of this instance in a text.
fn item_calls(text: &str, instance: &str) -> Vec<usize> {
    let found = places(text, instance).into_iter();
    found
        .filter_map(|at| {
            let end = at + instance.len();
            let after = text.get(end..)?;
            let gap = after.len() - after.trim_start().len();
            after.trim_start().starts_with('(').then_some(end + gap + 1)
        })
        .collect()
}

/// The networks of a block with their number and language.
fn graphs(body: &Body) -> impl Iterator<Item = (usize, &str, Option<&Graph>)> {
    let nets = body.networks.iter().enumerate();
    let own = nets.map(|(n, net)| (n + 1, net.language.as_str(), net.graph.as_ref()));
    let around = body
        .sequence
        .iter()
        .flat_map(|q| q.before.iter().chain(&q.after));
    own.chain(around.map(|net| (0, net.language.as_str(), net.graph.as_ref())))
}

fn text_of(body: &Body, network: usize) -> Option<&str> {
    body.networks.get(network.checked_sub(1)?)?.text.as_deref()
}

fn body_sites<'a>(item: &'a Item, instance: &str) -> Option<Site<'a>> {
    let all = item.body.iter().flat_map(graphs).filter_map(|(_, _, g)| g);
    all.flat_map(|graph| {
        graph
            .parts
            .iter()
            .map(move |part| Site { item, graph, part })
    })
    .find(|s| !s.part.call.is_empty() && same(&s.part.instance, instance))
}

/// Everything that sets a variable with a name that the whole program knows.
pub fn origins(cpu: &MirrorCpu, name: &str) -> Origin {
    let name = name.trim();
    if !name.starts_with('"') || name.len() > 1_000 {
        return Origin::default();
    }
    let mut tracer = Tracer::new(cpu);
    let blocks = tracer.cpu.items.iter();
    for item in blocks.filter(|i| ["OB", "FB", "FC"].contains(&i.class.as_str())) {
        let bound = tracer.only(item, 0);
        tracer.search(item, name, &bound, 0);
    }
    // A member of an instance is a local variable of its block.
    if let Some((head, rest)) = first_name(name).filter(|(_, rest)| rest.len() > 1) {
        let instance = tracer.names.get(&head.to_lowercase()).copied();
        let of = instance.and_then(|i| i.body.as_ref()?.facts.get("InstanceOfName"));
        let block = of.and_then(|of| tracer.names.get(&of.to_lowercase()).copied());
        if let Some(block) = block {
            let bound = tracer.of_instance(head);
            let inner = format!("#{}", rest.trim_start_matches('.'));
            tracer.closed_if_called(block, &inner);
            tracer.search(block, &inner, &bound, 1);
        }
    }
    if !tracer.out.writers.is_empty() {
        tracer.out.closed.clear();
    }
    tracer.out
}

#[cfg(test)]
#[allow(clippy::unwrap_used, clippy::indexing_slicing)]
mod tests {
    use super::*;
    use serde_json::{json, Value};

    fn block(id: usize, name: &str, class: &str, sections: Value, networks: Value) -> Value {
        json!({"id": id, "kind": "block", "name": name, "class": class,
            "body": {"sections": sections, "networks": networks}})
    }

    fn cpu(items: Value) -> MirrorCpu {
        serde_json::from_value(json!({"name": "PLC", "items": items})).unwrap()
    }

    fn fbd(parts: Value, wires: Value) -> Value {
        json!({"language": "FBD", "graph": {"parts": parts, "wires": wires}})
    }

    fn short(o: &Origin) -> Vec<(usize, usize, &str, &str)> {
        let all = o.writers.iter();
        all.map(|w| (w.item, w.network, w.how, w.condition.as_str()))
            .collect()
    }

    /// Main calls the function and the block; both hand a condition on through their pins.
    fn line() -> MirrorCpu {
        let gate = fbd(
            json!([{"id": 1, "name": "A", "card": 2, "negated": ["in2"],
                    "reads": {"in1": "#Run", "in2": "#Stop"}},
                {"id": 2, "name": "Coil", "reads": {"operand": "#Out"}}]),
            json!([[1, "out", 2, "in"]]),
        );
        let call = fbd(
            json!([{"id": 5, "name": "Gate", "call": "FC",
                "pins": [["Run", "Input", "Bool"], ["Stop", "Input", "Bool"], ["Out", "Output", "Bool"]],
                "reads": {"Run": "\"DB\".Wanted", "Stop": "\"Estop\""},
                "writes": {"Out": ["\"DB\".Go"]}}]),
            json!([]),
        );
        let motor = fbd(
            json!([{"id": 3, "name": "Motor", "call": "FB", "instance": "\"M1\"",
                "pins": [["On", "Input", "Bool"], ["Data", "InOut", "\"T\""], ["Runs", "Output", "Bool"]],
                "reads": {"On": "\"DB\".Go", "Data": "\"DB\".Motor"},
                "writes": {"Runs": ["\"Lamp\""]}}]),
            json!([]),
        );
        let latch = fbd(
            json!([{"id": 1, "name": "Sr", "reads":
                {"s": "#On", "r1": "#Data.Reset", "operand": "#Runs"}},
                {"id": 2, "name": "Contact", "reads": {"operand": "#Runs"}},
                {"id": 3, "name": "Coil", "reads": {"operand": "#Data.Busy"}}]),
            json!([[0, "", 2, "in"], [2, "out", 3, "in"]]),
        );
        cpu(json!([
            block(1, "Main", "OB", json!([]), json!([call, motor])),
            block(2, "Gate", "FC", json!([
                {"name": "Input", "members": [{"name": "Run"}, {"name": "Stop"}]},
                {"name": "Output", "members": [{"name": "Out"}]}]), json!([gate])),
            block(3, "Motor", "FB", json!([
                {"name": "Input", "members": [{"name": "On"}]},
                {"name": "Output", "members": [{"name": "Runs"}]},
                {"name": "InOut", "members": [{"name": "Data"}]}]), json!([latch])),
            {"id": 4, "kind": "block", "name": "M1", "class": "InstanceDB",
                "body": {"facts": {"InstanceOfName": "Motor"}}},
        ]))
    }

    #[test]
    fn a_signal_is_followed_through_the_pins_to_its_root() {
        let cpu = line();
        let of = |name: &str| origins(&cpu, name);
        assert_eq!(short(&of("\"Lamp\"")), [(1, 2, "assign", "\"M1\".Runs")]);
        assert_eq!(
            short(&of("\"M1\".Runs")),
            [
                (3, 1, "set", "\"M1\".On"),
                (3, 1, "reset", "\"DB\".Motor.Reset")
            ]
        );
        assert_eq!(short(&of("\"M1\".On")), [(1, 2, "assign", "\"DB\".Go")]);
        // Inside the function, with the names of the one that calls it.
        let go = of("\"DB\".Go");
        assert_eq!(
            short(&go),
            [(2, 1, "assign", "\"DB\".Wanted AND NOT \"Estop\"")]
        );
        assert_eq!(go.writers[0].operand, "#Out");
        assert_eq!(go.writers[0].needs, ["\"DB\".Wanted", "\"Estop\""]);
        // A member of a structure that goes through an InOut pin.
        assert_eq!(
            short(&of("\"DB\".Motor.Busy")),
            [(3, 1, "assign", "\"M1\".Runs")]
        );
        // Nobody sets the root, and no name is not everything.
        assert_eq!(of("\"Estop\""), Origin::default());
        assert_eq!(of(""), Origin::default());
        assert_eq!(of("#Run"), Origin::default());
    }

    #[test]
    fn a_function_that_is_called_twice_keeps_its_local_names_apart() {
        let call = |run: &str, out: &str| {
            fbd(
                json!([{"id": 1, "name": "Copy", "call": "FC",
                    "pins": [["In", "Input", "Bool"], ["Out", "Output", "Bool"]],
                    "reads": {"In": run}, "writes": {"Out": [out]}}]),
                json!([]),
            )
        };
        let own = fbd(
            json!([{"id": 1, "name": "Coil", "reads": {"in": "#In", "operand": "#Out"}},
                {"id": 2, "name": "Coil", "reads": {"in": "#In", "operand": "\"Any\""}}]),
            json!([]),
        );
        let cpu = cpu(json!([
            block(
                1,
                "Main",
                "OB",
                json!([]),
                json!([call("\"a\"", "\"x\""), call("\"b\"", "\"y\"")])
            ),
            block(
                2,
                "Copy",
                "FC",
                json!([{"name": "Input", "members": [{"name": "In"}]}]),
                json!([own])
            ),
        ]));
        assert_eq!(short(&origins(&cpu, "\"x\"")), [(2, 1, "assign", "\"a\"")]);
        assert_eq!(short(&origins(&cpu, "\"y\"")), [(2, 1, "assign", "\"b\"")]);
        // Which of the two calls is meant is not known, so nothing is claimed.
        assert_eq!(short(&origins(&cpu, "\"Any\"")), [(2, 1, "assign", "#In")]);
    }

    #[test]
    fn texts_steps_and_blocks_without_code() {
        let scl =
            "// \"DB\".x := TRUE;\nIF #go THEN\n  \"DB\".x := \"a\" AND T#5s > #t;\nEND_IF;\n\
                   \"I1\"(In := \"b\", Out => \"c\");\nIF \"DB\".x = TRUE THEN ; END_IF;";
        let stl = "      A     \"a\"\n      =     \"DB\".y\n      A     \"DB\".y";
        let text = |language: &str, text: &str| json!([{"language": language, "text": text}]);
        let mut graph = block(3, "Seq", "FB", json!([]), json!([]));
        graph["body"]["sequence"] = json!({"steps":
            [{"number": 2, "name": "Move", "actions": [["N", "\"DB\".z"], ["", ""]]}]});
        let cpu = cpu(json!([
            block(1, "Main", "OB", json!([]), text("SCL", scl)),
            block(2, "Old", "FC", json!([]), text("STL", stl)),
            graph,
            {"id": 4, "kind": "block", "name": "F_Stop", "class": "FB", "protected": true, "body":
                {"sections": [{"name": "Output", "members": [{"name": "Ok"}]}]}},
            {"id": 5, "kind": "block", "name": "F1", "class": "InstanceDB",
                "body": {"facts": {"InstanceOfName": "F_Stop"}}},
        ]));
        let x = origins(&cpu, "\"DB\".x");
        assert_eq!(x.writers.len(), 1);
        assert_eq!((x.writers[0].line, x.writers[0].how), (3, "text"));
        assert_eq!(x.writers[0].needs, ["\"a\"", "#t"]);
        assert_eq!(origins(&cpu, "\"c\"").writers.len(), 1);
        assert_eq!(origins(&cpu, "\"I1\".In").writers[0].needs, ["\"b\""]);
        assert_eq!(origins(&cpu, "\"DB\".y").writers[0].line, 2);
        assert_eq!(origins(&cpu, "\"DB\".z").writers[0].at, "S2 Move");
        assert_eq!(origins(&cpu, "\"F1\".Ok").closed, "F_Stop");
    }
}
