//! Blocks of an imported project as text that a person or an AI can read: SCL and STL as
//! they are, LAD and FBD as expressions, data blocks and tags as declarations.

use super::mirror::{in_language, Body, Graph, Item, Member, Net, Part, Sequence};
use std::collections::{HashMap, HashSet};
use std::fmt::Write;

/// How the text of LAD and FBD is meant; it goes in front of a document.
pub const NOTATION: &str = "\
- `#nazwa` to zmienna lokalna bloku, `\"nazwa\"` to zmienna globalna: tag, DB albo blok.
- SCL i STL są zapisane tak jak w TIA Portal.
- LAD i FBD są przepisane na wyrażenia. Kolejność linii to kolejność wykonania.
  - `X := warunek` to cewka albo przypisanie, `X := NOT (warunek)` to cewka zanegowana.
  - `SET X WHEN warunek` i `RESET X WHEN warunek` to cewki S i R. Bez warunku X zostaje bez zmian.
  - `P_TRIG(x, mem := m)` i `N_TRIG(x, mem := m)` to zbocze narastające i opadające, m pamięta poprzedni stan.
  - `n5: TON \"T1\"(IN := a, PT := T#5s, ET => b)` to skrzynka lub wywołanie bloku: `:=` wejście, `=>` wyjście. \
`n5.Q` w dalszych liniach to jej wyjście Q.
  - `n5 := wyrażenie` to wynik pośredni użyty w kilku miejscach.
- GRAPH: kroki z akcjami (kwalifikator i treść) oraz przejścia z warunkami.
";

/// A comment in one line.
fn line(text: &str, language: &str) -> String {
    let words: Vec<&str> = in_language(text, language).split_whitespace().collect();
    words.join(" ")
}

// ---------------------------------------------------------------------------
// LAD and FBD
// ---------------------------------------------------------------------------

/// How tightly an expression holds together.
#[derive(Clone, Copy, PartialEq, Eq)]
pub(super) enum Bond {
    One,
    And,
    Or,
    Xor,
}

#[derive(Clone)]
pub(super) struct Ex {
    pub(super) text: String,
    pub(super) bond: Bond,
}

impl Ex {
    pub(super) fn one(text: impl Into<String>) -> Self {
        Self {
            text: text.into(),
            bond: Bond::One,
        }
    }

    fn is_true(&self) -> bool {
        self.text == "TRUE"
    }

    pub(super) fn not(self) -> Self {
        Self::one(match self.bond {
            Bond::One => format!("NOT {}", self.text),
            _ => format!("NOT ({})", self.text),
        })
    }

    pub(super) fn join(all: Vec<Ex>, bond: Bond) -> Self {
        let word = match bond {
            Bond::Or => " OR ",
            Bond::Xor => " XOR ",
            _ => " AND ",
        };
        let mut all: Vec<Ex> = match bond {
            // A contact at the rail has no condition in front.
            Bond::And => all.into_iter().filter(|e| !e.is_true()).collect(),
            _ => all,
        };
        match all.len() {
            0 => Self::one("TRUE"),
            1 => all.remove(0),
            _ => {
                let texts = all.into_iter().map(|e| {
                    if e.bond == Bond::One || e.bond == bond {
                        e.text
                    } else {
                        format!("({})", e.text)
                    }
                });
                Self {
                    text: texts.collect::<Vec<_>>().join(word),
                    bond,
                }
            }
        }
    }
}

struct Drawing<'g> {
    graph: &'g Graph,
    /// What the outputs that have been worked out give, by box and pin.
    known: HashMap<(u32, String), Ex>,
    lines: Vec<String>,
}

pub(super) fn same(a: &str, b: &str) -> bool {
    a.eq_ignore_ascii_case(b)
}

