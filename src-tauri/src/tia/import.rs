//! SimaticML from TIA Portal as a project of the editor.
//!
//! A network that the editor cannot show with the same meaning is kept as XML and
//! reported. It stays switched off here and goes back to TIA Portal unchanged.

use super::export::{automatic_name, instance_name, register_name};
use super::model::{keys, Findings, Level, Project, StartValue, Unit, UnitKind, Var};
use super::model::{DATA_BLOCK, EDGE_BLOCK, SKIPPED};
use super::xml::{self, Node};
use crate::plc::compiler::{Address, CmpOp, LadderElement, LadderProgram, MathOp, MemArea, Rung};
use crate::plc::memory::{COUNTER_HR_BASE, TIMER_HR_BASE};
use crate::plc::siemens::{format_siemens, parse_siemens};
use crate::plc::symbols::{DataType, PlcSymbol, SiemensTag};
use std::collections::{BTreeMap, BTreeSet, HashMap, HashSet};

/// Members of data blocks get addresses from here on: bits in M, words in the
/// data registers. What the user writes by hand starts at 0.
pub const FIRST_BIT: u16 = 2048;
pub const LAST_BIT: u16 = 4095;
pub const FIRST_WORD: u16 = 1024;
pub const LAST_WORD: u16 = 2047;

/// The project, and what did not come along.
#[derive(Debug, Default)]
pub struct Imported {
    pub project: Project,
    pub findings: Findings,
    /// Networks that the editor shows, and those that it only keeps.
    pub networks: usize,
    pub kept: usize,
    /// TIA Portal has blocks that it hands out only after a compilation.
    pub uncompiled: bool,
    /// XML of the global data blocks, by their names in small letters.
    pub data_blocks: HashMap<String, String>,
}

struct Importer {
    out: Imported,
    /// Address of a name in small letters: a tag, or `block.member`.
    names: HashMap<String, Address>,
    /// Name of an instance DB in small letters, `true` for a timer, its number.
    instances: HashMap<String, (bool, u16)>,
    next_bit: u16,
    next_word: u16,
    main: BTreeMap<String, String>,
}

/// What the documents do not tell: where things are in the project tree.
#[derive(Debug, Default)]
pub struct Tree {
    /// All folders of the program blocks.
    pub groups: Vec<String>,
    /// Folder of each block, by its name.
    pub blocks: BTreeMap<String, String>,
    /// Name of the default tag table, which depends on the language.
    pub default_table: String,
}

/// `name` is the CPU; `files` are the documents that TIA Portal has exported.
pub fn import(name: &str, files: &[(String, String)], tree: &Tree) -> Imported {
    let mut importer = Importer {
        out: Imported::default(),
        names: HashMap::new(),
        instances: HashMap::new(),
        next_bit: FIRST_BIT,
        next_word: FIRST_WORD,
        main: BTreeMap::new(),
    };
    let mut objects = Vec::new();
    for (file, text) in files {
        match xml::parse(text) {
            Ok(document) => {
                let object = document
                    .children
                    .into_iter()
                    .find(|n| n.name.starts_with("SW."));
                objects.extend(object);
            }
            Err(e) => importer.report(Level::Warning, file, format!("cannot be read: {e}")),
        }
    }
    for table in objects.iter().filter(|o| o.name == "SW.Tags.PlcTagTable") {
        importer.tag_table(table, tree);
    }
    // The standard names first, so that they keep their numbers.
    let mut instances: Vec<&Node> = objects
        .iter()
        .filter(|o| o.name == "SW.Blocks.InstanceDB")
        .collect();
    instances.sort_by_key(|o| standard_number(o.property("Name")).is_none());
    for block in instances {
        importer.instance_block(block);
    }
    for block in objects.iter().filter(|o| o.name == "SW.Blocks.GlobalDB") {
        importer.data_block(block);
    }
    for (name, group) in &tree.blocks {
        let is_db =
            |o: &&Node| o.property("Name") == name && o.name.ends_with("DB") && !group.is_empty();
        if objects.iter().any(|o| is_db(&o)) {
            let key = format!("{}{name}", keys::DB_GROUP);
            importer.main.insert(key, group.clone());
        }
    }
    if !tree.groups.is_empty() {
        let groups = tree.groups.join("\n");
        importer.main.insert(keys::GROUPS.into(), groups);
    }
    importer.code(&objects, tree);
    for object in &objects {
        let known = [
            "SW.Tags.PlcTagTable",
            "SW.Blocks.InstanceDB",
            "SW.Blocks.GlobalDB",
            "SW.Blocks.OB",
            "SW.Blocks.FC",
        ];
        if !known.contains(&object.name.as_str()) {
            let kind = object
                .name
                .rsplit('.')
                .next()
                .unwrap_or_default()
                .to_string();
            importer.stays(object.property("Name"), &kind);
        }
    }
    importer.out.project.name = name.to_string();
    importer.out
}

/// 3 for `IEC_Timer_3_DB`.
fn standard_number(name: &str) -> Option<(bool, u16)> {
    let (timer, rest) = match name.strip_prefix("IEC_Timer_") {
        Some(rest) => (true, rest),
        None => (false, name.strip_prefix("IEC_Counter_")?),
    };
    let number = rest
        .strip_suffix("_DB")?
        .parse()
        .ok()
        .filter(|n| *n < 256)?;
    (instance_name(timer, number) == name).then_some((timer, number))
}

/// The text of a comment in the first language that has one.
fn comment_of(object: &Node, composition: &str) -> String {
    let lists = object.all("ObjectList").flat_map(|l| &l.children);
    let texts = lists.filter(|n| n.attr("CompositionName") == Some(composition));
    texts
        .flat_map(|t| t.all("ObjectList"))
        .flat_map(|l| &l.children)
        .map(|item| item.property("Text"))
        .find(|text| !text.is_empty())
        .unwrap_or_default()
        .to_string()
}

