//! What is wrong with a sent project, and what it becomes.

use super::*;

// ---------------------------------------------------------------------------
// The check
// ---------------------------------------------------------------------------

/// Something the client should know, and where: `networks[2]`, `tags[0]`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Finding {
    pub at: String,
    pub message: String,
}

#[derive(Debug, Clone, Serialize)]
pub struct Seed {
    pub area: MemArea,
    pub index: u16,
    pub value: u16,
}

/// What is left of a project after the check, in the form of the application.
#[derive(Debug, Clone, Default)]
pub struct Checked {
    pub errors: Vec<Finding>,
    pub warnings: Vec<Finding>,
    pub program: Option<LadderProgram>,
    pub tags: Option<Vec<PlcSymbol>>,
    pub seeds: Vec<Seed>,
    pub map: Option<ModbusMapSnapshot>,
    pub(super) compiled: Option<CompiledProgram>,
    /// Names that the networks, values and entries may use.
    pub(super) names: HashMap<String, Address>,
}
impl Checked {
    fn error(&mut self, at: impl Into<String>, message: impl Into<String>) {
        self.errors.push(Finding {
            at: at.into(),
            message: message.into(),
        });
    }

    pub(super) fn warn(&mut self, at: impl Into<String>, message: impl Into<String>) {
        self.warnings.push(Finding {
            at: at.into(),
            message: message.into(),
        });
    }

    fn resolve(&self, text: &str) -> Option<Address> {
        parse_address(text).or_else(|| self.names.get(text).cloned())
    }

    pub(super) fn name_of(&self) -> impl Fn(&Address) -> Option<String> {
        let by_address: BTreeMap<String, String> = self
            .names
            .iter()
            .map(|(name, a)| (format_address(a), name.clone()))
            .collect();
        move |a| by_address.get(&format_address(a)).cloned()
    }

    pub fn report(&self) -> Value {
        let networks: Vec<String> = self
            .program
            .iter()
            .flat_map(|p| &p.rungs)
            .map(|rung| format_rung(rung, &|_| None))
            .collect();
        json!({
            "ok": self.errors.is_empty(),
            "errors": first(&self.errors, MAX_FINDINGS),
            "warnings": first(&self.warnings, MAX_FINDINGS),
            "networks": networks,
            "modbusTable": self.map.as_ref().map(|map| self.table(map)).unwrap_or_default(),
        })
    }

    /// The map as a SCADA engineer reads it, one row for each Modbus address.
    pub(super) fn table(&self, map: &ModbusMapSnapshot) -> Vec<Value> {
        let name = self.name_of();
        let mut rows = Vec::new();
        for e in &map.entries {
            let span = match e.mapping_type {
                MappingType::Direct => e.length,
                MappingType::BitToRegister | MappingType::RegisterToBit => 1,
            };
            for i in 0..span {
                if rows.len() >= MAX_ROWS {
                    return rows;
                }
                let plc = Address {
                    area: e.plc_area,
                    index: e.plc_start.saturating_add(i),
                    bit: None,
                    high: None,
                };
                let first = format_address(&plc);
                let address = e.modbus_start.saturating_add(i);
                let plc_text = match e.mapping_type {
                    MappingType::Direct => first,
                    MappingType::BitToRegister => format!(
                        "{first}..{}",
                        address_text(e.plc_area, e.plc_start.saturating_add(15))
                    ),
                    MappingType::RegisterToBit => format!("{first}.0..15"),
                };
                rows.push(json!({
                    "table": e.modbus_table,
                    "address": address,
                    "reference": reference(e.modbus_table, address),
                    "plc": plc_text,
                    "tag": name(&plc).unwrap_or_default(),
                    "writable": !e.is_write_protected,
                    "comment": e.comment,
                }));
            }
        }
        rows
    }
}

/// The first findings, and how many more there are.
pub fn first(all: &[Finding], limit: usize) -> Vec<Finding> {
    let mut shown: Vec<Finding> = all.iter().take(limit).cloned().collect();
    if all.len() > limit {
        shown.push(Finding {
            at: "project".into(),
            message: format!("and {} more", all.len() - limit),
        });
    }
    shown
}

/// `40101` for holding register 100: the numbering of many SCADA systems.
fn reference(table: ModbusTable, address: u16) -> String {
    let digit = match table {
        ModbusTable::Coil => 0,
        ModbusTable::Discrete => 1,
        ModbusTable::InputReg => 3,
        ModbusTable::Holding => 4,
    };
    let number = u32::from(address) + 1;
    match number <= 9_999 {
        true => format!("{digit}{number:04}"),
        false => format!("{digit}{number:05}"),
    }
}