impl Drawing<'_> {
    fn negated(part: &Part, pin: &str) -> bool {
        part.negated.iter().any(|n| same(n, pin))
    }

    /// What is at an input; nothing if nothing is connected.
    fn input(&self, part: &Part, pin: &str) -> Option<Ex> {
        let wires = self.graph.wires.iter();
        let feeds: Vec<Ex> = wires
            .filter(|w| w.2 == part.id && same(&w.3, pin))
            .map(|(from, out, ..)| match from {
                0 => Ex::one("TRUE"),
                _ => {
                    let known = self.known.get(&(*from, out.to_lowercase())).cloned();
                    known.unwrap_or_else(|| Ex::one(format!("n{from}.{out}")))
                }
            })
            .collect();
        let ex = if feeds.is_empty() {
            let (_, text) = part.reads.iter().find(|(name, _)| same(name, pin))?;
            Ex::one(text.as_str())
        } else {
            Ex::join(feeds, Bond::Or)
        };
        Some(if Self::negated(part, pin) {
            ex.not()
        } else {
            ex
        })
    }

    fn flow(&self, part: &Part) -> Ex {
        let pre = self.input(part, "pre").or_else(|| self.input(part, "in"));
        pre.unwrap_or_else(|| Ex::one("TRUE"))
    }

    /// Hands on what a logic box gives: into the next box, or by a name if several want it.
    fn give(&mut self, part: &Part, pin: &str, ex: Ex) {
        let ex = if Self::negated(part, pin) {
            ex.not()
        } else {
            ex
        };
        let targets = part.writes.iter().filter(|(name, _)| same(name, pin));
        for target in targets.flat_map(|(_, all)| all) {
            self.lines.push(format!("{target} := {}", ex.text));
        }
        let wires = self.graph.wires.iter();
        let users = wires.filter(|w| w.0 == part.id && same(&w.1, pin)).count();
        let ex = if users > 1 && ex.text.chars().count() > 24 {
            self.lines.push(format!("n{} := {}", part.id, ex.text));
            Ex::one(format!("n{}", part.id))
        } else {
            if users == 0 && part.writes.is_empty() {
                self.lines.push(format!("n{} := {}", part.id, ex.text));
            }
            ex
        };
        self.known.insert((part.id, pin.to_lowercase()), ex);
    }

    fn coil(&mut self, part: &Part, kind: &str) {
        let flow = self.flow(part);
        let found = part.reads.iter().find(|(name, _)| same(name, "operand"));
        let text = match (found, kind) {
            // The end of a condition of GRAPH has no operand.
            (None, _) => format!("WYNIK := {}", flow.text),
            (Some((_, target)), "scoil") => format!("SET {target} WHEN {}", flow.text),
            (Some((_, target)), "rcoil") => format!("RESET {target} WHEN {}", flow.text),
            (Some((_, target)), _) if Self::negated(part, "operand") => {
                format!("{target} := {}", flow.clone().not().text)
            }
            (Some((_, target)), _) => format!("{target} := {}", flow.text),
        };
        self.lines.push(text);
        self.known.insert((part.id, "out".into()), flow);
    }

    fn part(&mut self, part: &Part) {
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
        if !part.call.is_empty() {
            return self.boxed(part);
        }
        let operand = |own: &Self| {
            let held = own.input(part, "operand");
            held.unwrap_or_else(|| Ex::one("???"))
        };
        let memory = part.reads.iter().find(|(name, _)| same(name, "bit"));
        let memory = memory.map_or("???", |(_, text)| text.as_str());
        match kind.as_str() {
            "contact" => {
                let ex = Ex::join(vec![self.flow(part), operand(self)], Bond::And);
                self.give(part, "out", ex);
            }
            "not" => {
                let ex = self.flow(part).not();
                self.give(part, "out", ex);
            }
            "a" | "o" | "x" => {
                let count = part.card.unwrap_or(2).clamp(1, 1000);
                let all = (1..=count).filter_map(|i| self.input(part, &format!("in{i}")));
                let bond = match kind.as_str() {
                    "a" => Bond::And,
                    "o" => Bond::Or,
                    _ => Bond::Xor,
                };
                let ex = Ex::join(all.collect(), bond);
                self.give(part, "out", ex);
            }
            "pcontact" | "ncontact" | "pbox" | "nbox" => {
                let word = if kind.starts_with('p') {
                    "P_TRIG"
                } else {
                    "N_TRIG"
                };
                let contact = kind.ends_with("contact");
                let of = if contact {
                    operand(self)
                } else {
                    self.flow(part)
                };
                let edge = Ex::one(format!("{word}({}, mem := {memory})", of.text));
                let ex = if contact {
                    Ex::join(vec![self.flow(part), edge], Bond::And)
                } else {
                    edge
                };
                self.give(part, "out", ex);
            }
            "coil" | "scoil" | "rcoil" | "trcoil" | "ilcoil" | "svcoil" => self.coil(part, &kind),
            _ if !relation.is_empty() => {
                let side = |pin| self.input(part, pin).map_or("???".into(), |e| e.text);
                let compared = Ex::one(format!("({} {relation} {})", side("in1"), side("in2")));
                let ex = Ex::join(vec![self.flow(part), compared], Bond::And);
                self.give(part, "out", ex);
            }
            _ => self.boxed(part),
        }
    }

    /// A box with its pins by name.
    fn boxed(&mut self, part: &Part) {
        let mut pins: Vec<String> = Vec::new();
        let declared = part.pins.iter().map(|(name, ..)| name.clone());
        let wired = self.graph.wires.iter().filter(|w| w.2 == part.id);
        let mut seen = HashSet::new();
        let names = wired
            .map(|w| w.3.clone())
            .chain(declared)
            .chain(part.reads.keys().cloned())
            .filter(|name| seen.insert(name.to_lowercase()));
        for name in names {
            let Some(ex) = self.input(part, &name) else {
                continue;
            };
            if !(same(&name, "en") && ex.is_true()) {
                pins.push(format!("{name} := {}", ex.text));
            }
        }
        for (name, targets) in &part.writes {
            for target in targets {
                let not = if Self::negated(part, name) {
                    "NOT "
                } else {
                    ""
                };
                pins.push(format!("{name} => {not}{target}"));
            }
        }
        let choices: Vec<&str> = part.choices.iter().map(|(_, v)| v.as_str()).collect();
        let choices = match choices.is_empty() {
            true => String::new(),
            false => format!("<{}>", choices.join(", ")),
        };
        let name = match part.call.is_empty() {
            true => part.name.clone(),
            false => format!("{} \"{}\"", part.call, part.name),
        };
        let instance = match part.instance.is_empty() {
            true => String::new(),
            false => format!(" {}", part.instance),
        };
        self.lines.push(format!(
            "n{}: {name}{choices}{instance}({})",
            part.id,
            pins.join(", ")
        ));
        let outs: Vec<String> = self
            .graph
            .wires
            .iter()
            .filter(|w| w.0 == part.id)
            .map(|w| w.1.clone())
            .collect();
        for out in outs {
            let ex = Ex::one(format!("n{}.{out}", part.id));
            let ex = if Self::negated(part, &out) {
                ex.not()
            } else {
                ex
            };
            self.known.insert((part.id, out.to_lowercase()), ex);
        }
    }
}