pub fn data_type(name: &str) -> Option<DataType> {
    Some(match name.trim_matches('"').to_lowercase().as_str() {
        "bool" => DataType::Bool,
        "word" => DataType::Word,
        "int" => DataType::Int,
        "uint" => DataType::UInt,
        _ => return None,
    })
}

/// A whole number that fits the type, as the 16 bits that the simulator keeps.
fn bits_of(text: &str, data_type: DataType) -> Option<u16> {
    let text = text.trim().to_lowercase().replace('_', "");
    let text = text
        .rsplit_once('#')
        .map_or((None, text.as_str()), |(kind, rest)| {
            (Some(kind.rsplit('#').next().unwrap_or(kind)), rest)
        });
    match (data_type, text) {
        (DataType::Bool, (_, "true" | "1")) => Some(1),
        (DataType::Bool, (_, "false" | "0")) => Some(0),
        (DataType::Bool, _) => None,
        (_, (Some("16"), hex)) => u16::from_str_radix(hex, 16).ok(),
        (_, (Some("2"), bits)) => u16::from_str_radix(bits, 2).ok(),
        (_, (Some("8" | "real" | "lreal"), _)) => None,
        (DataType::Int, (_, number)) => number.parse::<i16>().ok().map(|n| n as u16),
        (_, (_, number)) => number.parse().ok(),
    }
}

/// Milliseconds of `T#1m30s500ms`.
fn milliseconds(text: &str) -> Option<u32> {
    let text = text.trim().to_lowercase().replace('_', "");
    let text = text
        .strip_prefix("t#")
        .or_else(|| text.strip_prefix("time#"))?;
    let (mut total, mut number) = (0u64, String::new());
    let mut rest = text;
    while let Some(c) = rest.chars().next() {
        if c.is_ascii_digit() {
            number.push(c);
            rest = rest.get(1..)?;
            continue;
        }
        let (unit, factor) = [
            ("ms", 1),
            ("d", 86_400_000),
            ("h", 3_600_000),
            ("m", 60_000),
            ("s", 1000),
        ]
        .into_iter()
        .find(|(unit, _)| rest.starts_with(unit))?;
        total = number
            .parse::<u64>()
            .ok()?
            .checked_mul(factor)?
            .checked_add(total)?;
        number.clear();
        rest = rest.get(unit.len()..)?;
    }
    let total = u32::try_from(total).ok()?;
    (number.is_empty() && total > 0).then_some(total)
}

impl Importer {
    fn report(&mut self, level: Level, at: &str, message: impl Into<String>) {
        self.out.findings.add(level, at, message);
    }

    fn stays(&mut self, name: &str, kind: &str) {
        self.report(
            Level::Warning,
            name,
            format!("{kind} is not supported by the editor; it stays in TIA Portal as it is"),
        );
    }

    fn symbol(
        &mut self,
        name: &str,
        a: Address,
        data_type: DataType,
        comment: String,
        more: SiemensTag,
    ) {
        let member = name.contains('.');
        let tags = &mut self.out.project.tags;
        tags.push(PlcSymbol {
            id: format!("tia_{}", tags.len() + 1),
            name: name.to_string(),
            area: a.area,
            index: a.index,
            data_type,
            comment,
            // A member has no address of its own in a PLC of Siemens.
            address_display: match member {
                true => name.to_string(),
                false => format_siemens(&a),
            },
            siemens: (more != SiemensTag::default()).then_some(more),
        });
    }

    // -- tags and data -------------------------------------------------------

    fn tag_table(&mut self, table: &Node, tree: &Tree) {
        let own = table.property("Name");
        let own = if own == tree.default_table { "" } else { own };
        let objects = table.all("ObjectList").flat_map(|l| &l.children);
        for tag in objects.filter(|o| o.name == "SW.Tags.PlcTag") {
            let name = tag.property("Name").to_string();
            let (kind, at) = (tag.property("DataTypeName"), tag.property("LogicalAddress"));
            let address = parse_siemens(at).filter(|a| a.bit.is_none());
            let (Some(data_type), Some(address)) = (data_type(kind), address) else {
                let message = format!("the tag {at} of the type {kind} is not supported");
                self.report(Level::Info, &name, message);
                continue;
            };
            self.names.insert(name.to_lowercase(), address.clone());
            if name != automatic_name(&address) {
                // Left out means yes.
                let is = |key: &str| tag.property(key) != "false";
                let more = SiemensTag {
                    accessible: is("ExternalAccessible"),
                    writable: is("ExternalWritable"),
                    visible: is("ExternalVisible"),
                    table: own.to_string(),
                    ..SiemensTag::default()
                };
                self.symbol(&name, address, data_type, comment_of(tag, "Comment"), more);
            }
        }
    }

    fn instance_block(&mut self, block: &Node) {
        let name = block.property("Name").to_string();
        let of = format!(
            "{} {}",
            block.property("InstanceOfName"),
            block.property("OfSystemLibElement")
        )
        .to_uppercase();
        let timer = ["TIMER", "TON", "TOF"].iter().any(|t| of.contains(t));
        if !timer && !["COUNTER", "CTU", "CTD"].iter().any(|t| of.contains(t)) {
            return self.stays(&name, "InstanceDB");
        }
        let taken = |n: u16, all: &HashMap<String, (bool, u16)>| {
            all.values().any(|used| *used == (timer, n))
        };
        let own =
            standard_number(&name).filter(|(t, n)| *t == timer && !taken(*n, &self.instances));
        let free = || (0..256).find(|n| !taken(*n, &self.instances));
        let Some(number) = own.map(|(_, n)| n).or_else(free) else {
            return self.report(Level::Warning, &name, "more than 256 timers or counters");
        };
        if own.is_none() {
            let prefix = if timer { keys::TIMER } else { keys::COUNTER };
            self.main.insert(format!("{prefix}{number}"), name.clone());
        }
        self.db_number(block);
        self.instances.insert(name.to_lowercase(), (timer, number));
    }

