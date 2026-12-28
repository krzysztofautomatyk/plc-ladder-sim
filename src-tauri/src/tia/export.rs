//! A project of the editor as SimaticML, the XML that TIA Portal imports.
//!
//! What cannot be said in it with the same meaning is an error, never left out in
//! silence. The files are the same for the same project.

use super::model::{keys, metadata_of, vars_of, Findings, Level, Project, Unit, UnitKind, Var};
use super::model::{DATA_BLOCK, EDGE_BLOCK, SKIPPED};
use super::xml::{self, escape, Node};
use crate::plc::compiler::{Address, CmpOp, LadderElement, MathOp, MemArea, Rung};
use crate::plc::siemens::{format_siemens, instance_of};
use crate::plc::symbols::{DataType, PlcSymbol, SiemensTag};
use serde::Serialize;
use std::collections::{BTreeMap, BTreeSet, HashMap};

/// What the XML depends on in the project that receives it.
#[derive(Debug, Clone)]
pub struct Target {
    /// Of TIA Portal, for example 19.
    pub version: u32,
    /// Language of the comments, for example `en-US`.
    pub culture: String,
    /// Blocks that are there already: class (`FC`, `DB`), number and name.
    pub numbers: Vec<(&'static str, u32, String)>,
}

impl Target {
    /// Whether a block can have this number without pushing out another one.
    fn is_free(&self, class: &str, number: u32, name: &str) -> bool {
        let same = |other: &str| other.eq_ignore_ascii_case(name);
        let taken = |n: &(&'static str, u32, String)| n.0 == class && n.1 == number && !same(&n.2);
        !self.numbers.iter().any(taken)
    }
}

impl Default for Target {
    fn default() -> Self {
        Self {
            version: 19,
            culture: "en-US".into(),
            numbers: Vec::new(),
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
pub enum BlockKind {
    #[serde(rename = "OB")]
    Ob,
    #[serde(rename = "FC")]
    Fc,
    #[serde(rename = "DB")]
    Db,
    /// Memory of one timer or counter.
    #[serde(rename = "IDB")]
    Instance,
}

#[derive(Debug, Clone)]
pub struct Block {
    pub name: String,
    pub kind: BlockKind,
    /// Folder of the program blocks, empty for the first level.
    pub group: String,
    pub xml: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct TagOut {
    pub name: String,
    pub r#type: &'static str,
    pub address: String,
    pub comment: String,
    pub accessible: bool,
    pub writable: bool,
    pub visible: bool,
    pub table: String,
}

/// Everything for TIA Portal, in the order in which it can be imported.
#[derive(Debug, Default)]
pub struct Package {
    pub blocks: Vec<Block>,
    pub tags: Vec<TagOut>,
    pub findings: Findings,
}

type Key = (MemArea, u16);

fn type_name(data_type: DataType) -> &'static str {
    match data_type {
        DataType::Bool => "Bool",
        DataType::Word => "Word",
        DataType::Int => "Int",
        DataType::DInt => "DInt",
        DataType::UInt => "UInt",
    }
}

fn is_bit(area: MemArea) -> bool {
    matches!(area, MemArea::Discrete | MemArea::Coil | MemArea::MemoryBit)
}

/// Tag that TIA Portal needs for an address without one. The import leaves out tags
/// with exactly this name.
pub fn automatic_name(a: &Address) -> String {
    let text = format_siemens(a);
    format!("Tag_{}", text.trim_start_matches('%').replace('.', "_"))
}

/// Name of a register of `DATA_BLOCK` that has no tag.
pub fn register_name(index: u16) -> String {
    format!("W{}", u32::from(index) * 2)
}

pub fn instance_name(timer: bool, number: u16) -> String {
    let kind = if timer { "Timer" } else { "Counter" };
    format!("IEC_{kind}_{number}_DB")
}

/// A member of a data block on its way to TIA Portal.
struct Item {
    /// Below the block; more than one part is a structure.
    path: Vec<String>,
    node: Node,
    comment: String,
}

struct Exporter<'a> {
    project: &'a Project,
    target: &'a Target,
    findings: Findings,
    tags: HashMap<Key, &'a PlcSymbol>,
    /// Addresses of the program that need a tag, or a word of a data block.
    used: BTreeMap<Key, ()>,
    instances: BTreeMap<(bool, u16), &'static str>,
    names: BTreeMap<(bool, u16), String>,
    db_numbers: BTreeMap<String, String>,
    db_groups: BTreeMap<String, String>,
    edges: usize,
    /// Where the element is that is being written.
    at: String,
}

pub fn export(project: &Project, target: &Target) -> Package {
    let mut names = BTreeMap::new();
    for (timer, prefix) in [(true, keys::TIMER), (false, keys::COUNTER)] {
        for (number, name) in metadata_of(project, prefix) {
            if let Ok(number) = number.parse() {
                names.insert((timer, number), name);
            }
        }
    }
    let mut tags = HashMap::new();
    for tag in &project.tags {
        tags.entry((tag.area, tag.index)).or_insert(tag);
    }
    let mut exporter = Exporter {
        project,
        target,
        findings: Findings::default(),
        tags,
        used: BTreeMap::new(),
        instances: BTreeMap::new(),
        names,
        db_numbers: metadata_of(project, keys::DB_NUMBER),
        db_groups: metadata_of(project, keys::DB_GROUP),
        edges: 0,
        at: String::new(),
    };
    exporter.find_instances();
    // The code first: it tells which tags and data it needs.
    let mut code = Vec::new();
    for unit in callees_first(&project.programs) {
        code.push(exporter.code_block(unit));
    }
    let mut blocks = exporter.data_blocks();
    blocks.extend(code);
    let tags = exporter.tag_list();
    exporter.check_names(&blocks, &tags);
    exporter.check_overlaps();
    Package {
        blocks,
        tags,
        findings: exporter.findings,
    }
}

/// A block can only be imported after the blocks it calls.
fn callees_first(units: &[Unit]) -> Vec<&Unit> {
    fn visit<'a>(
        unit: &'a Unit,
        units: &'a [Unit],
        seen: &mut BTreeSet<&'a str>,
        out: &mut Vec<&'a Unit>,
    ) {
        if !seen.insert(&unit.id) {
            return;
        }
        for id in &unit.calls {
            if let Some(callee) = units.iter().find(|u| u.id == *id) {
                visit(callee, units, seen, out);
            }
        }
        out.push(unit);
    }
    let (mut seen, mut out) = (BTreeSet::new(), Vec::new());
    for unit in units.iter().filter(|u| u.kind == UnitKind::Program) {
        visit(unit, units, &mut seen, &mut out);
    }
    for unit in units {
        visit(unit, units, &mut seen, &mut out);
    }
    out
}

/// Every element of a network, also inside parallel groups.
pub fn elements(rung: &Rung) -> Vec<&LadderElement> {
    fn add<'a>(list: &'a [LadderElement], out: &mut Vec<&'a LadderElement>) {
        for e in list {
            match e {
                LadderElement::ParallelGroup { branches, .. } => {
                    branches.iter().for_each(|b| add(b, out));
                }
                e => out.push(e),
            }
        }
    }
    let mut out = Vec::new();
    rung.or_branches.iter().for_each(|b| add(b, &mut out));
    add(&rung.elements, &mut out);
    out
}

/// Where the power of a network comes from, or an operand.
#[derive(Debug, Clone, PartialEq, Eq)]
enum Source {
    Rail,
    Pin(u32, &'static str),
    Operand(u32),
}

#[derive(Default)]
struct Net {
    last: u32,
    accesses: String,
    parts: String,
    wires: Vec<(Source, Vec<String>)>,
    /// Timers and counters.
    blocks: Vec<u32>,
}

impl Net {
    fn id(&mut self) -> u32 {
        // TIA Portal itself starts with 21.
        self.last = self.last.max(20) + 1;
        self.last
    }