/// How many addresses of an area the project may use.
fn allocated(config: &MemoryConfig, area: MemArea) -> u16 {
    match area {
        MemArea::Discrete => config.inputs,
        MemArea::Coil => config.outputs,
        MemArea::MemoryBit => config.markers,
        MemArea::Holding => config.data16,
        MemArea::MemoryWord => config.internal16,
        MemArea::InputReg => crate::plc::memory::INPUT_REGISTER_COUNT as u16,
        MemArea::Constant => u16::MAX,
    }
}

pub(super) fn range_error(config: &MemoryConfig, a: &Address) -> Option<String> {
    let name = format_address(a);
    if a.area == MemArea::Holding && a.bit.is_none() && !name.starts_with('R') {
        let (count, block) = match name.starts_with('T') {
            true => (config.timers, "timers"),
            false => (config.counters, "counters"),
        };
        let number = (a.index - TIMER_HR_BASE) % (COUNTER_HR_BASE - TIMER_HR_BASE) / 2;
        return (number >= count).then(|| format!("{name}: only {count} {block} are allocated"));
    }
    if a.area == MemArea::Constant {
        return None;
    }
    let count = allocated(config, a.area);
    let first = address_text(a.area, 0);
    (a.index >= count).then(|| match count.checked_sub(1) {
        Some(last) => format!(
            "{name} is outside the allocated memory ({first} to {})",
            address_text(a.area, last)
        ),
        None => format!("{name}: nothing is allocated in this area"),
    })
}

pub(crate) fn to_word(area: MemArea, value: &Value) -> Result<u16, &'static str> {
    let number = match value {
        Value::Bool(on) => Some(u64::from(*on)),
        other => other.as_u64(),
    };
    match number {
        Some(n) if is_bit_area(area) && n > 1 => Err("a bit takes 0 or 1"),
        Some(n) => u16::try_from(n).map_err(|_| "a word takes 0 to 65535"),
        None => Err("expected true, false or a whole number from 0"),
    }
}

/// The address that a value is given to or compared with.
pub(super) fn value_address(checked: &Checked, text: &str) -> Result<Address, String> {
    match checked
        .resolve(text)
        .filter(|_| text.chars().count() <= MAX_NAME)
    {
        Some(a) if a.bit.is_some() => Err(format!("{text}: give the whole word")),
        Some(a) => Ok(a),
        None => Err(format!(
            "`{}` is neither an address nor the name of a tag",
            clean_text(text, MAX_NAME)
        )),
    }
}

/// Checks a project against the tags and the memory of the application.
pub fn check(spec: &ProjectSpec, current: &[PlcSymbol], config: &MemoryConfig) -> Checked {
    let mut out = Checked::default();
    if spec.program.is_none() && spec.tags.is_none() && spec.modbus_map.is_none() {
        out.error("project", "give a program, tags or a Modbus map");
        return out;
    }
    // Tags of the application count where the project brings none of its own.
    if spec.tags.is_none() || spec.program.is_none() {
        for tag in current.iter().filter(|t| is_tag_name(&t.name)) {
            let address = Address {
                area: tag.area,
                index: tag.index,
                bit: None,
                high: None,
            };
            out.names.insert(tag.name.clone(), address);
        }
    }
    if let Some(tags) = &spec.tags {
        check_tags(tags, config, &mut out);
    }
    if let Some(program) = &spec.program {
        check_program(program, config, &mut out);
    }
    check_values(&spec.initial_values, config, &mut out);
    if let Some(map) = &spec.modbus_map {
        check_map(map, &mut out);
    }
    if out.errors.is_empty() {
        lint(&mut out);
    }
    out
}