    fn data_block(&mut self, block: &Node) {
        let name = block.property("Name").to_string();
        self.db_number(block);
        let blocks = &mut self.out.data_blocks;
        blocks.insert(name.to_lowercase(), block.write());
        if name == EDGE_BLOCK {
            return;
        }
        let interface = block
            .child("AttributeList")
            .and_then(|a| a.child("Interface"));
        let sections = interface.and_then(|i| i.child("Sections"));
        let Some(members) = sections.and_then(|s| s.child("Section")) else {
            return self.stays(&name, "DB");
        };
        let flat = || members.all("Member");
        let words = |m: &Node| {
            let known = m.attr("Datatype").and_then(data_type);
            known.is_some_and(|t| t != DataType::Bool)
        };
        // The registers come first; what follows them has no address in the simulator.
        let count = flat().take_while(|m| words(m)).count();
        let plain = |m: &Node| {
            let kind = m.attr("Datatype").unwrap_or_default();
            kind != "Struct" && !m.attr("Name").unwrap_or_default().contains('.')
        };
        let registers = name == DATA_BLOCK
            && block.property("MemoryLayout") == "Standard"
            && count <= usize::from(FIRST_WORD)
            && flat().skip(count).all(|m| !words(m) && plain(m));
        if registers {
            let mut order = Vec::new();
            for member in flat().skip(count) {
                let own = member.attr("Name").unwrap_or_default();
                order.push(own.to_string());
                self.var(&format!("{name}.{own}"), member, access_of(member));
            }
            self.order(&name, &order);
            for (index, member) in (0u16..).zip(flat().take(count)) {
                let member_name = member.attr("Name").unwrap_or_default().to_string();
                let a = Address::holding(index);
                let key = format!("{name}.{member_name}").to_lowercase();
                self.names.insert(key, a.clone());
                let kind = member.attr("Datatype").and_then(data_type);
                let kind = kind.unwrap_or(DataType::Int);
                self.seed(member, &a, kind);
                if member_name != register_name(index) {
                    self.symbol(
                        &member_name,
                        a,
                        kind,
                        member_comment(member),
                        access_of(member),
                    );
                }
            }
            return;
        }
        if name.contains('.') {
            // `block.member` could not be told from a member of a structure.
            return self.stays(&name, "A DB with a dot in its name");
        }
        let mut kept = block.clone();
        let mut section = &mut kept;
        for part in ["AttributeList", "Interface", "Sections", "Section"] {
            let mut children = section.children.iter_mut();
            match children.find(|n| n.name == part) {
                Some(next) => section = next,
                None => return self.stays(&name, "DB"),
            }
        }
        let mut order = Vec::new();
        let left_out = self.members(section, &name, false, &mut order);
        let start = name.len() + 1;
        order.iter_mut().for_each(|path| drop(path.drain(..start)));
        self.order(&name, &order);
        kept.attrs.push((SKIPPED.into(), "listed".into()));
        self.main
            .insert(format!("{}{name}", keys::DATA_BLOCK), kept.write());
        if left_out > 0 {
            let message = format!(
                "{left_out} members cannot be shown by the editor; they go back \
                 unchanged"
            );
            self.report(Level::Info, &name, message);
        }
    }

    fn db_number(&mut self, block: &Node) {
        let number = block.property("Number");
        if !number.is_empty() {
            let key = format!("{}{}", keys::DB_NUMBER, block.property("Name"));
            self.main.insert(key, number.to_string());
        }
    }

    fn var(&mut self, name: &str, member: &Node, more: SiemensTag) {
        let var = Var {
            r#type: member.attr("Datatype").unwrap_or_default().to_string(),
            start: member
                .child("StartValue")
                .map_or(String::new(), |v| v.text.trim().to_string()),
            comment: member_comment(member),
            siemens: (more != SiemensTag::default()).then_some(more),
        };
        if let Ok(text) = serde_json::to_string(&var) {
            self.main.insert(format!("{}{name}", keys::VAR), text);
        }
    }

    fn order(&mut self, block: &str, members: &[String]) {
        if !members.is_empty() {
            let key = format!("{}{block}", keys::ORDER);
            self.main.insert(key, members.join("\n"));
        }
    }

    /// Gives every member that the simulator can calculate an address, lists the others
    /// as declared and marks the ones that cannot be told by their name.
    fn members(
        &mut self,
        parent: &mut Node,
        path: &str,
        retain: bool,
        order: &mut Vec<String>,
    ) -> usize {
        let mut left_out = 0;
        for member in parent.children.iter_mut().filter(|n| n.name == "Member") {
            let own = member.attr("Name").unwrap_or_default().to_string();
            let name = format!("{path}.{own}");
            let kind = member.attr("Datatype").unwrap_or_default().to_string();
            let mut more = access_of(member);
            // A structure is retentive as a whole.
            more.retain |= retain;
            if kind == "Struct" {
                left_out += self.members(member, &name, more.retain, order);
                continue;
            }
            let known = data_type(&kind).filter(|_| !own.contains('.'));
            let address = match known {
                Some(DataType::Bool) if self.next_bit <= LAST_BIT => {
                    self.next_bit += 1;
                    Some((MemArea::MemoryBit, self.next_bit - 1))
                }
                Some(DataType::Bool) | None => None,
                Some(_) if self.next_word <= LAST_WORD => {
                    self.next_word += 1;
                    Some((MemArea::Holding, self.next_word - 1))
                }
                Some(_) => None,
            };
            if own.contains('.') {
                left_out += 1;
                member.attrs.push((SKIPPED.into(), "1".into()));
                continue;
            }
            order.push(name.clone());
            let (Some(kind), Some((area, index))) = (known, address) else {
                self.var(&name, member, more);
                continue;
            };
            let a = Address {
                area,
                index,
                bit: None,
            };
            self.names.insert(name.to_lowercase(), a.clone());
            self.seed(member, &a, kind);
            self.symbol(&name, a, kind, member_comment(member), more);
        }
        left_out
    }

    fn seed(&mut self, member: &Node, a: &Address, kind: DataType) {
        let text = member.child("StartValue").map_or("", |n| n.text.as_str());
        if let Some(value) = bits_of(text, kind).filter(|v| *v != 0) {
            self.out.project.seeds.push(StartValue {
                area: a.area,
                index: a.index,
                value,
            });
        }
    }