    fn part(&mut self, name: &str, attrs: &str, inner: &str) -> u32 {
        let id = self.id();
        self.parts.push_str(&match inner {
            "" => format!("<Part Name=\"{name}\" UId=\"{id}\"{attrs} />"),
            _ => format!("<Part Name=\"{name}\" UId=\"{id}\"{attrs}>{inner}</Part>"),
        });
        id
    }

    fn connect(&mut self, source: &Source, id: u32, pin: &str) {
        self.sink(source, format!("<NameCon UId=\"{id}\" Name=\"{pin}\" />"));
    }

    fn sink(&mut self, source: &Source, sink: String) {
        // Power fans out from one wire, but every operand has a wire of its own.
        match self.wires.iter_mut().find(|(s, _)| s == source) {
            Some((_, sinks)) => sinks.push(sink),
            None => self.wires.push((source.clone(), vec![sink])),
        }
    }

    fn output(&mut self, id: u32, pin: &'static str, access: u32) {
        self.sink(
            &Source::Pin(id, pin),
            format!("<IdentCon UId=\"{access}\" />"),
        );
    }

    /// TIA Portal wants to be told that an output of a block goes nowhere.
    fn leave_open(&mut self, id: u32, pin: &'static str) {
        let end = self.id();
        self.sink(&Source::Pin(id, pin), format!("<OpenCon UId=\"{end}\" />"));
    }

    fn write(mut self, version: u32) -> String {
        for block in std::mem::take(&mut self.blocks) {
            let q = Source::Pin(block, "Q");
            if !self.wires.iter().any(|(source, _)| *source == q) {
                self.leave_open(block, "Q");
            }
        }
        let mut wires = String::new();
        for (source, sinks) in std::mem::take(&mut self.wires) {
            let source = match source {
                Source::Rail => "<Powerrail />".to_string(),
                Source::Pin(id, pin) => format!("<NameCon UId=\"{id}\" Name=\"{pin}\" />"),
                Source::Operand(id) => format!("<IdentCon UId=\"{id}\" />"),
            };
            let id = self.id();
            wires.push_str(&format!(
                "<Wire UId=\"{id}\">{source}{}</Wire>",
                sinks.concat()
            ));
        }
        let schema = if version >= 19 { 5 } else { 4 };
        format!(
            "<FlgNet xmlns=\"http://www.siemens.com/automation/Openness/SW/NetworkSource/FlgNet/v{schema}\">\
             <Parts>{}{}</Parts><Wires>{wires}</Wires></FlgNet>",
            self.accesses, self.parts
        )
    }
}

fn text_items(id: &mut u32, composition: &str, culture: &str, text: &str) -> String {
    let (outer, inner) = (*id, *id + 1);
    *id += 2;
    format!(
        "<MultilingualText ID=\"{outer:X}\" CompositionName=\"{composition}\"><ObjectList>\
         <MultilingualTextItem ID=\"{inner:X}\" CompositionName=\"Items\"><AttributeList>\
         <Culture>{}</Culture><Text>{}</Text></AttributeList></MultilingualTextItem>\
         </ObjectList></MultilingualText>",
        escape(culture),
        escape(text)
    )
}

/// The first line of a comment is the title of the network, which TIA Portal limits.
fn title_and_comment(text: &str) -> (String, String) {
    let (first, rest) = text.trim().split_once('\n').unwrap_or((text.trim(), ""));
    if first.chars().count() <= 128 {
        return (first.trim().to_string(), rest.trim().to_string());
    }
    (
        first.chars().take(125).collect::<String>() + "...",
        text.trim().to_string(),
    )
}

const SECTIONS: &str =
    "<Sections xmlns=\"http://www.siemens.com/automation/Openness/SW/Interface/v5\">";

impl Exporter<'_> {
    fn error(&mut self, message: impl Into<String>) {
        let at = self.at.clone();
        self.findings.add(Level::Error, at, message);
    }

    fn warn(&mut self, message: impl Into<String>) {
        let at = self.at.clone();
        self.findings.add(Level::Warning, at, message);
    }

    /// V19 has namespaces and wants to see one, also when it is empty.
    fn name(&self, name: &str) -> String {
        let space = if self.target.version >= 19 {
            "<Namespace />"
        } else {
            ""
        };
        format!("<Name>{}</Name>{space}", escape(name))
    }

    fn document(&self, block: &str) -> String {
        format!(
            "<?xml version=\"1.0\" encoding=\"utf-8\"?>\n<Document><Engineering version=\"V{}\" />{block}</Document>\n",
            self.target.version
        )
    }

    fn find_instances(&mut self) {
        let project = self.project;
        for unit in &project.programs {
            for (i, rung) in unit
                .program
                .rungs
                .iter()
                .enumerate()
                .filter(|(_, r)| r.enabled)
            {
                self.at = place(unit, i);
                for e in elements(rung) {
                    use LadderElement as E;
                    let (key, kind) = match e {
                        E::Ton { timer_index, .. } => ((true, *timer_index), "TON"),
                        E::Tof { timer_index, .. } => ((true, *timer_index), "TOF"),
                        E::Rto { timer_index, .. } => ((true, *timer_index), "TONR"),
                        E::Ctu { counter_index, .. } => ((false, *counter_index), "CTU"),
                        E::Ctd { counter_index, .. } => ((false, *counter_index), "CTD"),
                        _ => continue,
                    };
                    if self.instances.insert(key, kind).is_some() {
                        let name = self.instance(key);
                        self.error(format!("the instance {name} is used by two blocks"));
                    }
                }
            }
        }
    }

    fn instance(&self, key: (bool, u16)) -> String {
        let known = self.names.get(&key).cloned();
        known.unwrap_or_else(|| instance_name(key.0, key.1))
    }

    // -- operands ----------------------------------------------------------

    fn data_type(&self, a: &Address) -> DataType {
        match self.tags.get(&(a.area, a.index)) {
            Some(tag) => tag.data_type,
            None if is_bit(a.area) => DataType::Bool,
            None => DataType::Int,
        }
    }

    /// The path of names that leads to an address.
    fn path(&mut self, a: &Address) -> Vec<String> {
        if let Some((timer, number, done)) = instance_of(a) {
            let key = (timer, number);
            let member = match (self.instances.get(&key).copied(), done) {
                (None, _) => {
                    let name = self.instance(key);
                    self.error(format!("{name} is read, but no timer or counter has it"));
                    "Q"
                }
                (Some("CTU"), true) => "QU",
                (Some("CTD"), true) => "QD",
                (_, true) => "Q",
                (Some("CTU" | "CTD"), false) => "CV",
                (_, false) => "ET",
            };
            return vec![self.instance(key), member.to_string()];
        }
        self.used.insert((a.area, a.index), ());
        let name = self.tags.get(&(a.area, a.index)).map(|t| t.name.clone());
        match (a.area, name) {
            (MemArea::Discrete | MemArea::Coil | MemArea::InputReg, Some(name)) => vec![name],
            (_, Some(name)) if name.contains('.') => name.split('.').map(String::from).collect(),
            (MemArea::Holding, name) => vec![
                DATA_BLOCK.to_string(),
                name.unwrap_or_else(|| register_name(a.index)),
            ],
            (_, Some(name)) => vec![name],
            (_, None) => vec![automatic_name(&Address {
                bit: None,
                ..a.clone()
            })],
        }
    }