fn check_tags(tags: &[TagSpec], config: &MemoryConfig, out: &mut Checked) {
    if tags.len() > MAX_TAGS {
        return out.error("tags", format!("at most {MAX_TAGS} tags"));
    }
    let mut names = BTreeSet::new();
    let mut addresses: BTreeMap<String, String> = BTreeMap::new();
    let mut symbols = Vec::new();
    for (i, tag) in tags.iter().enumerate() {
        let at = format!("tags[{i}]");
        if !is_tag_name(&tag.name) || tag.name.chars().count() > MAX_NAME {
            out.error(
                &at,
                "a name has 1 to 40 letters, digits and `_`, starts with a letter, and is \
                 neither an address nor a word of the notation",
            );
            continue;
        }
        if !names.insert(tag.name.clone()) {
            out.error(&at, format!("the name {} is used twice", tag.name));
            continue;
        }
        let address = match parse_address(&tag.address) {
            Some(a) if a.bit.is_none() => a,
            _ => {
                out.error(&at, "expected an address such as I0, Q1, M2, R10 or MR3");
                continue;
            }
        };
        if let Some(message) = range_error(config, &address) {
            out.error(&at, message);
            continue;
        }
        let bit = is_bit_area(address.area);
        let data_type = match (tag.r#type, bit) {
            (None | Some(TagType::Bool), true) => DataType::Bool,
            (None | Some(TagType::Word), false) => DataType::Word,
            (Some(TagType::Int), false) => DataType::Int,
            (Some(TagType::UInt), false) => DataType::UInt,
            _ => {
                out.error(
                    &at,
                    "I, Q and M are bool; the other areas are word, int or u_int",
                );
                continue;
            }
        };
        let text = address_text(address.area, address.index);
        if let Some(first) = addresses.insert(text.clone(), tag.name.clone()) {
            out.warn(&at, format!("{first} and {} are both {text}", tag.name));
        }
        symbols.push(PlcSymbol {
            id: format!("ai_{}_{i}", text.to_lowercase()),
            name: tag.name.clone(),
            area: address.area,
            index: address.index,
            data_type,
            comment: clean_text(&tag.comment, MAX_TEXT),
            address_display: text,
            siemens: None,
        });
        out.names.insert(tag.name.clone(), address);
    }
    out.tags = Some(symbols);
}

fn check_program(spec: &ProgramSpec, config: &MemoryConfig, out: &mut Checked) {
    let name = clean_text(spec.name.trim(), MAX_NAME);
    if name.is_empty() {
        out.error("program.name", "give the program a name");
    }
    if spec.networks.is_empty() || spec.networks.len() > MAX_NETWORKS {
        return out.error("networks", format!("1 to {MAX_NETWORKS} networks"));
    }
    let mut rungs = Vec::new();
    for (i, network) in spec.networks.iter().enumerate() {
        let at = format!("networks[{i}]");
        if network.logic.chars().count() > MAX_LOGIC {
            out.error(&at, format!("logic has at most {MAX_LOGIC} characters"));
            continue;
        }
        let parsed = parse(&network.logic, &format!("n{i}"), &|name| {
            out.names.get(name).cloned()
        });
        let parsed = match parsed {
            Ok(parsed) => parsed,
            Err(e) => {
                let message = clean_text(&e.message, 300);
                out.error(&at, format!("character {}: {message}", e.column));
                continue;
            }
        };
        let rung = Rung {
            id: format!("ai_rung_{i}"),
            comment: clean_text(&network.comment, MAX_TEXT),
            elements: parsed.elements,
            or_branches: parsed.or_branches,
            enabled: network.enabled.unwrap_or(true),
        };
        let mut outside = BTreeSet::new();
        for (a, _) in uses(&rung) {
            outside.extend(range_error(config, &a));
        }
        for (number, count, letter) in instances(&rung, config) {
            if number >= count {
                outside.insert(format!("{letter}{number}: only {count} are allocated"));
            }
        }
        for message in outside {
            out.error(&at, message);
        }
        rungs.push(rung);
    }
    let program = LadderProgram {
        name,
        version: "1.0.0".into(),
        description: clean_text(&spec.description, MAX_SUMMARY),
        rungs,
        metadata: BTreeMap::new(),
    };
    if out.errors.is_empty() {
        match compile(program.clone()) {
            Ok(compiled) => out.compiled = Some(compiled),
            Err(e) => out.error("program", clean_text(&e.to_string(), 300)),
        }
    }
    out.program = Some(program);
}

fn check_values(values: &BTreeMap<String, Value>, config: &MemoryConfig, out: &mut Checked) {
    if values.len() > MAX_VALUES {
        return out.error("initialValues", format!("at most {MAX_VALUES} values"));
    }
    for (text, value) in values {
        let at = format!("initialValues.{}", clean_text(text, MAX_NAME));
        let address = match value_address(out, text) {
            Ok(address) => address,
            Err(message) => {
                out.error(at, message);
                continue;
            }
        };
        let allowed = matches!(
            address.area,
            MemArea::Holding | MemArea::MemoryWord | MemArea::MemoryBit | MemArea::Discrete
        );
        if !allowed || (address.area == MemArea::Holding && BLOCK_BANK.contains(&address.index)) {
            out.error(at, "only I, M, R and MR can start with a value");
            continue;
        }
        if let Some(message) = range_error(config, &address) {
            out.error(at, message);
            continue;
        }
        match to_word(address.area, value) {
            Ok(value) => out.seeds.push(Seed {
                area: address.area,
                index: address.index,
                value,
            }),
            Err(message) => out.error(at, message),
        }
    }
}