    // -- code ----------------------------------------------------------------

    fn code(&mut self, objects: &[Node], tree: &Tree) {
        let mut blocks = Vec::new();
        for block in objects {
            let name = block.property("Name").to_string();
            let main = block.name == "SW.Blocks.OB" && block.property("Number") == "1";
            match block.name.as_str() {
                "SW.Blocks.OB" if !main => {
                    let message = "only OB1 runs in the simulator; this block stays in TIA Portal";
                    self.report(Level::Warning, &name, message);
                    continue;
                }
                "SW.Blocks.OB" | "SW.Blocks.FC" => {}
                _ => continue,
            }
            let language = block.property("ProgrammingLanguage");
            if language != "LAD" {
                self.stays(&name, &format!("A block in {language}"));
                continue;
            }
            blocks.push((name, main, block));
        }
        let ids: HashMap<String, String> = blocks
            .iter()
            .enumerate()
            .map(|(i, (name, main, _))| {
                let id = if *main {
                    "main".to_string()
                } else {
                    format!("tia_fc_{i}")
                };
                (name.to_lowercase(), id)
            })
            .collect();
        let mut called = HashSet::new();
        let mut units = Vec::new();
        for (name, main, block) in blocks {
            let mut unit = self.unit(&name, main, block, &ids, &mut called);
            if let Some(group) = tree.blocks.get(&name).filter(|g| !g.is_empty()) {
                let metadata = &mut unit.program.metadata;
                metadata.insert(keys::GROUP.into(), group.clone());
            }
            units.push(unit);
        }
        if !units.iter().any(|u| u.kind == UnitKind::Main) {
            self.report(
                Level::Warning,
                "OB1",
                "the CPU has no OB1 in LAD, so nothing runs",
            );
            units.push(Unit {
                id: "main".into(),
                name: "Main".into(),
                kind: UnitKind::Main,
                description: String::new(),
                calls: Vec::new(),
                program: ladder("Main", "", Vec::new(), BTreeMap::new()),
            });
        }
        units.sort_by_key(|u| u.kind != UnitKind::Main);
        for unit in &mut units {
            if unit.kind == UnitKind::Main {
                unit.program.metadata.append(&mut self.main);
            }
        }
        self.out.project.programs = units;
    }

    fn unit(
        &mut self,
        name: &str,
        main: bool,
        block: &Node,
        ids: &HashMap<String, String>,
        called: &mut HashSet<String>,
    ) -> Unit {
        let own = ids.get(&name.to_lowercase()).cloned().unwrap_or_default();
        let mut metadata = BTreeMap::new();
        if !main {
            metadata.insert(
                keys::NUMBER.to_string(),
                block.property("Number").to_string(),
            );
        }
        let interface = block
            .child("AttributeList")
            .and_then(|a| a.child("Interface"));
        if let Some(sections) = interface.and_then(|i| i.child("Sections")) {
            let mut members = sections.children.iter().flat_map(|s| s.all("Member"));
            let own = |m: &Node| {
                m.attr("Name") != Some("Ret_Val") && m.attr("Informative") != Some("true")
            };
            if members.any(own) {
                metadata.insert(keys::INTERFACE.to_string(), sections.write());
            }
        }
        let (mut rungs, mut calls, mut waiting) = (Vec::new(), Vec::new(), Vec::<String>::new());
        let networks = block.all("ObjectList").flat_map(|l| l.children.iter());
        for (i, unit) in networks
            .filter(|n| n.name == "SW.Blocks.CompileUnit")
            .enumerate()
        {
            let at = format!("{name}, network {}", i + 1);
            let title = comment_of(unit, "Title");
            let more = comment_of(unit, "Comment");
            let comment = [title, more].join("\n").trim().to_string();
            let id = format!("{own}_net_{}", i + 1);
            let attributes = unit.child("AttributeList");
            let source = attributes.and_then(|a| a.child("NetworkSource"));
            let Some(content) = source.and_then(|s| s.children.first()) else {
                // An empty network does nothing on either side.
                continue;
            };
            if let Some(callee) = plain_call(content).and_then(|c| ids.get(&c.to_lowercase())) {
                // The editor runs a program once in a scan.
                if *callee != own && called.insert(callee.clone()) {
                    calls.push(callee.clone());
                    waiting.push(callee.clone());
                    continue;
                }
            }
            for callee in waiting.drain(..) {
                metadata.insert(format!("{}{callee}", keys::CALL_AT), id.clone());
            }
            let read = match unit.property("ProgrammingLanguage") {
                "LAD" => Network::read(content, self, &id).and_then(Network::rung),
                other => Err(format!("it is written in {other}")),
            };
            let (or_branches, elements, enabled) = match read {
                Ok((or_branches, elements)) => {
                    self.out.networks += 1;
                    (or_branches, elements, true)
                }
                Err(reason) => {
                    self.out.kept += 1;
                    let message = format!(
                        "kept as it is and not simulated: {reason}. It goes back to TIA Portal \
                         unchanged"
                    );
                    self.report(Level::Warning, &at, message);
                    let language = unit.property("ProgrammingLanguage");
                    let kept = format!("{language}\n{}", content.write());
                    metadata.insert(format!("{}{id}", keys::NETWORK), kept);
                    (Vec::new(), Vec::new(), false)
                }
            };
            rungs.push(Rung {
                id,
                comment,
                elements,
                or_branches,
                enabled,
            });
        }
        let description = comment_of(block, "Comment");
        Unit {
            id: own,
            name: name.to_string(),
            kind: if main {
                UnitKind::Main
            } else {
                UnitKind::Program
            },
            calls,
            program: ladder(name, &description, rungs, metadata),
            description,
        }
    }
}

fn ladder(
    name: &str,
    description: &str,
    rungs: Vec<Rung>,
    metadata: BTreeMap<String, String>,
) -> LadderProgram {
    LadderProgram {
        name: name.to_string(),
        version: "1.0.0".into(),
        description: description.to_string(),
        rungs,
        metadata,
    }
}