    fn symbol(&mut self, net: &mut Net, a: &Address) -> u32 {
        let path = self.path(a);
        let id = net.id();
        let last = path.len().saturating_sub(1);
        let components: String = path
            .iter()
            .enumerate()
            .map(|(i, name)| {
                let slice = a.bit.filter(|_| i == last);
                let slice = slice.map_or(String::new(), |bit| {
                    format!(" SliceAccessModifier=\"x{bit}\"")
                });
                format!("<Component Name=\"{}\"{slice} />", escape(name))
            })
            .collect();
        net.accesses.push_str(&format!(
            "<Access Scope=\"GlobalVariable\" UId=\"{id}\"><Symbol>{components}</Symbol></Access>"
        ));
        id
    }

    fn literal(&mut self, net: &mut Net, data_type: &str, value: &str) -> u32 {
        let id = net.id();
        let (scope, data_type) = match data_type {
            "Time" => ("TypedConstant", String::new()),
            _ => (
                "LiteralConstant",
                format!("<ConstantType>{data_type}</ConstantType>"),
            ),
        };
        net.accesses.push_str(&format!(
            "<Access Scope=\"{scope}\" UId=\"{id}\"><Constant>{data_type}\
             <ConstantValue>{value}</ConstantValue></Constant></Access>"
        ));
        id
    }

    /// An operand of one bit, wired to a pin.
    fn bit(&mut self, net: &mut Net, a: &Address, part: u32, pin: &str) {
        let done = matches!(instance_of(a), Some((_, _, true)));
        if !is_bit(a.area) && a.bit.is_none() && !done {
            self.error(format!(
                "{} is a whole word, but a bit is needed here, for example {}",
                format_siemens(a),
                format_siemens(&Address {
                    bit: Some(0),
                    ..a.clone()
                }),
            ));
        }
        let access = self.symbol(net, a);
        net.connect(&Source::Operand(access), part, pin);
    }

    /// The type in which a box works on these operands.
    fn common_type(&mut self, operands: &[&Address], math: bool) -> &'static str {
        let time = |a: &Address| matches!(instance_of(a), Some((true, _, false)));
        let mut types = BTreeSet::new();
        for a in operands.iter().filter(|a| a.area != MemArea::Constant) {
            types.insert(match instance_of(a) {
                Some((true, _, false)) => "Time",
                Some((false, _, false)) => "Int",
                Some((_, _, true)) => "Bool",
                None => type_name(self.data_type(a)),
            });
        }
        if operands.iter().any(|a| time(a)) {
            if types.len() > 1 || math {
                self.error(
                    "the elapsed time of a timer has the type Time in TIA Portal; compare it \
                     with a constant in ms",
                );
            }
            return "Time";
        }
        if types.contains("Bool") || types.contains("DInt") {
            self.error("this box needs operands of 16 bits: Int, UInt or Word");
        }
        let large = |a: &&&Address| a.area == MemArea::Constant && a.index > 32_767;
        let is_large = operands.iter().any(|a| large(&a));
        match () {
            () if types.contains("Int") => {
                if is_large {
                    self.error("a constant above 32767 does not fit the type Int; use UInt");
                }
                "Int"
            }
            () if types.contains("UInt") => "UInt",
            () if types.contains("Word") && !math => "Word",
            () if types.contains("Word") || is_large => "UInt",
            () => "Int",
        }
    }

    fn value(&mut self, net: &mut Net, a: &Address, data_type: &str, part: u32, pin: &str) {
        let access = match a.area {
            MemArea::Constant => {
                let value = match data_type {
                    "Time" => format!("T#{}ms", a.index),
                    "Word" => format!("16#{:X}", a.index),
                    _ => a.index.to_string(),
                };
                self.literal(net, data_type, &value)
            }
            _ => self.symbol(net, a),
        };
        net.connect(&Source::Operand(access), part, pin);
    }

    // -- networks ----------------------------------------------------------

    /// Writes elements in series and gives the source of the power behind them.
    fn series(&mut self, net: &mut Net, list: &[LadderElement], mut power: Source) -> Source {
        for e in list {
            power = self.element(net, e, power);
        }
        power
    }

    fn group(&mut self, net: &mut Net, branches: &[Vec<LadderElement>], power: Source) -> Source {
        let ends: Vec<Source> = branches
            .iter()
            .map(|b| self.series(net, b, power.clone()))
            .collect();
        if let [only] = ends.as_slice() {
            return only.clone();
        }
        if ends.contains(&power) {
            self.error("a branch without a contact bridges the others");
        }
        let count = format!(
            "<TemplateValue Name=\"Card\" Type=\"Cardinality\">{}</TemplateValue>",
            ends.len()
        );
        let or = net.part("O", "", &count);
        for (i, end) in ends.iter().enumerate() {
            net.connect(end, or, &format!("in{}", i + 1));
        }
        Source::Pin(or, "out")
    }

    fn contact(&mut self, net: &mut Net, a: &Address, negated: bool, power: &Source) -> Source {
        let negated = if negated {
            "<Negated Name=\"operand\" />"
        } else {
            ""
        };
        let part = net.part("Contact", "", negated);
        net.connect(power, part, "in");
        self.bit(net, a, part, "operand");
        Source::Pin(part, "out")
    }

    fn edge(&mut self, net: &mut Net, name: &str, a: &Address, power: &Source) -> Source {
        let part = net.part(name, "", "");
        net.connect(power, part, "pre");
        self.bit(net, a, part, "operand");
        self.edges += 1;
        let id = net.id();
        net.accesses.push_str(&format!(
            "<Access Scope=\"GlobalVariable\" UId=\"{id}\"><Symbol><Component Name=\"{EDGE_BLOCK}\" />\
             <Component Name=\"E{}\" /></Symbol></Access>",
            self.edges
        ));
        net.connect(&Source::Operand(id), part, "bit");
        Source::Pin(part, "out")
    }

    fn coil(&mut self, net: &mut Net, name: &str, a: &Address, negated: bool, power: &Source) {
        if matches!(a.area, MemArea::Discrete | MemArea::InputReg) || instance_of(a).is_some() {
            self.error(format!("a program cannot write {}", format_siemens(a)));
        }
        let negated = if negated {
            "<Negated Name=\"operand\" />"
        } else {
            ""
        };
        let part = net.part(name, "", negated);
        net.connect(power, part, "in");
        self.bit(net, a, part, "operand");
    }