/// The boxes in the order in which they run: what feeds a box comes before it.
fn order(graph: &Graph) -> Vec<&Part> {
    let at: HashMap<u32, &Part> = graph.parts.iter().map(|p| (p.id, p)).collect();
    let mut feeds: HashMap<u32, Vec<u32>> = HashMap::new();
    for (from, _, to, _) in graph.wires.iter().filter(|w| w.0 != 0) {
        feeds.entry(*to).or_default().push(*from);
    }
    let (mut met, mut done, mut out) = (HashSet::new(), HashSet::new(), Vec::new());
    for part in &graph.parts {
        let mut stack = vec![(part.id, false)];
        while let Some((id, fed)) = stack.pop() {
            if fed {
                if done.insert(id) {
                    out.extend(at.get(&id));
                }
            } else if met.insert(id) {
                stack.push((id, true));
                let before = feeds.get(&id).into_iter().flatten().rev();
                stack.extend(before.map(|id| (*id, false)));
            }
        }
    }
    out
}

pub fn graph(graph: &Graph) -> String {
    let mut drawing = Drawing {
        graph,
        known: HashMap::new(),
        lines: graph.labels.iter().map(|l| format!("{l}:")).collect(),
    };
    for part in order(graph) {
        drawing.part(part);
    }
    drawing.lines.join("\n")
}

// ---------------------------------------------------------------------------
// Declarations
// ---------------------------------------------------------------------------