pub fn access_of(member: &Node) -> SiemensTag {
    let list = member.child("AttributeList");
    let is = |name: &str| {
        let mut all = list.into_iter().flat_map(|l| &l.children);
        let found = all.find(|a| a.attr("Name") == Some(name));
        found.map(|a| a.text.trim() == "true")
    };
    SiemensTag {
        retain: member.attr("Remanence") == Some("Retain"),
        accessible: is("ExternalAccessible").unwrap_or(true),
        writable: is("ExternalWritable").unwrap_or(true),
        visible: is("ExternalVisible").unwrap_or(true),
        setpoint: is("SetPoint").unwrap_or(false),
        table: String::new(),
    }
}

fn member_comment(member: &Node) -> String {
    let texts = member.child("Comment").map(|c| &c.children);
    let mut texts = texts.into_iter().flatten().map(|t| t.text.trim());
    texts
        .find(|t| !t.is_empty())
        .unwrap_or_default()
        .to_string()
}

/// The block that a network calls, if it does nothing else and in every scan.
fn plain_call(source: &Node) -> Option<&str> {
    let [call] = source.child("Parts")?.children.as_slice() else {
        return None;
    };
    let info = call
        .child("CallInfo")
        .filter(|i| i.child("Parameter").is_none())?;
    let [wire] = source.child("Wires")?.children.as_slice() else {
        return None;
    };
    let from_rail = wire.children.first()?.name == "Powerrail" && wire.children.len() == 2;
    (from_rail && info.attr("BlockType") == Some("FC")).then_some(info.attr("Name")?)
}

// ---------------------------------------------------------------------------
// A network
// ---------------------------------------------------------------------------

type Pin = (u32, String);

#[derive(Debug, Clone)]
enum Operand {
    Address(Address, bool),
    Literal(String),
    Time(u32),
    /// Why the editor cannot use it; no harm where nothing reads it.
    Unknown(String),
}

struct Part {
    name: String,
    negated: bool,
    count: usize,
    data_type: String,
    instance: Option<(bool, u16)>,
}

struct Network {
    prefix: String,
    parts: HashMap<u32, Part>,
    /// Operand at an input or output pin of a part.
    operands: HashMap<Pin, Operand>,
    /// Pins that take power from a source; the rail is `(0, "")`.
    power: HashMap<Pin, Vec<Pin>>,
    seen: BTreeSet<u32>,
    ids: usize,
}

type Read<T> = Result<T, String>;

const COILS: [&str; 3] = ["Coil", "SCoil", "RCoil"];
const BOXES: [&str; 5] = ["Move", "Add", "Sub", "Mul", "Div"];
const COMPARES: [&str; 6] = ["Eq", "Ne", "Gt", "Ge", "Lt", "Le"];

fn uid(node: &Node) -> Read<u32> {
    let id = node.attr("UId").and_then(|id| id.parse().ok());
    id.ok_or_else(|| "a part has no number".to_string())
}

impl Network {
    fn read(source: &Node, project: &Importer, prefix: &str) -> Read<Self> {
        let mut net = Self {
            prefix: prefix.to_string(),
            parts: HashMap::new(),
            operands: HashMap::new(),
            power: HashMap::new(),
            seen: BTreeSet::new(),
            ids: 0,
        };
        if source
            .child("Labels")
            .is_some_and(|l| !l.children.is_empty())
        {
            return Err("it has jump labels".into());
        }
        let mut accesses = HashMap::new();
        for node in source.all("Parts").flat_map(|p| &p.children) {
            let id = uid(node)?;
            match node.name.as_str() {
                "Access" => {
                    let operand = access(node, project).unwrap_or_else(Operand::Unknown);
                    accesses.insert(id, operand);
                }
                "Part" => {
                    net.parts.insert(id, part(node, project)?);
                }
                "Call" => {
                    let name = node.child("CallInfo").and_then(|c| c.attr("Name"));
                    let name = name.unwrap_or("a block");
                    return Err(format!(
                        "it calls {name} with a condition, parameters or again"
                    ));
                }
                other => return Err(format!("it has the part {other}")),
            }
        }
        for wire in source.all("Wires").flat_map(|w| &w.children) {
            let mut ends = wire.children.iter();
            let first = ends.next().ok_or("a wire has no start")?;
            let pin = |node: &Node| -> Read<Pin> {
                Ok((
                    uid(node)?,
                    node.attr("Name").unwrap_or_default().to_string(),
                ))
            };
            let start = match first.name.as_str() {
                "Powerrail" => (0, String::new()),
                "NameCon" => pin(first)?,
                "IdentCon" => {
                    let operand = accesses.get(&uid(first)?).ok_or("an operand is missing")?;
                    for end in ends {
                        net.operands.insert(pin(end)?, operand.clone());
                    }
                    continue;
                }
                // Nothing is connected to this pin.
                "OpenCon" => continue,
                other => return Err(format!("a wire starts at {other}")),
            };
            for end in ends {
                match end.name.as_str() {
                    "NameCon" => net.power.entry(start.clone()).or_default().push(pin(end)?),
                    "IdentCon" => {
                        let operand = accesses.get(&uid(end)?).ok_or("an operand is missing")?;
                        if net
                            .operands
                            .insert(start.clone(), operand.clone())
                            .is_some()
                        {
                            return Err("an output goes to several operands".into());
                        }
                    }
                    "OpenCon" | "Openbranch" => {}
                    other => return Err(format!("a wire ends at {other}")),
                }
            }
        }
        Ok(net)
    }

    fn id(&mut self) -> String {
        self.ids += 1;
        format!("{}_{}", self.prefix, self.ids)
    }

    fn part(&self, id: u32) -> Read<&Part> {
        self.parts
            .get(&id)
            .ok_or_else(|| "a part is missing".into())
    }