fn check_map(spec: &MapSpec, out: &mut Checked) {
    if spec.entries.len() > MAX_MAP_ENTRIES {
        return out.error("modbusMap", format!("at most {MAX_MAP_ENTRIES} entries"));
    }
    let mut entries: Vec<ModbusMapEntry> = Vec::new();
    let name_of = out.name_of();
    let mut addresses = 0u32;
    for (i, entry) in spec.entries.iter().enumerate() {
        let at = format!("modbusMap.entries[{i}]");
        let plc = match value_address(out, &entry.plc) {
            Ok(plc) => plc,
            Err(message) => {
                out.error(at, message);
                continue;
            }
        };
        let bits = is_bit_area(plc.area);
        let table = entry.table.unwrap_or(match plc.area {
            MemArea::Coil | MemArea::MemoryBit => ModbusTable::Coil,
            MemArea::Discrete => ModbusTable::Discrete,
            MemArea::Holding | MemArea::MemoryWord => ModbusTable::Holding,
            MemArea::InputReg | MemArea::Constant => ModbusTable::InputReg,
        });
        let count = entry.count.unwrap_or(1);
        // A range that begins below the bank is protected address by address.
        if entry.writable && clients_only_read(plc.area, plc.index) {
            out.error(
                at,
                "Modbus clients can only read I, IW and the registers of timers and counters",
            );
            continue;
        }
        if !(1..=MAX_MAP_COUNT).contains(&count) {
            out.error(at, format!("count must be 1 to {MAX_MAP_COUNT}"));
            continue;
        }
        if entry.writable && matches!(table, ModbusTable::Discrete | ModbusTable::InputReg) {
            out.error(
                at,
                "Modbus clients can only read this table; use coil or holding to let them write",
            );
            continue;
        }
        let bit_table = matches!(table, ModbusTable::Coil | ModbusTable::Discrete);
        // `parts` rules, each of which takes this many PLC and Modbus addresses.
        let (mapping_type, parts, plc_step, modbus_step, length) = match (bits, bit_table) {
            (true, false) => (MappingType::BitToRegister, count, 16, 1, 1),
            (false, true) => (MappingType::RegisterToBit, count, 1, 16, 1),
            _ => (MappingType::Direct, 1, 0, 0, count),
        };
        let plc_span = u32::from(parts.max(length)) * u32::from(plc_step.max(1u16));
        let modbus_span = u32::from(parts.max(length)) * u32::from(modbus_step.max(1u16));
        let last = u32::from(plc.index) + plc_span - 1;
        let physical = allocated(&MemoryConfig::limits(), plc.area);
        if last >= u32::from(physical) {
            out.error(
                at,
                format!("the entry ends behind the PLC memory of {physical}"),
            );
            continue;
        }
        if u32::from(entry.address) + modbus_span > 65_536 {
            out.error(at, "the entry ends behind Modbus address 65535");
            continue;
        }
        // Counted before anything is made of it.
        addresses += modbus_span.max(plc_span);
        if addresses > MAX_MAP_ADDRESSES {
            let text = format!("at most {MAX_MAP_ADDRESSES} addresses in one map");
            return out.error("modbusMap", text);
        }
        let name = name_of(&plc).unwrap_or_default();
        for part in 0..parts {
            entries.push(ModbusMapEntry {
                id: format!("ai_map_{i}_{part}"),
                enabled: true,
                mapping_type,
                symbol_name: name.clone(),
                plc_area: plc.area,
                plc_start: plc.index + part * plc_step,
                plc_bit_offset: 0,
                modbus_table: table,
                modbus_start: entry.address + part * modbus_step,
                length,
                is_write_protected: !entry.writable,
                comment: clean_text(&entry.comment, MAX_TEXT),
            });
        }
    }
    let map = ModbusMapSnapshot {
        entries,
        identity_fallback: spec.pass_unmapped,
        write_protect_mode: WriteProtectMode::Strict,
    };
    if let Err(message) = validate_snapshot(&map) {
        out.error("modbusMap", message);
    }
    out.map = Some(map);
}