    fn instance_part(&mut self, net: &mut Net, key: (bool, u16), name: &str) -> u32 {
        let id = net.id();
        let template = if key.0 {
            "<TemplateValue Name=\"time_type\" Type=\"Type\">Time</TemplateValue>"
        } else {
            "<TemplateValue Name=\"value_type\" Type=\"Type\">Int</TemplateValue>"
        };
        let inner = format!(
            "<Instance Scope=\"GlobalVariable\" UId=\"{id}\"><Component Name=\"{}\" /></Instance>{template}",
            escape(&self.instance(key))
        );
        let part = net.part(name, " Version=\"1.0\"", &inner);
        net.blocks.push(part);
        part
    }

    #[allow(clippy::too_many_arguments)]
    fn timer(
        &mut self,
        net: &mut Net,
        name: &str,
        number: u16,
        preset_ms: u32,
        reset: Option<&Address>,
        done: Option<&Address>,
        power: &Source,
    ) -> Source {
        if preset_ms > i32::MAX as u32 {
            self.error("the time is longer than the 24 days that TIA Portal allows");
        }
        let part = self.instance_part(net, (true, number), name);
        net.connect(power, part, "IN");
        if name == "TONR" {
            self.input(net, reset, part, "R");
        }
        let time = self.literal(net, "Time", &format!("T#{preset_ms}ms"));
        net.connect(&Source::Operand(time), part, "PT");
        net.leave_open(part, "ET");
        let q = Source::Pin(part, "Q");
        if let Some(done) = done {
            self.coil(net, "Coil", done, false, &q);
        }
        q
    }

    /// An input of a block that is off when nothing is connected.
    fn input(&mut self, net: &mut Net, a: Option<&Address>, part: u32, pin: &str) {
        match a {
            Some(a) => self.bit(net, a, part, pin),
            None => {
                let off = self.literal(net, "Bool", "FALSE");
                net.connect(&Source::Operand(off), part, pin);
            }
        }
    }

    #[allow(clippy::too_many_arguments)]
    fn counter(
        &mut self,
        net: &mut Net,
        up: bool,
        number: u16,
        preset: u16,
        input: Option<&Address>,
        done: Option<&Address>,
        power: &Source,
    ) -> Source {
        if preset > 32_767 {
            self.error("a counter of the type Int counts to 32767");
        }
        if !up {
            self.warn(
                "CTD: in TIA Portal Q is on until the first LD, because the count is 0; here it is \
                 off",
            );
        }
        let (name, clock, side) = if up {
            ("CTU", "CU", "R")
        } else {
            ("CTD", "CD", "LD")
        };
        let part = self.instance_part(net, (false, number), name);
        net.connect(power, part, clock);
        self.input(net, input, part, side);
        let count = self.literal(net, "Int", &preset.to_string());
        net.connect(&Source::Operand(count), part, "PV");
        net.leave_open(part, "CV");
        let q = Source::Pin(part, "Q");
        if let Some(done) = done {
            self.coil(net, "Coil", done, false, &q);
        }
        q
    }

    fn destination(&mut self, net: &mut Net, dest: &Address, part: u32, pin: &'static str) {
        if matches!(dest.area, MemArea::InputReg | MemArea::Constant)
            || is_bit(dest.area)
            || instance_of(dest).is_some()
        {
            self.error(format!("{} cannot take the result", format_siemens(dest)));
        }
        let access = self.symbol(net, dest);
        net.output(part, pin, access);
    }

    fn element(&mut self, net: &mut Net, e: &LadderElement, power: Source) -> Source {
        use LadderElement as E;
        match e {
            E::Wire { .. } => {}
            E::ParallelGroup { branches, .. } => return self.group(net, branches, power),
            E::ContactNo { address, .. } => return self.contact(net, address, false, &power),
            E::ContactNc { address, .. } => return self.contact(net, address, true, &power),
            E::ContactRising { address, .. } => return self.edge(net, "PContact", address, &power),
            E::ContactFalling { address, .. } => {
                return self.edge(net, "NContact", address, &power)
            }
            // An output passes the power on, so what follows hangs on the same wire.
            E::Coil { address, .. } => self.coil(net, "Coil", address, false, &power),
            E::CoilNegated { address, .. } => self.coil(net, "Coil", address, true, &power),
            E::CoilSet { address, .. } => self.coil(net, "SCoil", address, false, &power),
            E::CoilReset { address, .. } => self.coil(net, "RCoil", address, false, &power),
            E::Ton {
                preset_ms,
                timer_index,
                done_address,
                ..
            } => {
                let done = done_address.as_ref();
                return self.timer(net, "TON", *timer_index, *preset_ms, None, done, &power);
            }
            E::Tof {
                preset_ms,
                timer_index,
                done_address,
                ..
            } => {
                let done = done_address.as_ref();
                return self.timer(net, "TOF", *timer_index, *preset_ms, None, done, &power);
            }
            E::Rto {
                preset_ms,
                timer_index,
                done_address,
                reset_address,
                ..
            } => {
                let (done, reset) = (done_address.as_ref(), reset_address.as_ref());
                return self.timer(net, "TONR", *timer_index, *preset_ms, reset, done, &power);
            }
            E::Ctu {
                preset,
                counter_index,
                done_address,
                reset_address,
                ..
            } => {
                let (done, reset) = (done_address.as_ref(), reset_address.as_ref());
                return self.counter(net, true, *counter_index, *preset, reset, done, &power);
            }
            E::Ctd {
                preset,
                counter_index,
                done_address,
                load_address,
                ..
            } => {
                let (done, load) = (done_address.as_ref(), load_address.as_ref());
                return self.counter(net, false, *counter_index, *preset, load, done, &power);
            }
            E::Compare { op, a, b, .. } => {
                let data_type = self.common_type(&[a, b], false);
                let name = match op {
                    CmpOp::Eq => "Eq",
                    CmpOp::Ne => "Ne",
                    CmpOp::Gt => "Gt",
                    CmpOp::Ge => "Ge",
                    CmpOp::Lt => "Lt",
                    CmpOp::Le => "Le",
                };
                let part = net.part(name, "", &source_type(data_type));
                net.connect(&power, part, "pre");
                self.value(net, a, data_type, part, "in1");
                self.value(net, b, data_type, part, "in2");
                return Source::Pin(part, "out");
            }
            E::Math { op, a, b, dest, .. } => {
                let data_type = self.common_type(&[a, b, dest], true);
                let card = "<TemplateValue Name=\"Card\" Type=\"Cardinality\">2</TemplateValue>";
                let (name, card) = match op {
                    MathOp::Add => ("Add", card),
                    MathOp::Sub => ("Sub", ""),
                    MathOp::Mul => ("Mul", card),
                    MathOp::Div => ("Div", ""),
                };
                let inner = format!("{card}{}", source_type(data_type));
                let part = net.part(name, " DisabledENO=\"true\"", &inner);
                net.connect(&power, part, "en");
                self.value(net, a, data_type, part, "in1");
                self.value(net, b, data_type, part, "in2");
                self.destination(net, dest, part, "out");
            }
            E::Move { source, dest, .. } => {
                let data_type = match source.area {
                    MemArea::Constant => self.common_type(&[source, dest], false),
                    _ => {
                        if matches!(instance_of(source), Some((true, _, _))) {
                            self.error(
                                "MOVE of the elapsed time needs a destination of the type Time, \
                                 which this editor does not have",
                            );
                        }
                        if is_bit(source.area) {
                            self.error(format!(
                                "MOVE cannot read the bit {}",
                                format_siemens(source)
                            ));
                        }
                        "Int"
                    }
                };
                let card = "<TemplateValue Name=\"Card\" Type=\"Cardinality\">1</TemplateValue>";
                let part = net.part("Move", " DisabledENO=\"true\"", card);
                net.connect(&power, part, "en");
                self.value(net, source, data_type, part, "in");
                self.destination(net, dest, part, "out1");
            }
        }
        power
    }