/// `Speed : Int := 5; // comment`, with what is inside below it.
fn members(out: &mut String, all: &[Member], depth: usize, language: &str) {
    let pad = "  ".repeat(depth);
    for m in all {
        let start = match m.start.is_empty() {
            true => String::new(),
            false => format!(" := {}", m.start),
        };
        let mut notes = Vec::new();
        if m.retain {
            notes.push("RETAIN".to_string());
        }
        let comment = line(&m.comment, language);
        if !comment.is_empty() {
            notes.push(comment);
        }
        let note = match notes.is_empty() {
            true => String::new(),
            false => format!(" // {}", notes.join("; ")),
        };
        let _ = writeln!(out, "{pad}{} : {}{start};{note}", m.name, m.r#type);
        for (path, value) in &m.elements {
            let _ = writeln!(out, "{pad}  [{path}] := {value};");
        }
        members(out, &m.members, depth + 1, language);
    }
}

fn networks(out: &mut String, nets: &[Net], language: &str) {
    for (i, net) in nets.iter().enumerate() {
        let title = line(&net.title, language);
        // One piece of SCL without a title is the whole block.
        if nets.len() > 1 || !title.is_empty() {
            let _ = writeln!(out, "\n// Network {} [{}] {title}", i + 1, net.language);
        }
        let comment = line(&net.comment, language);
        if !comment.is_empty() {
            let _ = writeln!(out, "// {comment}");
        }
        match (&net.graph, &net.text) {
            (Some(g), _) => out.push_str(&graph(g)),
            (None, Some(text)) => out.push_str(text.trim_end()),
            (None, None) => out.push_str("// pusta sieć"),
        }
        out.push('\n');
    }
}

fn sequence(out: &mut String, q: &Sequence, language: &str) {
    if !q.before.is_empty() {
        out.push_str("\n// Przed krokami, w każdym cyklu\n");
        networks(out, &q.before, language);
    }
    for step in &q.steps {
        let first = if step.init { " (początkowy)" } else { "" };
        let _ = writeln!(out, "\nSTEP S{} {}{first}", step.number, step.name);
        for (qualifier, text) in &step.actions {
            let _ = writeln!(out, "  {qualifier}: {}", line(text, language));
        }
        for (kind, condition) in &step.conditions {
            let text = graph(condition).replace('\n', "\n    ");
            let _ = writeln!(out, "  {kind}:\n    {text}");
        }
    }
    for t in &q.transitions {
        let _ = writeln!(out, "\nTRANSITION T{} {}", t.number, t.name);
        if let Some(condition) = &t.graph {
            let text = graph(condition).replace('\n', "\n  ");
            let _ = writeln!(out, "  {text}");
        }
    }
    let links: Vec<String> = q.links.iter().map(|(a, b)| format!("{a}->{b}")).collect();
    let _ = writeln!(out, "\nLINKS {}", links.join(", "));
    if !q.after.is_empty() {
        out.push_str("\n// Po krokach, w każdym cyklu\n");
        networks(out, &q.after, language);
    }
}

fn code(out: &mut String, body: &Body, language: &str) {
    for section in body.sections.iter().filter(|s| !s.members.is_empty()) {
        let _ = writeln!(out, "{}", section.name.to_uppercase());
        members(out, &section.members, 1, language);
    }
    networks(out, &body.networks, language);
    if let Some(q) = &body.sequence {
        sequence(out, q, language);
    }
}

/// `FB12 "Motor" [LAD]`
pub fn heading(item: &Item) -> String {
    let class = match (item.kind.as_str(), item.class.as_str()) {
        ("type", _) => "UDT".to_string(),
        (_, "") => item.kind.clone(),
        (_, class) if class.ends_with("DB") => format!("DB{}", item.number),
        (_, class) => format!("{class}{}", item.number),
    };
    let language = match item.language.is_empty() || item.language == "DB" {
        true => String::new(),
        false => format!(" [{}]", item.language),
    };
    format!("{class} \"{}\"{language}", item.name)
}

/// A block, data type or table without its heading.
pub fn item(item: &Item, language: &str) -> String {
    let mut out = String::new();
    let Some(body) = &item.body else {
        let why = item.error.lines().last().unwrap_or_default().trim();
        let why = if item.protected {
            "chroniony hasłem"
        } else {
            why
        };
        return format!("// Brak treści: {why}\n");
    };
    for text in [&body.title, &body.comment] {
        let text = line(text, language);
        if !text.is_empty() {
            let _ = writeln!(out, "// {text}");
        }
    }
    if let Some(of) = body.facts.get("InstanceOfName") {
        let _ = writeln!(out, "// Instancja bloku \"{of}\"");
    }
    if let Some(of) = body.facts.get("ArrayDataType") {
        let last = body.facts.get("ArrayLimitUpperBound");
        let last = last.map_or("?", String::as_str);
        let _ = writeln!(out, "// Array[0..{last}] of {of}");
    }
    for tag in &body.tags {
        let sign = if tag.constant { ":=" } else { "@" };
        let _ = write!(out, "{} : {} {sign} {}", tag.name, tag.r#type, tag.address);
        for (word, text) in [("PLC", &tag.link), ("info", &tag.more)] {
            if !text.is_empty() {
                let _ = write!(out, " {word}={}", line(text, language));
            }
        }
        let comment = line(&tag.comment, language);
        if !comment.is_empty() {
            let _ = write!(out, " // {comment}");
        }
        out.push('\n');
    }
    if let Some(screen) = &body.screen {
        for thing in &screen.things {
            let text = line(&thing.text, language);
            if text.is_empty() && thing.tags.is_empty() && thing.opens.is_empty() {
                continue;
            }
            let _ = write!(out, "{} {}", thing.kind, thing.name);
            if !text.is_empty() {
                let _ = write!(out, " \"{text}\"");
            }
            if !thing.tags.is_empty() {
                let _ = write!(out, " tags={}", thing.tags.join(", "));
            }
            if !thing.opens.is_empty() {
                let _ = write!(out, " opens={}", thing.opens.join(", "));
            }
            out.push('\n');
        }
    }
    code(&mut out, body, language);
    out
}

#[cfg(test)]
#[allow(clippy::unwrap_used, clippy::indexing_slicing)]
mod tests {
    use super::*;
    use serde_json::{json, Value};

    fn text(parts: Value, wires: Value) -> String {
        let g: Graph = serde_json::from_value(json!({"parts": parts, "wires": wires})).unwrap();
        graph(&g)
    }

    fn contact(id: u32, of: &str) -> Value {
        json!({"id": id, "name": "Contact", "reads": {"operand": of}})
    }

    #[test]
    fn a_rung_becomes_an_expression() {
        let mut stop = contact(3, "\"Stop\"");
        stop["negated"] = json!(["operand"]);
        let out = text(
            json!([
                contact(1, "\"Start\""), contact(2, "\"Motor\""), stop,
                {"id": 4, "name": "O", "card": 2},
                {"id": 5, "name": "Coil", "reads": {"operand": "\"Motor\""}},
            ]),
            json!([
                [0, "", 1, "in"],
                [0, "", 2, "in"],
                [1, "out", 4, "in1"],
                [2, "out", 4, "in2"],
                [4, "out", 3, "in"],
                [3, "out", 5, "in"],
            ]),
        );
        assert_eq!(
            out,
            "\"Motor\" := (\"Start\" OR \"Motor\") AND NOT \"Stop\""
        );
    }

    #[test]
    fn boxes_name_their_pins_and_run_after_what_feeds_them() {
        let out = text(
            json!([
                {"id": 9, "name": "SCoil", "reads": {"operand": "#late"}},
                {"id": 7, "name": "TON", "instance": "\"T1\"", "choices": [["time_type", "Time"]],
                    "reads": {"PT": "T#5s"}, "writes": {"ET": ["#et"]}},
                {"id": 6, "name": "Gt", "reads": {"in1": "#level", "in2": "80"}},
                {"id": 8, "name": "Motor", "call": "FB", "instance": "\"M1\"", "reads": {"Speed": "50"}},
            ]),
            json!([[6, "out", 7, "IN"], [7, "Q", 9, "in"], [0, "", 8, "en"]]),
        );
        assert_eq!(
            out,
            "n7: TON<Time> \"T1\"(IN := (#level > 80), PT := T#5s, ET => #et)\n\
             SET #late WHEN n7.Q\n\
             n8: FB \"Motor\" \"M1\"(Speed := 50)"
        );
    }

    #[test]
    fn a_result_for_several_places_has_a_name_and_a_loop_ends() {
        let coil = |id: u32, of: &str| json!({"id": id, "name": "Coil", "reads": {"operand": of}});
        let out = text(
            json!([
                contact(1, "\"A_very_long_name_of_a_tag\""),
                coil(2, "#a"),
                coil(3, "#b")
            ]),
            json!([[1, "out", 2, "in"], [1, "out", 3, "in"]]),
        );
        assert_eq!(
            out,
            "n1 := \"A_very_long_name_of_a_tag\"\n#a := n1\n#b := n1"
        );
        let gate = |id: u32| json!({"id": id, "name": "A", "card": 1});
        let round = json!([[1, "out", 2, "in1"], [2, "out", 1, "in1"]]);
        assert_eq!(text(json!([gate(1), gate(2)]), round), "");
    }

    #[test]
    fn a_data_block_keeps_types_start_values_and_comments() {
        let db: Item = serde_json::from_value(json!({
            "id": 1, "kind": "block", "class": "GlobalDB", "number": 5, "name": "Data", "language": "DB",
            "body": {"sections": [{"name": "Static", "members": [
                {"name": "Limit", "type": "Int", "start": "80", "comment": "\u{1}en-GB\u{2}High\u{1}pl-PL\u{2}Górny\npróg"},
                {"name": "Motor", "type": "Struct", "members": [{"name": "On", "type": "Bool", "retain": true}]},
                {"name": "List", "type": "Array[0..1] of Int", "elements": [["1", "7"]]},
            ]}]},
        }))
        .unwrap();
        assert_eq!(heading(&db), "DB5 \"Data\"");
        assert_eq!(
            item(&db, "pl-PL"),
            "STATIC\n  Limit : Int := 80; // Górny próg\n  Motor : Struct;\n    On : Bool; // RETAIN\n  \
             List : Array[0..1] of Int;\n    [1] := 7;\n"
        );
    }
}