    fn rung(mut self) -> Read<(Vec<Vec<LadderElement>>, Vec<LadderElement>)> {
        let (mut elements, end) = self.series((0, String::new()))?;
        if end.is_some() {
            return Err("its branches do not join in a way that the editor can draw".into());
        }
        if self.seen.len() != self.parts.len() {
            return Err("a part of it is not connected in a way that the editor can draw".into());
        }
        // The editor keeps a group in the first place apart from the others.
        let mut or_branches = Vec::new();
        if let Some(LadderElement::ParallelGroup { .. }) = elements.first() {
            if let LadderElement::ParallelGroup { branches, .. } = elements.remove(0) {
                or_branches = branches;
            }
        }
        Ok((or_branches, elements))
    }

    fn is_output(&self, pin: &Pin) -> bool {
        self.parts
            .get(&pin.0)
            .is_some_and(|p| COILS.contains(&p.name.as_str()) || BOXES.contains(&p.name.as_str()))
    }

    /// Elements from a source of power up to the end, or up to an OR that joins
    /// this branch with others: then its number.
    fn series(&mut self, mut from: Pin) -> Read<(Vec<LadderElement>, Option<u32>)> {
        let mut out: Vec<LadderElement> = Vec::new();
        // Outputs in front of which TIA Portal runs the rest of the line.
        let mut early: Vec<(usize, LadderElement)> = Vec::new();
        let end = loop {
            let sinks = self.power.get(&from).cloned().unwrap_or_default();
            let (outputs, onward): (Vec<Pin>, Vec<Pin>) =
                sinks.iter().cloned().partition(|p| self.is_output(p));
            // An output whose own power is used further is a part of the line.
            let mut through = None;
            for pin in outputs {
                let at = sinks.iter().position(|p| *p == pin);
                let next = onward
                    .first()
                    .and_then(|o| sinks.iter().position(|p| p == o));
                let element = self.element(&pin)?;
                if next.is_some() && at > next {
                    early.push((out.len(), element.clone()));
                }
                out.push(element);
                let behind = [(pin.0, "out".to_string()), (pin.0, "eno".to_string())];
                for source in behind {
                    if self.power.contains_key(&source) {
                        if through.is_some() || !onward.is_empty() {
                            return Err("its branches cannot be drawn in one line".into());
                        }
                        through = Some(source);
                    }
                }
            }
            if let Some(source) = through {
                from = source;
                continue;
            }
            let next = match onward.as_slice() {
                [] => break None,
                [only] => only.clone(),
                many => {
                    let (group, or) = self.group(many)?;
                    out.push(group);
                    from = (or, "out".to_string());
                    continue;
                }
            };
            if self.part(next.0)?.name == "O" {
                break Some(next.0);
            }
            out.push(self.element(&next)?);
            from = match self.part(next.0)?.instance {
                Some(_) => (next.0, "Q".to_string()),
                None => (next.0, "out".to_string()),
            };
        };
        for (at, output) in early {
            let rest = out.get(at + 1..).unwrap_or_default();
            if depends(&output, rest) {
                return Err("the order of its branches matters and cannot be drawn".into());
            }
        }
        Ok((out, end))
    }

    fn group(&mut self, starts: &[Pin]) -> Read<(LadderElement, u32)> {
        let mut or = None;
        let mut branches = Vec::new();
        for start in starts {
            if self.part(start.0)?.name == "O" {
                return Err("it has a branch without a contact".into());
            }
            // A branch starts with one part, so give it a source of its own.
            let own = (u32::MAX, format!("branch {}", self.ids));
            self.ids += 1;
            self.power.insert(own.clone(), vec![start.clone()]);
            let (elements, end) = self.series(own)?;
            let end = end.ok_or("its branches do not join again")?;
            if *or.get_or_insert(end) != end {
                return Err("its branches join in different places".into());
            }
            if elements
                .iter()
                .any(|e| matches!(e, LadderElement::ParallelGroup { .. }))
            {
                return Err("it has a group inside a group".into());
            }
            branches.push(elements);
        }
        let or = or.ok_or("its branches do not join again")?;
        if self.part(or)?.count != branches.len() {
            return Err("its branches start in different places".into());
        }
        self.seen.insert(or);
        let id = self.id();
        Ok((LadderElement::ParallelGroup { id, branches }, or))
    }

    // -- one part ------------------------------------------------------------

    fn operand(&self, id: u32, pin: &str) -> Read<&Operand> {
        let found = self.operands.get(&(id, pin.to_string()));
        match found.ok_or_else(|| format!("nothing is connected to {pin}"))? {
            Operand::Unknown(reason) => Err(reason.clone()),
            known => Ok(known),
        }
    }

    fn bit(&self, id: u32, pin: &str) -> Read<Address> {
        match self.operand(id, pin)? {
            Operand::Address(a, true) => Ok(a.clone()),
            _ => Err(format!("{pin} is not a bit that the editor knows")),
        }
    }

    /// An input that may be left open.
    fn input(&self, id: u32, pin: &str) -> Read<Option<Address>> {
        if self
            .power
            .values()
            .flatten()
            .any(|p| p.0 == id && p.1 == pin)
        {
            return Err(format!(
                "{pin} takes power from contacts instead of an operand"
            ));
        }
        match self.operands.get(&(id, pin.to_string())) {
            None => Ok(None),
            Some(Operand::Literal(text)) if text.eq_ignore_ascii_case("false") => Ok(None),
            Some(_) => self.bit(id, pin).map(Some),
        }
    }

    fn word(&self, id: u32, pin: &str, data_type: &str) -> Read<Address> {
        let constant = |index| Address {
            area: MemArea::Constant,
            index,
            bit: None,
        };
        match self.operand(id, pin)? {
            Operand::Address(a, false) => Ok(a.clone()),
            Operand::Address(..) => Err(format!("{pin} is a bit")),
            Operand::Time(ms) => u16::try_from(*ms)
                .map(constant)
                .map_err(|_| "it compares with a time above 65 s".to_string()),
            Operand::Unknown(reason) => Err(reason.clone()),
            Operand::Literal(text) => {
                // Negative values and values above 65535 have no place here.
                let kind = if data_type == "Int" {
                    DataType::UInt
                } else {
                    DataType::Word
                };
                let value = bits_of(text, kind);
                value
                    .map(constant)
                    .ok_or_else(|| format!("the simulator has no constant {text}"))
            }
        }
    }