    fn network(&mut self, rung: &Rung) -> String {
        let mut net = Net::default();
        let mut power = Source::Rail;
        if !rung.or_branches.is_empty() {
            power = self.group(&mut net, &rung.or_branches, power);
        }
        self.series(&mut net, &rung.elements, power);
        if !elements(rung).iter().any(|e| acts(e)) {
            self.error("the network has no output, so TIA Portal does not compile it");
        }
        net.write(self.target.version)
    }

    // -- blocks ------------------------------------------------------------

    fn code_block(&mut self, unit: &Unit) -> Block {
        let mut id = 1;
        let culture = self.target.culture.clone();
        let metadata = &unit.program.metadata;
        let mut units = String::new();
        let mut add = |id: &mut u32, language: &str, source: &str, comment: &str| {
            let (title, comment) = title_and_comment(comment);
            let own = *id;
            *id += 1;
            let texts = text_items(id, "Comment", &culture, &comment)
                + &text_items(id, "Title", &culture, &title);
            units.push_str(&format!(
                "<SW.Blocks.CompileUnit ID=\"{own:X}\" CompositionName=\"CompileUnits\">\
                 <AttributeList><NetworkSource>{source}</NetworkSource>\
                 <ProgrammingLanguage>{language}</ProgrammingLanguage></AttributeList>\
                 <ObjectList>{texts}</ObjectList></SW.Blocks.CompileUnit>"
            ));
        };
        let block_comment = text_items(&mut id, "Comment", &culture, &unit.description);
        let block_title = text_items(&mut id, "Title", &culture, "");
        let mut calls: Vec<&String> = unit.calls.iter().collect();
        for (i, rung) in unit.program.rungs.iter().enumerate() {
            self.at = place(unit, i);
            calls.retain(|callee| {
                let here = metadata.get(&format!("{}{callee}", keys::CALL_AT)) == Some(&rung.id);
                if here {
                    let call = self.call(callee);
                    add(&mut id, "LAD", &call, "");
                }
                !here
            });
            let kept = metadata.get(&format!("{}{}", keys::NETWORK, rung.id));
            // Once the user has drawn something in its place, that counts.
            let empty = rung.elements.is_empty() && rung.or_branches.is_empty();
            if let Some(kept) = kept.filter(|_| empty) {
                let (language, source) = kept.split_once('\n').unwrap_or(("LAD", kept));
                add(&mut id, language, source, &rung.comment);
            } else if !rung.enabled {
                self.warn("the network is switched off, so it is not transferred");
            } else {
                let source = self.network(rung);
                add(&mut id, "LAD", &source, &rung.comment);
            }
        }
        self.at = unit.name.clone();
        for callee in calls {
            let call = self.call(callee);
            add(&mut id, "LAD", &call, "");
        }
        let main = unit.kind == UnitKind::Main;
        let (element, kind, second) = match main {
            true => (
                "SW.Blocks.OB",
                BlockKind::Ob,
                "<SecondaryType>ProgramCycle</SecondaryType>",
            ),
            false => ("SW.Blocks.FC", BlockKind::Fc, ""),
        };
        let interface = metadata.get(keys::INTERFACE).cloned().unwrap_or_else(|| {
            let sections = match main {
                true => {
                    "<Section Name=\"Input\"><Member Name=\"Initial_Call\" Datatype=\"Bool\" \
                     Informative=\"true\" /><Member Name=\"Remanence\" Datatype=\"Bool\" \
                     Informative=\"true\" /></Section><Section Name=\"Temp\" />\
                     <Section Name=\"Constant\" />"
                }
                false => {
                    "<Section Name=\"Input\" /><Section Name=\"Output\" /><Section Name=\"InOut\" />\
                     <Section Name=\"Temp\" /><Section Name=\"Constant\" /><Section Name=\"Return\">\
                     <Member Name=\"Ret_Val\" Datatype=\"Void\" /></Section>"
                }
            };
            format!("{SECTIONS}{sections}</Sections>")
        });
        let number = match (main, metadata.get(keys::NUMBER)) {
            (true, _) => "<Number>1</Number>".to_string(),
            (false, Some(n))
                if n.parse()
                    .is_ok_and(|n| self.target.is_free("FC", n, &unit.name)) =>
            {
                format!(
                    "<AutoNumber>false</AutoNumber><Number>{}</Number>",
                    escape(n)
                )
            }
            (false, _) => "<AutoNumber>true</AutoNumber>".to_string(),
        };
        // The order of the attributes is alphabetical, as TIA Portal writes them.
        let (auto, number) = match number.split_once("<Number>") {
            Some((auto, rest)) => (auto.to_string(), format!("<Number>{rest}")),
            None => (number, String::new()),
        };
        let xml = self.document(&format!(
            "<{element} ID=\"0\"><AttributeList>{auto}<Interface>{interface}</Interface>\
             <MemoryLayout>Optimized</MemoryLayout>{}{number}\
             <ProgrammingLanguage>LAD</ProgrammingLanguage>{second}\
             <SetENOAutomatically>false</SetENOAutomatically></AttributeList><ObjectList>\
             {block_comment}{units}{block_title}</ObjectList></{element}>",
            self.name(&unit.name)
        ));
        Block {
            name: unit.name.clone(),
            kind,
            group: metadata.get(keys::GROUP).cloned().unwrap_or_default(),
            xml,
        }
    }

    fn call(&mut self, id: &str) -> String {
        let Some(callee) = self.project.programs.iter().find(|u| u.id == id) else {
            self.error(format!("the called program {id} does not exist"));
            return String::new();
        };
        let schema = if self.target.version >= 19 { 5 } else { 4 };
        format!(
            "<FlgNet xmlns=\"http://www.siemens.com/automation/Openness/SW/NetworkSource/FlgNet/v{schema}\">\
             <Parts><Call UId=\"21\"><CallInfo Name=\"{}\" BlockType=\"FC\" /></Call></Parts>\
             <Wires><Wire UId=\"22\"><Powerrail /><NameCon UId=\"21\" Name=\"en\" /></Wire></Wires></FlgNet>",
            escape(&callee.name)
        )
    }

    // -- data --------------------------------------------------------------

    fn start_value(&self, key: Key, data_type: DataType) -> Option<String> {
        let seed = self
            .project
            .seeds
            .iter()
            .find(|s| (s.area, s.index) == key)?;
        Some(match data_type {
            DataType::Bool => (if seed.value != 0 { "TRUE" } else { "FALSE" }).to_string(),
            DataType::Word => format!("16#{:X}", seed.value),
            // The bits stay; only the sign of the text follows the type.
            DataType::Int => (seed.value as i16).to_string(),
            DataType::UInt | DataType::DInt => seed.value.to_string(),
        })
    }

