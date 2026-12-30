//! Networks of LAD and FBD, after the schema `SW.PlcBlocks.LADFBD` of Openness.

use super::*;
use std::collections::BTreeMap;

/// The boxes that can be written without a pattern in the block. Every other one has a
/// version that only TIA Portal knows.
const BOXES: &[&str] = &[
    "Contact", "Not", "A", "O", "X", "Coil", "NegCoil", "SCoil", "RCoil", "Sr", "Rs", "PContact",
    "NContact", "PCoil", "NCoil", "PBox", "NBox", "Eq", "Ne", "Ge", "Le", "Gt", "Lt", "InRange",
    "OutRange", "Add", "Sub", "Mul", "Div", "Mod", "Neg", "Abs", "Inc", "Dec", "Min", "Max",
    "Limit", "Sqr", "Sqrt", "Ln", "Exp", "Sin", "Cos", "Tan", "Move", "Swap", "Convert", "Round",
    "Trunc", "Ceil", "Floor", "Norm_X", "Scale_X", "Jump", "JumpNot", "Return", "And", "Or", "Xor",
    "Inv", "Sel", "Shl", "Shr", "Rol", "Ror", "TrCoil", "SvCoil", "IlCoil",
];

/// Timers and counters: they have an instance and a version.
const TIMED: &[&str] = &["TON", "TOF", "TP", "TONR", "CTU", "CTD", "CTUD"];

/// Boxes with a rung through them: an output with nothing behind it is not worth a word.
fn is_bit_logic(name: &str) -> bool {
    let compares = ["Eq", "Ne", "Ge", "Le", "Gt", "Lt", "InRange", "OutRange"];
    let bits = ["Not", "A", "O", "X", "PBox", "NBox"];
    name.ends_with("Contact")
        || name.ends_with("Coil")
        || compares.contains(&name)
        || bits.contains(&name)
}

fn is_output(part: &Part, pin: &str) -> bool {
    if let Some((_, section, _)) = part.pins.iter().find(|(n, _, _)| n == pin) {
        return section == "Output" || section == "Return";
    }
    let pin = pin.to_ascii_lowercase();
    pin.starts_with("out") || ["eno", "q", "qu", "qd", "et", "cv", "ret_val"].contains(&&*pin)
}

/// The type of what stands at a pin, as far as the box tells it.
fn pin_type(part: &Part, pin: &str) -> String {
    if let Some((_, _, kind)) = part.pins.iter().find(|(n, _, _)| n == pin) {
        return kind.clone();
    }
    let choice = |key: &str| {
        let found = part.choices.iter().find(|(k, _)| k == key);
        found.map(|(_, v)| v.clone())
    };
    let source = || choice("SrcType").unwrap_or_default();
    match (part.name.as_str(), pin) {
        (_, "PT" | "ET") => choice("time_type").unwrap_or_default(),
        (_, "PV" | "CV") => choice("value_type").unwrap_or_default(),
        ("Shl" | "Shr" | "Rol" | "Ror", "n") => "UInt".into(),
        ("Scale_X", "min" | "max") => choice("DestType").unwrap_or_default(),
        (_, "en" | "pre" | "g") => "Bool".into(),
        (name, _) if TIMED.contains(&name) => "Bool".into(),
        _ => source(),
    }
}

/// What the file has about a network that is written again.
struct Pattern<'n> {
    parts: HashMap<u32, (&'n Node, Part)>,
    /// Operands at their pins: a constant says there which type it has.
    pins: HashMap<(u32, String), (String, Node)>,
}

fn pattern(old: Option<&Node>) -> Pattern<'_> {
    let mut out = Pattern {
        parts: HashMap::new(),
        pins: HashMap::new(),
    };
    let Some(old) = old else { return out };
    let nodes: HashMap<u32, &Node> = old
        .all("Parts")
        .flat_map(|p| &p.children)
        .map(|n| (mirror::uid(n), n))
        .collect();
    for part in mirror::graph(old).parts {
        if let Some(node) = nodes.get(&part.id) {
            out.parts.insert(part.id, (node, part));
        }
    }
    for wire in old.all("Wires").flat_map(|w| &w.children) {
        let ident = wire
            .child("IdentCon")
            .and_then(|c| nodes.get(&mirror::uid(c)));
        let Some(access) = ident else { continue };
        for pin in wire.all("NameCon") {
            let key = (
                mirror::uid(pin),
                pin.attr("Name").unwrap_or_default().into(),
            );
            let known = (mirror::operand(access), plain_node(access));
            out.pins.insert(key, known);
        }
    }
    out
}

type Pin = (u32, String);

#[derive(Default)]
struct Sheet {
    last: u32,
    accesses: Vec<Node>,
    wires: Vec<Node>,
}

impl Sheet {
    fn id(&mut self) -> String {
        self.last += 1;
        self.last.to_string()
    }

    fn operand(&mut self, mut access: Node) -> Node {
        let id = self.id();
        access.set("UId", &id);
        self.accesses.push(access);
        Node::new("IdentCon", &[("UId", &id)], Vec::new())
    }