    fn element(&mut self, pin: &Pin) -> Read<LadderElement> {
        let id = pin.0;
        if !self.seen.insert(id) {
            return Err("a part of it is reached in two ways".into());
        }
        let element_id = self.id();
        let part = self.part(id)?;
        let name = part.name.as_str();
        let expected = match name {
            "TON" | "TOF" | "TONR" => "IN",
            "CTU" => "CU",
            "CTD" => "CD",
            "Contact" => "in",
            name if COILS.contains(&name) => "in",
            name if BOXES.contains(&name) => "en",
            _ => "pre",
        };
        if pin.1 != expected {
            return Err(format!("power goes to {} of {name}", pin.1));
        }
        if part.negated && !matches!(name, "Contact" | "Coil") {
            return Err(format!("an input of {name} is negated"));
        }
        if let Some((timer, number)) = part.instance {
            let value = if timer { "ET" } else { "CV" };
            if self.operands.contains_key(&(id, value.to_string())) {
                return Err(format!("{value} of {name} is written to an operand"));
            }
            return self.block(id, element_id, name, number);
        }
        let data_type = part.data_type.as_str();
        let two = part.count <= 2;
        Ok(match name {
            "Contact" | "Coil" | "SCoil" | "RCoil" | "PContact" | "NContact" => {
                let address = self.bit(id, "operand")?;
                let id = element_id;
                match (name, part.negated) {
                    ("Contact", false) => LadderElement::ContactNo { id, address },
                    ("Contact", true) => LadderElement::ContactNc { id, address },
                    ("PContact", _) => LadderElement::ContactRising { id, address },
                    ("NContact", _) => LadderElement::ContactFalling { id, address },
                    ("Coil", false) => LadderElement::Coil { id, address },
                    ("Coil", true) => LadderElement::CoilNegated { id, address },
                    ("SCoil", _) => LadderElement::CoilSet { id, address },
                    _ => LadderElement::CoilReset { id, address },
                }
            }
            "Move" if part.count <= 1 => LadderElement::Move {
                id: element_id,
                source: self.word(id, "in", "Word")?,
                dest: self.word(id, "out1", "Word")?,
            },
            "Add" | "Sub" | "Mul" | "Div" if two && is_16_bit(data_type) => LadderElement::Math {
                id: element_id,
                op: match name {
                    "Add" => MathOp::Add,
                    "Sub" => MathOp::Sub,
                    "Mul" => MathOp::Mul,
                    _ => MathOp::Div,
                },
                a: self.word(id, "in1", data_type)?,
                b: self.word(id, "in2", data_type)?,
                dest: self.word(id, "out", data_type)?,
            },
            _ if COMPARES.contains(&name) && (is_16_bit(data_type) || data_type == "Time") => {
                LadderElement::Compare {
                    id: element_id,
                    op: match name {
                        "Eq" => CmpOp::Eq,
                        "Ne" => CmpOp::Ne,
                        "Gt" => CmpOp::Gt,
                        "Ge" => CmpOp::Ge,
                        "Lt" => CmpOp::Lt,
                        _ => CmpOp::Le,
                    },
                    a: self.word(id, "in1", data_type)?,
                    b: self.word(id, "in2", data_type)?,
                }
            }
            _ if data_type.is_empty() => return Err(format!("the editor has no {name}")),
            _ => {
                return Err(format!(
                    "the editor has no {name} of this form for {data_type}"
                ))
            }
        })
    }

    fn block(&self, id: u32, element_id: String, name: &str, number: u16) -> Read<LadderElement> {
        let preset_ms = || match self.operand(id, "PT")? {
            Operand::Time(ms) => Ok(*ms),
            _ => Err("the time PT is not a constant".to_string()),
        };
        let preset = || match self.word(id, "PV", "Int")? {
            a if a.area == MemArea::Constant && a.index > 0 => Ok(a.index),
            _ => Err("the count PV is not a constant above 0".to_string()),
        };
        Ok(match name {
            "TON" => LadderElement::Ton {
                id: element_id,
                preset_ms: preset_ms()?,
                timer_index: number,
                done_address: None,
            },
            "TOF" => LadderElement::Tof {
                id: element_id,
                preset_ms: preset_ms()?,
                timer_index: number,
                done_address: None,
            },
            "TONR" => LadderElement::Rto {
                id: element_id,
                preset_ms: preset_ms()?,
                timer_index: number,
                done_address: None,
                reset_address: self.input(id, "R")?,
            },
            "CTU" => LadderElement::Ctu {
                id: element_id,
                preset: preset()?,
                counter_index: number,
                done_address: None,
                reset_address: self.input(id, "R")?,
            },
            "CTD" => LadderElement::Ctd {
                id: element_id,
                preset: preset()?,
                counter_index: number,
                done_address: None,
                load_address: self.input(id, "LD")?,
            },
            _ => return Err(format!("the editor has no {name}")),
        })
    }
}

fn is_16_bit(name: &str) -> bool {
    matches!(name, "Int" | "UInt" | "Word")
}