    fn member(&self, name: &str, key: Key, data_type: DataType, tag: Option<&PlcSymbol>) -> Node {
        let var = Var {
            r#type: type_name(data_type).into(),
            start: self.start_value(key, data_type).unwrap_or_default(),
            comment: tag.map(|t| t.comment.clone()).unwrap_or_default(),
            siemens: tag.and_then(|t| t.siemens.clone()),
        };
        self.declared(name, &var)
    }

    fn declared(&self, name: &str, var: &Var) -> Node {
        let more = var.siemens.clone().unwrap_or_default();
        let mut member = Node {
            name: "Member".into(),
            attrs: vec![
                ("Name".into(), name.into()),
                ("Datatype".into(), var.r#type.clone()),
            ],
            ..Node::default()
        };
        let kind = var.r#type.to_uppercase();
        if more.retain {
            member.attrs.push(("Remanence".into(), "Retain".into()));
        } else if kind == "IEC_COUNTER" || kind.starts_with("CT") {
            // TIA Portal makes counters retentive when nothing is said.
            member.attrs.push(("Remanence".into(), "NonRetain".into()));
        }
        let access = access_attributes(&more);
        if !access.is_empty() {
            member.children.push(Node {
                name: "AttributeList".into(),
                children: access,
                ..Node::default()
            });
        }
        if !var.comment.is_empty() {
            member.children.push(self.comment(&var.comment));
        }
        if !var.start.is_empty() {
            member.children.push(leaf("StartValue", &var.start));
        }
        member
    }

    fn comment(&self, text: &str) -> Node {
        let mut text = leaf("MultiLanguageText", text);
        text.attrs
            .push(("Lang".into(), self.target.culture.clone()));
        Node {
            name: "Comment".into(),
            children: vec![text],
            ..Node::default()
        }
    }

    /// The data block of TIA Portal with what has changed here. What the editor does not
    /// know stays as it came.
    fn patched(&self, old: &str, items: Vec<Item>) -> Result<String, String> {
        let mut block = xml::parse(old)?;
        let listed = block.attr(SKIPPED).is_some();
        block.attrs.retain(|(k, _)| k != SKIPPED);
        let missing = || "the data block from TIA Portal has no members".to_string();
        let mut section = &mut block;
        for name in ["AttributeList", "Interface", "Sections", "Section"] {
            let mut children = section.children.iter_mut();
            section = children.find(|n| n.name == name).ok_or_else(missing)?;
        }
        let mut known = BTreeSet::new();
        for item in items {
            let path: Vec<&str> = item.path.iter().map(String::as_str).collect();
            known.insert(path.join(".").to_lowercase());
            match find_member(&mut section.children, &path) {
                Some(there) => update_member(there, item.node, &item.comment),
                None => insert(&mut section.children, &path, item.node),
            }
        }
        drop_members(&mut section.children, "", &known, listed);
        retain_whole(&mut section.children, listed.then_some(&known));
        Ok(block.write())
    }

    fn db_group(&self, name: &str) -> String {
        self.db_groups.get(name).cloned().unwrap_or_default()
    }

    /// The two elements about the number of a data block, before and after its name.
    fn db_number(&self, name: &str) -> (&'static str, String) {
        let known = self.db_numbers.get(name).and_then(|n| n.parse().ok());
        let number = known.or((name == DATA_BLOCK).then_some(1));
        match number.filter(|n| self.target.is_free("DB", *n, name)) {
            Some(n) => (
                "<AutoNumber>false</AutoNumber>",
                format!("<Number>{n}</Number>"),
            ),
            None => ("<AutoNumber>true</AutoNumber>", String::new()),
        }
    }

    fn data_block(&self, name: &str, members: &[Node], optimized: bool) -> Block {
        let members: String = members.iter().map(Node::write).collect();
        let layout = if optimized { "Optimized" } else { "Standard" };
        let number = self.db_number(name);
        Block {
            name: name.to_string(),
            kind: BlockKind::Db,
            group: self.db_group(name),
            xml: self.document(&format!(
                "<SW.Blocks.GlobalDB ID=\"0\"><AttributeList>{}<Interface>{SECTIONS}\
                 <Section Name=\"Static\">{members}</Section></Sections></Interface>\
                 <MemoryLayout>{layout}</MemoryLayout>{}{}\
                 <ProgrammingLanguage>DB</ProgrammingLanguage></AttributeList></SW.Blocks.GlobalDB>",
                number.0,
                self.name(name),
                number.1
            )),
        }
    }

    fn data_blocks(&mut self) -> Vec<Block> {
        let project = self.project;
        let mut blocks = Vec::new();
        let kept = metadata_of(project, keys::DATA_BLOCK);
        // Tags such as `Motor.Speed` are members of the block `Motor`.
        let mut named: BTreeMap<&str, Vec<Item>> = BTreeMap::new();
        for tag in &project.tags {
            let Some((block, member)) = tag.name.split_once('.') else {
                continue;
            };
            self.at = block.to_string();
            if matches!(
                tag.area,
                MemArea::Discrete | MemArea::Coil | MemArea::InputReg
            ) {
                self.error(format!(
                    "{}: an input or output cannot be in a data block",
                    tag.name
                ));
            }
            let path: Vec<String> = member.split('.').map(String::from).collect();
            let leaf = path.last().map_or("", String::as_str);
            let item = Item {
                node: self.member(leaf, (tag.area, tag.index), tag.data_type, Some(tag)),
                comment: tag.comment.clone(),
                path,
            };
            named.entry(block).or_default().push(item);
        }
        let vars = vars_of(project);
        for name in metadata_of(project, keys::VAR).keys() {
            if !vars.contains_key(name) {
                self.at = name.clone();
                self.error("the declaration of this member cannot be read");
            }
        }
        for (name, var) in &vars {
            let Some((block, member)) = name.split_once('.') else {
                continue;
            };
            let path: Vec<String> = member.split('.').map(String::from).collect();
            let leaf = path.last().map_or("", String::as_str);
            let item = Item {
                node: self.declared(leaf, var),
                comment: var.comment.clone(),
                path,
            };
            named.entry(block).or_default().push(item);
        }
        let orders = metadata_of(project, keys::ORDER);
        for (block, items) in &mut named {
            let order: Vec<String> = orders
                .get(*block)
                .map(|o| o.lines().map(str::to_lowercase).collect())
                .unwrap_or_default();
            items.sort_by_cached_key(|item| {
                let path = item.path.join(".").to_lowercase();
                order.iter().position(|o| *o == path).unwrap_or(order.len())
            });
        }
        // Behind the registers, unless the block of this name is one of the user.
        let addressed = |t: &PlcSymbol| t.name.split_once('.').is_some_and(|n| n.0 == DATA_BLOCK);
        let behind = match kept.contains_key(DATA_BLOCK) || project.tags.iter().any(addressed) {
            true => Vec::new(),
            false => named.remove(DATA_BLOCK).unwrap_or_default(),
        };
        let numbered = self.db_numbers.clone();
        let own_block = |name: &&String| {
            let instance = self.instances.keys().any(|k| self.instance(*k) == **name);
            !instance && *name != DATA_BLOCK && *name != EDGE_BLOCK
        };
        // Also blocks without any member yet.
        for name in kept.keys().chain(numbered.keys().filter(own_block)) {
            named.entry(name).or_default();
        }
        for (name, items) in named {
            self.at = name.to_string();
            if let Some(old) = kept.get(name) {
                match self.patched(old, items) {
                    Ok(xml) => blocks.push(Block {
                        name: name.to_string(),
                        kind: BlockKind::Db,
                        group: self.db_group(name),
                        xml: self.document(&xml),
                    }),
                    Err(e) => self.error(e),
                }
                continue;
            }
            let mut members = Vec::new();
            for item in items {
                let path: Vec<&str> = item.path.iter().map(String::as_str).collect();
                insert(&mut members, &path, item.node);
            }
            retain_whole(&mut members, None);
            blocks.push(self.data_block(name, &members, true));
        }
        // The registers without a block of their own keep their offsets.
        let own = |t: &PlcSymbol| t.area == MemArea::Holding && !t.name.contains('.');
        let free = |tags: &HashMap<Key, &PlcSymbol>, i: u16| {
            tags.get(&(MemArea::Holding, i)).is_none_or(|t| own(t))
        };
        let registers = project
            .tags
            .iter()
            .filter(|t| own(t))
            .map(|t| t.index)
            .chain(
                self.used
                    .keys()
                    .filter(|(area, i)| *area == MemArea::Holding && free(&self.tags, *i))
                    .map(|(_, i)| *i),
            )
            .filter(|i| instance_of(&Address::holding(*i)).is_none());
        let count = registers.max().map_or(0, |last| last + 1);
        if count > 0 || !behind.is_empty() {
            // Without optimized access the whole block is retentive or none of it.
            let retain = project
                .tags
                .iter()
                .any(|t| own(t) && t.siemens.as_ref().is_some_and(|s| s.retain))
                || behind
                    .iter()
                    .any(|i| i.node.attr("Remanence") == Some("Retain"));
            let members: Vec<Node> = (0..count)
                .map(|i| {
                    let key = (MemArea::Holding, i);
                    let tag = self.tags.get(&key).copied().filter(|t| own(t));
                    match tag {
                        Some(tag) => self.member(&tag.name, key, tag.data_type, Some(tag)),
                        None => self.member(&register_name(i), key, DataType::Int, None),
                    }
                })
                .chain(behind.into_iter().map(|item| item.node))
                .map(|mut member| {
                    member.attrs.retain(|(name, _)| name != "Remanence");
                    if retain {
                        let all = ("Remanence".to_string(), "Retain".to_string());
                        member.attrs.push(all);
                    }
                    member
                })
                .collect();
            blocks.push(self.data_block(DATA_BLOCK, &members, false));
            if !self.target.is_free("DB", 1, DATA_BLOCK) {
                self.at = DATA_BLOCK.into();
                self.warn(
                    "DB1 is another block in TIA Portal, so this one gets a different number",
                );
            }
        }
        if self.edges > 0 {
            let members: Vec<Node> = (1..=self.edges)
                .map(|i| {
                    let nowhere = (MemArea::Constant, 0);
                    self.member(&format!("E{i}"), nowhere, DataType::Bool, None)
                })
                .collect();
            blocks.push(self.data_block(EDGE_BLOCK, &members, true));
        }
        for key in self.instances.keys() {
            let name = self.instance(*key);
            let library = if key.0 { "IEC_TIMER" } else { "IEC_COUNTER" };
            let number = self.db_number(&name);
            blocks.push(Block {
                group: self.db_group(&name),
                xml: self.document(&format!(
                    "<SW.Blocks.InstanceDB ID=\"0\"><AttributeList>{}\
                     <InstanceOfName>{library}</InstanceOfName><MemoryLayout>Optimized</MemoryLayout>\
                     {}{}<OfSystemLibElement>{library}</OfSystemLibElement>\
                     <OfSystemLibVersion>1.0</OfSystemLibVersion>\
                     <ProgrammingLanguage>DB</ProgrammingLanguage></AttributeList>\
                     </SW.Blocks.InstanceDB>",
                    number.0,
                    self.name(&name),
                    number.1
                )),
                name,
                kind: BlockKind::Instance,
            });
        }
        self.at = "tags".into();
        let lost = |s: &&super::model::StartValue| {
            // An input gets its value from outside, here as well as there.
            !matches!(s.area, MemArea::Holding | MemArea::Discrete) && s.value != 0
        };
        for seed in project.seeds.iter().filter(lost) {
            let key = (seed.area, seed.index);
            if self.tags.get(&key).is_some_and(|t| t.name.contains('.')) {
                continue;
            }
            let a = Address {
                area: seed.area,
                index: seed.index,
                bit: None,
            };
            self.warn(format!(
                "{} starts with {} here, but in a PLC of Siemens with 0: only data blocks have \
                 start values",
                format_siemens(&a),
                seed.value
            ));
        }
        blocks
    }

    /// The PLC tags: those of the user, and one for each address without a tag.
    fn tag_list(&mut self) -> Vec<TagOut> {
        self.at = "tags".into();
        let mut list = Vec::new();
        for tag in &self.project.tags {
            if tag.area == MemArea::Holding
                || tag.name.contains('.')
                || tag.area == MemArea::Constant
            {
                continue;
            }
            let more = tag.siemens.clone().unwrap_or_default();
            list.push(TagOut {
                name: tag.name.clone(),
                r#type: type_name(tag.data_type),
                address: format_siemens(&Address {
                    area: tag.area,
                    index: tag.index,
                    bit: None,
                }),
                comment: tag.comment.clone(),
                accessible: more.accessible,
                writable: more.writable,
                visible: more.visible,
                table: more.table,
            });
        }
        for &(area, index) in self.used.keys() {
            if area == MemArea::Holding || self.tags.contains_key(&(area, index)) {
                continue;
            }
            let a = Address {
                area,
                index,
                bit: None,
            };
            list.push(TagOut {
                name: automatic_name(&a),
                r#type: if is_bit(area) { "Bool" } else { "Int" },
                address: format_siemens(&a),
                comment: String::new(),
                accessible: true,
                writable: true,
                visible: true,
                table: String::new(),
            });
        }
        list
    }

    // -- checks of the whole -------------------------------------------------

    fn check_names(&mut self, blocks: &[Block], tags: &[TagOut]) {
        self.at = "names".into();
        let mut seen = BTreeSet::new();
        let names = blocks
            .iter()
            .map(|b| &b.name)
            .chain(tags.iter().map(|t| &t.name));
        let names: Vec<String> = names.cloned().collect();
        for name in names {
            // TIA Portal does not tell capital letters from small ones.
            if !seen.insert(name.to_lowercase()) {
                self.error(format!(
                    "the name {name} is used twice; TIA Portal needs different ones"
                ));
            }
            if name.trim().is_empty() || name.contains('"') || name.chars().count() > 125 {
                self.error(format!("TIA Portal does not take the name `{name}`"));
            }
        }
        for tag in tags.iter().filter(|t| t.r#type == "DInt") {
            self.error(format!(
                "{}: this editor has no 32-bit memory; use Int",
                tag.name
            ));
        }
    }

    /// Bits and words are apart here, but share their bytes in a PLC of Siemens.
    fn check_overlaps(&mut self) {
        self.at = "memory".into();
        let used: Vec<Key> = self.used.keys().copied().collect();
        for &(area, index) in &used {
            let in_block = self
                .tags
                .get(&(area, index))
                .is_some_and(|t| t.name.contains('.'));
            if !is_bit(area) || in_block {
                continue;
            }
            let bit = Address {
                area,
                index,
                bit: None,
            };
            let text = format_siemens(&bit);
            let word = index / 16;
            let word = match area {
                MemArea::Discrete => (MemArea::InputReg, word),
                MemArea::Coil => (MemArea::MemoryWord, crate::plc::siemens::QW_BASE + word),
                _ => (MemArea::MemoryWord, word),
            };
            if used.contains(&word) {
                let word = Address {
                    area: word.0,
                    index: word.1,
                    bit: None,
                };
                self.warn(format!(
                    "{text} is a part of {}: in the PLC writing one changes the other, but not in \
                     the simulator",
                    format_siemens(&word)
                ));
            }
        }
    }
}

fn source_type(name: &str) -> String {
    format!("<TemplateValue Name=\"SrcType\" Type=\"Type\">{name}</TemplateValue>")
}

fn place(unit: &Unit, network: usize) -> String {
    format!("{}, network {}", unit.name, network + 1)
}

fn acts(e: &LadderElement) -> bool {
    use LadderElement as E;
    !matches!(
        e,
        E::ContactNo { .. }
            | E::ContactNc { .. }
            | E::ContactRising { .. }
            | E::ContactFalling { .. }
            | E::Compare { .. }
            | E::Wire { .. }
            | E::ParallelGroup { .. }
    )
}

/// Puts a member into the structures that its path names.
fn insert(members: &mut Vec<Node>, path: &[&str], member: Node) {
    let (first, rest) = match path {
        [first, rest @ ..] if !rest.is_empty() => (first, rest),
        _ => return members.push(member),
    };
    let at = members.iter().position(|m| m.attr("Name") == Some(first));
    let at = at.unwrap_or_else(|| {
        members.push(Node {
            name: "Member".into(),
            attrs: vec![
                ("Name".into(), first.to_string()),
                ("Datatype".into(), "Struct".into()),
            ],
            ..Node::default()
        });
        members.len() - 1
    });
    if let Some(parent) = members.get_mut(at) {
        insert(&mut parent.children, rest, member);
    }
}

fn leaf(name: &str, text: &str) -> Node {
    Node {
        name: name.into(),
        text: text.into(),
        ..Node::default()
    }
}

/// What differs from the usual: accessible, writable and visible, but no setpoint.
fn access_attributes(tag: &SiemensTag) -> Vec<Node> {
    let usual = SiemensTag::default();
    [
        ("ExternalAccessible", tag.accessible, usual.accessible),
        ("ExternalVisible", tag.visible, usual.visible),
        ("ExternalWritable", tag.writable, usual.writable),
        ("SetPoint", tag.setpoint, usual.setpoint),
    ]
    .into_iter()
    .filter(|(_, value, usual)| value != usual)
    .map(|(name, value, _)| {
        let mut node = leaf("BooleanAttribute", if value { "true" } else { "false" });
        node.attrs = vec![
            ("Name".into(), name.into()),
            ("SystemDefined".into(), "true".into()),
        ];
        node
    })
    .collect()
}

fn is_member(node: &Node, name: &str) -> bool {
    let own = node.attr("Name").unwrap_or_default();
    node.name == "Member" && own.eq_ignore_ascii_case(name)
}

fn find_member<'a>(members: &'a mut [Node], path: &[&str]) -> Option<&'a mut Node> {
    let (first, rest) = path.split_first()?;
    let found = members.iter_mut().find(|m| is_member(m, first))?;
    match rest {
        [] => Some(found),
        rest => find_member(&mut found.children, rest),
    }
}