    fn open(&mut self) -> Node {
        let id = self.id();
        Node::new("OpenCon", &[("UId", &id)], Vec::new())
    }

    fn wire(&mut self, ends: Vec<Node>) {
        self.wires.push(Node::new("Wire", &[], ends));
    }
}

fn pin_node(id: u32, name: &str) -> Node {
    Node::new(
        "NameCon",
        &[("UId", &id.to_string()), ("Name", name)],
        Vec::new(),
    )
}

impl Pen<'_> {
    fn box_node(
        &self,
        part: &Part,
        old: Option<&(&Node, Part)>,
        graph: &Graph,
        sheet: &mut Sheet,
    ) -> Result<Node, String> {
        let id = part.id.to_string();
        if let Some((node, was)) = old {
            let same = was.card == part.card
                && was.choices == part.choices
                && was.negated == part.negated
                && was.instance == part.instance
                && was.pins == part.pins;
            if same {
                return Ok(Node::clone(node));
            }
        }
        let mut instance = None;
        if !part.instance.is_empty() {
            let mut node = self.instance(&part.instance)?;
            node.set("UId", &sheet.id());
            instance = Some(node);
        } else if part.call == "FB" || TIMED.contains(&part.name.as_str()) {
            return Err(format!("{} has no instance", part.name));
        }
        let negated = part.negated.iter();
        let negated = negated.map(|n| Node::new("Negated", &[("Name", n)], Vec::new()));
        if !part.call.is_empty() {
            let info = [
                ("Name", part.name.as_str()),
                ("BlockType", part.call.as_str()),
            ];
            let mut info = Node::new("CallInfo", &info, Vec::new());
            info.children.extend(instance);
            info.children
                .extend(part.pins.iter().map(|(name, section, kind)| {
                    let attrs = [("Name", &**name), ("Section", section), ("Type", kind)];
                    Node::new("Parameter", &attrs, Vec::new())
                }));
            let mut call = Node::new("Call", &[("UId", &id)], vec![info]);
            call.children.extend(negated);
            return Ok(call);
        }
        // The same box somewhere else in the block tells the version.
        let sample = old.map(|(node, _)| *node).or(self.boxes.get(&part.name));
        let sample = sample.or(self.around.samples.boxes.get(&part.name));
        let timed = TIMED.contains(&part.name.as_str());
        if sample.is_none() && !timed && !BOXES.contains(&part.name.as_str()) {
            return Err(format!(
                "no block of this CPU has the instruction {} yet; insert the first one in TIA Portal",
                part.name
            ));
        }
        let mut node = Node::new("Part", &[("Name", &part.name)], Vec::new());
        let version = sample.and_then(|s| s.attr("Version"));
        if let Some(version) = version.or(timed.then_some("1.0")) {
            node.set("Version", version);
        }
        node.set("UId", &id);
        let ends = |pin: &str| {
            graph
                .wires
                .iter()
                .any(|(a, out, _, _)| *a == part.id && out == pin)
        };
        let has_en = ends("eno")
            || part.reads.contains_key("en")
            || part.open.iter().any(|p| p == "en")
            || graph
                .wires
                .iter()
                .any(|(_, _, b, pin)| *b == part.id && pin == "en");
        let eno = ends("eno") || part.writes.contains_key("eno");
        match old.and_then(|(n, _)| n.attr("DisabledENO")) {
            Some(was) => node.set("DisabledENO", if eno { "false" } else { was }),
            None if has_en && !eno => node.set("DisabledENO", "true"),
            None => {}
        }
        let kept = |name: &'static str| {
            let all = old.into_iter().flat_map(move |(n, _)| n.all(name));
            all.cloned().collect::<Vec<Node>>()
        };
        node.children.extend(kept("Equation"));
        node.children.extend(instance);
        if let Some(card) = part.card {
            let attrs = [("Name", "Card"), ("Type", "Cardinality")];
            node.children
                .push(Node::leaf("TemplateValue", &attrs, &card.to_string()));
        }
        for (name, value) in &part.choices {
            let known = sample.and_then(|s| {
                let mut all = s.all("TemplateValue");
                all.find(|t| t.attr("Name") == Some(name))?.attr("Type")
            });
            let attrs = [("Name", &**name), ("Type", known.unwrap_or("Type"))];
            node.children
                .push(Node::leaf("TemplateValue", &attrs, value));
        }
        // A type that the user has chosen is no longer an automatic one.
        let chosen = |n: &Node| {
            let name = n.attr("Name").unwrap_or_default();
            let of = |p: &Part| p.choices.iter().find(|(k, _)| k == name).cloned();
            old.is_some_and(|(_, was)| of(was) == of(part))
        };
        node.children
            .extend(kept("AutomaticTyped").into_iter().filter(chosen));
        node.children.extend(kept("Invisible"));
        node.children.extend(negated);
        node.children.extend(kept("Comment"));
        Ok(node)
    }

    /// Nothing for a network without anything in it.
    pub(super) fn flgnet(&self, new: &Graph, old: Option<&Node>) -> Result<Option<Node>, String> {
        if new.parts.is_empty() && new.labels.is_empty() {
            return Ok(None);
        }
        if let Some(old) = old.filter(|o| mirror::graph(o) == *new) {
            return Ok(Some(old.clone()));
        }
        let known = pattern(old);
        let mut sheet = Sheet {
            last: new.parts.iter().map(|p| p.id).max().unwrap_or(0).max(20),
            ..Sheet::default()
        };
        // An instance that stays keeps its number, which is not one of a part.
        for (node, _) in known.parts.values() {
            for inner in node
                .children
                .iter()
                .flat_map(|c| std::iter::once(c).chain(&c.children))
            {
                sheet.last = sheet.last.max(mirror::uid(inner));
            }
        }
        let mut parts = Vec::new();
        for part in &new.parts {
            let old = known.parts.get(&part.id);
            let old = old.filter(|(_, was)| was.name == part.name && was.call == part.call);
            let made = self.box_node(part, old, new, &mut sheet);
            parts.push(made.map_err(|e| format!("{}: {e}", part.name))?);
        }
        for part in &new.parts {
            for (pin, text) in &part.reads {
                let access = match known.pins.get(&(part.id, pin.clone())) {
                    Some((was, node)) if was == text => node.clone(),
                    _ if pin == "label" => {
                        let label = Node::new("Label", &[("Name", text.trim())], Vec::new());
                        Node::new("Access", &[("Scope", "Label")], vec![label])
                    }
                    _ => {
                        let made = self.access(text, &pin_type(part, pin));
                        made.map_err(|e| format!("{}.{pin}: {e}", part.name))?
                    }
                };
                let from = sheet.operand(access);
                sheet.wire(vec![from, pin_node(part.id, pin)]);
            }
        }
        // All that begins at one pin is one wire.
        let mut ways: Vec<(Pin, Vec<Node>)> = Vec::new();
        let mut lead = |from: Pin, to: Node| match ways.iter_mut().find(|(f, _)| *f == from) {
            Some((_, ends)) => ends.push(to),
            None => ways.push((from, vec![to])),
        };
        for (from, out, to, into) in &new.wires {
            lead((*from, out.clone()), pin_node(*to, into));
        }
        for part in &new.parts {
            for (pin, texts) in &part.writes {
                for text in texts {
                    let access = self.access(text, "");
                    let access = access.map_err(|e| format!("{}.{pin}: {e}", part.name))?;
                    lead((part.id, pin.clone()), sheet.operand(access));
                }
            }
        }
        for ((id, pin), ends) in ways {
            let from = match id {
                0 => Node::new("Powerrail", &[], Vec::new()),
                id => pin_node(id, &pin),
            };
            sheet.wire(std::iter::once(from).chain(ends).collect());
        }
        for part in &new.parts {
            self.open_pins(part, new, &known, &mut sheet);
        }
        let mut net = Node::new("FlgNet", &[], Vec::new());
        net.attrs = self.space("FlgNet", old);
        if !new.labels.is_empty() {
            let labels = new.labels.iter().map(|name| {
                let label = Node::new("Label", &[("Name", name)], Vec::new());
                Node::new("LabelDeclaration", &[("UId", &sheet.id())], vec![label])
            });
            let labels = labels.collect();
            net.children.push(Node::new("Labels", &[], labels));
        }
        for i in 0..sheet.wires.len() {
            let id = sheet.id();
            if let Some(wire) = sheet.wires.get_mut(i) {
                wire.set("UId", &id);
            }
        }
        sheet.accesses.append(&mut parts);
        net.children.push(Node::new("Parts", &[], sheet.accesses));
        if !sheet.wires.is_empty() {
            net.children.push(Node::new("Wires", &[], sheet.wires));
        }
        Ok(Some(net))
    }

    /// TIA Portal wants to be told that nothing is connected to a pin.
    fn open_pins(&self, part: &Part, graph: &Graph, known: &Pattern, sheet: &mut Sheet) {
        let used = |pin: &str| {
            part.reads.contains_key(pin)
                || part.writes.contains_key(pin)
                || graph.wires.iter().any(|(a, out, b, into)| {
                    (*a == part.id && out == pin) || (*b == part.id && into == pin)
                })
        };
        let mut pins: BTreeMap<&str, bool> = BTreeMap::new();
        for pin in &part.open {
            let was = known.parts.get(&part.id);
            let was = was.is_some_and(|(_, p)| p.open.contains(pin));
            let out = is_output(part, pin);
            let silent = out && (is_bit_logic(&part.name) || pin == "eno");
            if was || !silent {
                pins.insert(pin, out);
            }
        }
        for (pin, _, _) in &part.pins {
            pins.insert(pin, is_output(part, pin));
        }
        for (pin, out) in pins.into_iter().filter(|(pin, _)| !used(pin)) {
            let (open, own) = (sheet.open(), pin_node(part.id, pin));
            sheet.wire(if out {
                vec![own, open]
            } else {
                vec![open, own]
            });
        }
    }
}