fn access(node: &Node, project: &Importer) -> Read<Operand> {
    if let Some(constant) = node.child("Constant") {
        let text = constant
            .child("ConstantValue")
            .map_or("", |n| n.text.trim());
        if text.is_empty() {
            let name = constant.attr("Name").unwrap_or("without a value");
            return Err(format!("it uses the named constant {name}"));
        }
        return Ok(match milliseconds(text) {
            Some(ms) => Operand::Time(ms),
            None => Operand::Literal(text.to_string()),
        });
    }
    let symbol = node
        .child("Symbol")
        .ok_or("it has an operand without a name")?;
    let mut path = Vec::new();
    let mut slice = None;
    for component in symbol.all("Component") {
        path.push(component.attr("Name").unwrap_or_default());
        let access = component
            .attr("SliceAccessModifier")
            .filter(|s| *s != "undef");
        if let Some(access) = access {
            let bit = access.strip_prefix('x').and_then(|b| b.parse::<u8>().ok());
            slice = Some(
                bit.filter(|b| *b < 16)
                    .ok_or("it uses a byte of an operand")?,
            );
        }
        if !component
            .children
            .iter()
            .all(|c| c.name == "BooleanAttribute")
        {
            return Err(format!("it uses the array {}", path.join(".")));
        }
    }
    let name = path.join(".");
    if node.attr("Scope") != Some("GlobalVariable") {
        return Err(format!(
            "it uses {name}, a parameter or local variable of the block"
        ));
    }
    if let [block, member] = path.as_slice() {
        if let Some((timer, number)) = project.instances.get(&block.to_lowercase()) {
            let base = if *timer {
                TIMER_HR_BASE
            } else {
                COUNTER_HR_BASE
            };
            let bit = match member.to_uppercase().as_str() {
                "Q" | "QU" | "QD" => true,
                "ET" | "CV" => false,
                _ => return Err(format!("it uses {name}")),
            };
            let a = Address::holding(base + 2 * number + u16::from(bit));
            return Ok(Operand::Address(a, bit));
        }
    }
    let known = project.names.get(&name.to_lowercase());
    let mut a = known
        .cloned()
        .ok_or_else(|| format!("the editor does not know {name}"))?;
    a.bit = slice;
    let bit = slice.is_some()
        || matches!(
            a.area,
            MemArea::Discrete | MemArea::Coil | MemArea::MemoryBit
        );
    Ok(Operand::Address(a, bit))
}

fn part(node: &Node, project: &Importer) -> Read<Part> {
    let name = node.attr("Name").unwrap_or_default().to_string();
    let template = |wanted: &str| {
        let mut all = node.all("TemplateValue");
        let found = all.find(|t| {
            t.attr("Name")
                .is_some_and(|n| n.eq_ignore_ascii_case(wanted))
        });
        found.map(|t| t.text.trim().to_string())
    };
    let instance = match node.child("Instance") {
        None => None,
        Some(instance) => {
            let path: Vec<&str> = instance
                .all("Component")
                .filter_map(|c| c.attr("Name"))
                .collect();
            let known = match path.as_slice() {
                [only] => project.instances.get(&only.to_lowercase()),
                _ => None,
            };
            let known =
                known.ok_or_else(|| format!("{name} has its memory in {}", path.join(".")))?;
            Some(*known)
        }
    };
    let blocks = ["TON", "TOF", "TONR", "CTU", "CTD"];
    if instance.is_some() && !blocks.contains(&name.as_str()) {
        return Err(format!("the editor has no {name}"));
    }
    if template("value_type").is_some_and(|t| !is_16_bit(&t)) {
        return Err(format!(
            "{name} counts in a type that the editor does not have"
        ));
    }
    if let Some(equation) = node.child("Equation") {
        return Err(format!("it calculates {}", equation.text));
    }
    Ok(Part {
        negated: node.child("Negated").is_some(),
        count: template("Card").and_then(|c| c.parse().ok()).unwrap_or(1),
        data_type: template("SrcType").unwrap_or_default(),
        instance,
        name,
    })
}

/// Whether an output and the elements after it see a difference when they change
/// places.
fn depends(output: &LadderElement, rest: &[LadderElement]) -> bool {
    let (reads, writes) = touched(std::slice::from_ref(output));
    let (rest_reads, rest_writes) = touched(rest);
    let word = |a: &(MemArea, u16)| *a;
    writes
        .iter()
        .map(word)
        .any(|a| rest_reads.contains(&a) || rest_writes.contains(&a))
        || reads.iter().any(|a| rest_writes.contains(a))
}

type Words = BTreeSet<(MemArea, u16)>;

fn touched(list: &[LadderElement]) -> (Words, Words) {
    use LadderElement as E;
    let (mut reads, mut writes) = (Words::new(), Words::new());
    for e in list {
        let (r, w): (Vec<&Address>, Vec<&Address>) = match e {
            E::ContactNo { address, .. }
            | E::ContactNc { address, .. }
            | E::ContactRising { address, .. }
            | E::ContactFalling { address, .. } => (vec![address], vec![]),
            E::Coil { address, .. }
            | E::CoilNegated { address, .. }
            | E::CoilSet { address, .. }
            | E::CoilReset { address, .. } => (vec![], vec![address]),
            E::Math { a, b, dest, .. } => (vec![a, b], vec![dest]),
            E::Move { source, dest, .. } => (vec![source], vec![dest]),
            E::Compare { a, b, .. } => (vec![a, b], vec![]),
            E::Ton { timer_index: n, .. }
            | E::Tof { timer_index: n, .. }
            | E::Rto { timer_index: n, .. } => {
                writes.insert((MemArea::Holding, TIMER_HR_BASE + 2 * n));
                writes.insert((MemArea::Holding, TIMER_HR_BASE + 2 * n + 1));
                if let E::Rto {
                    reset_address: Some(a),
                    ..
                } = e
                {
                    reads.insert((a.area, a.index));
                }
                continue;
            }
            E::Ctu {
                counter_index: n,
                reset_address: input,
                ..
            }
            | E::Ctd {
                counter_index: n,
                load_address: input,
                ..
            } => {
                writes.insert((MemArea::Holding, COUNTER_HR_BASE + 2 * n));
                writes.insert((MemArea::Holding, COUNTER_HR_BASE + 2 * n + 1));
                reads.extend(input.iter().map(|a| (a.area, a.index)));
                continue;
            }
            E::Wire { .. } => continue,
            E::ParallelGroup { branches, .. } => {
                for branch in branches {
                    let (r, w) = touched(branch);
                    reads.extend(r);
                    writes.extend(w);
                }
                continue;
            }
        };
        reads.extend(r.into_iter().map(|a| (a.area, a.index)));
        writes.extend(w.into_iter().map(|a| (a.area, a.index)));
    }
    (reads, writes)
}