/// Takes type, retain, access, comment and start value of `new` over.
fn update_member(there: &mut Node, new: Node, comment: &str) {
    const ACCESS: [&str; 4] = [
        "ExternalAccessible",
        "ExternalVisible",
        "ExternalWritable",
        "SetPoint",
    ];
    if there.attr("Datatype") != new.attr("Datatype") {
        // The parts of the old type, for example the elements of an array.
        there
            .children
            .retain(|c| ["AttributeList", "Comment"].contains(&c.name.as_str()));
        there.attrs.retain(|(k, _)| k != "Version");
    }
    there
        .attrs
        .retain(|(k, _)| k != "Datatype" && k != "Remanence");
    there
        .attrs
        .extend(new.attrs.into_iter().filter(|(k, _)| k != "Name"));
    let mut attributes = Vec::new();
    for child in &mut there.children {
        if child.name == "AttributeList" {
            child
                .children
                .retain(|a| !a.attr("Name").is_some_and(|n| ACCESS.contains(&n)));
            attributes.append(&mut child.children);
        }
    }
    there.children.retain(|c| {
        c.name != "AttributeList"
            && c.name != "StartValue"
            && (c.name != "Comment" || comment.trim().is_empty())
    });
    let mut rest = Vec::new();
    for child in new.children {
        match child.name.as_str() {
            "AttributeList" => attributes.extend(child.children),
            _ => rest.push(child),
        }
    }
    if !attributes.is_empty() {
        let list = Node {
            name: "AttributeList".into(),
            children: attributes,
            ..Node::default()
        };
        there.children.insert(0, list);
    }
    there.children.extend(rest);
    there.children.sort_by_key(|c| match c.name.as_str() {
        "AttributeList" => 0,
        "Comment" => 1,
        "StartValue" => 2,
        _ => 3,
    });
}

/// TIA Portal has Retain on a whole structure and not on its members. `known` lists the
/// members that carry their own; a structure without any of them stays as it is.
fn retain_whole(members: &mut [Node], known: Option<&BTreeSet<String>>) {
    fn take(node: &mut Node) -> bool {
        let mut any = false;
        for child in node.children.iter_mut().filter(|c| c.name == "Member") {
            any |= child.attr("Remanence") == Some("Retain");
            child.attrs.retain(|(k, _)| k != "Remanence");
            any |= take(child);
        }
        any
    }
    for member in members {
        if member.name != "Member" || member.attr("Datatype") != Some("Struct") {
            continue;
        }
        let start = format!("{}.", member.attr("Name").unwrap_or_default()).to_lowercase();
        let decided = known.is_some_and(|k| k.iter().any(|path| path.starts_with(&start)));
        let was = !decided && member.attr("Remanence") == Some("Retain");
        member.attrs.retain(|(k, _)| k != "Remanence");
        if take(member) || was {
            member.attrs.push(("Remanence".into(), "Retain".into()));
        }
    }
}

/// Removes the members that the user has deleted here. One that the editor never had, as
/// `SKIPPED` tells, or of a type that it does not know, stays.
fn drop_members(members: &mut Vec<Node>, path: &str, known: &BTreeSet<String>, listed: bool) {
    members.retain_mut(|m| {
        if m.name != "Member" {
            return true;
        }
        let name = m.attr("Name").unwrap_or_default().to_lowercase();
        let path = match path {
            "" => name,
            path => format!("{path}.{name}"),
        };
        let skipped = m.attr(SKIPPED).is_some();
        m.attrs.retain(|(k, _)| k != SKIPPED);
        if m.attr("Datatype") == Some("Struct") {
            drop_members(&mut m.children, &path, known, listed);
            return true;
        }
        let kind = m.attr("Datatype").unwrap_or_default();
        skipped
            || known.contains(&path)
            // Projects from before the editor listed them have no mark.
            || !listed && super::import::data_type(kind).is_none()
    });
}
