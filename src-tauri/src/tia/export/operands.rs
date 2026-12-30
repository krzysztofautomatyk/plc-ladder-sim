//! Addresses and names in the notation of TIA Portal.

use super::*;

impl Exporter<'_> {
    pub(super) fn find_instances(&mut self) {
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
                        E::Tp { timer_index, .. } => ((true, *timer_index), "TP"),
                        E::Rto { timer_index, .. } => ((true, *timer_index), "TONR"),
                        E::Ctu { counter_index, .. } => ((false, *counter_index), "CTU"),
                        E::Ctd { counter_index, .. } => ((false, *counter_index), "CTD"),
                        E::Ctud { counter_index, .. } => ((false, *counter_index), "CTUD"),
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

    pub(super) fn instance(&self, key: (bool, u16)) -> String {
        let known = self.names.get(&key).cloned();
        known.unwrap_or_else(|| instance_name(key.0, key.1))
    }

    // -- operands ----------------------------------------------------------

    pub(super) fn data_type(&self, a: &Address) -> DataType {
        match self.tags.get(&(a.area, a.index)) {
            Some(tag) => tag.data_type,
            None => self.type_without_tag((a.area, a.index)),
        }
    }

    pub(super) fn type_without_tag(&self, key: Key) -> DataType {
        match key {
            (area, _) if is_bit(area) => DataType::Bool,
            key if self.unsigned.contains(&key) => DataType::UInt,
            _ => DataType::Int,
        }
    }

    /// Words have no sign here, so one without a tag becomes a UInt. It is an Int
    /// where it meets one in a box: a tag has one type in the whole program.
    pub(super) fn find_types(&mut self) {
        let mut boxes: Vec<(bool, Vec<&Address>)> = Vec::new();
        for unit in &self.project.programs {
            for e in unit.program.rungs.iter().flat_map(elements) {
                use LadderElement as E;
                if let E::Convert {
                    from,
                    to,
                    source,
                    dest,
                    ..
                } = e
                {
                    // Each side has a type of its own.
                    for (data_type, a) in [(from, source), (to, dest)] {
                        if !data_type.is_double() {
                            boxes.push((*data_type == NumType::Int, vec![a]));
                        }
                    }
                    continue;
                }
                let (data_type, operands) = match e {
                    E::Compare {
                        data_type, a, b, ..
                    } => (data_type, vec![a, b]),
                    E::Math {
                        data_type,
                        a,
                        b,
                        dest,
                        ..
                    } => (data_type, vec![a, b, dest]),
                    E::Move {
                        data_type,
                        source,
                        dest,
                        ..
                    } if source.area == MemArea::Constant => (data_type, vec![dest]),
                    _ => continue,
                };
                if data_type.is_double() {
                    continue;
                }
                boxes.push((*data_type == NumType::Int, operands));
            }
        }
        let free = |a: &&Address| {
            let known = self.tags.contains_key(&(a.area, a.index));
            !known && !is_bit(a.area) && a.area != MemArea::Constant && instance_of(a).is_none()
        };
        let is_int = |a: &&Address| match instance_of(a) {
            Some((timer, _, done)) => !timer && !done,
            None => self.tags.get(&(a.area, a.index)).map(|t| t.data_type) == Some(DataType::Int),
        };
        let mut signed: BTreeSet<Key> = BTreeSet::new();
        // An Int reaches words in other boxes through the words in this one.
        loop {
            let before = signed.len();
            for (int, operands) in &boxes {
                let meets = |a: &&Address| is_int(a) || signed.contains(&(a.area, a.index));
                if *int || operands.iter().any(meets) {
                    let more = operands.iter().copied().filter(free);
                    signed.extend(more.map(|a| (a.area, a.index)).collect::<Vec<_>>());
                }
            }
            if signed.len() == before {
                break;
            }
        }
        let words = boxes.iter().flat_map(|(_, operands)| operands);
        let words = words.copied().filter(free).map(|a| (a.area, a.index));
        let unsigned = words.filter(|key| !signed.contains(key)).collect();
        self.unsigned = unsigned;
    }

    /// A box of words that works on Int in TIA Portal, though not all of its
    /// operands are declared so. A tag that is an Int is the choice of the user.
    pub(super) fn warn_of_the_sign(&mut self, here: NumType, there: &str, operands: &[&Address]) {
        let declared = |a: &&&Address| {
            let tag = self.tags.get(&(a.area, a.index));
            a.area == MemArea::Constant
                || instance_of(a).is_some()
                || tag.is_some_and(|t| t.data_type == DataType::Int)
        };
        let other = operands.iter().find(|a| !declared(a));
        if let (NumType::Word, "Int", Some(other)) = (here, there, other) {
            self.warn(format!(
                "this box works on Int in TIA Portal, because {} meets an Int: a value above \
                 32767 is negative there, but not in the simulator. Choose INT for the box, or \
                 UInt for the tags",
                format_siemens(other)
            ));
        }
    }

    /// The path of names that leads to an address.
    pub(super) fn path(&mut self, a: &Address) -> Vec<String> {
        if let Some((timer, number, done)) = instance_of(a) {
            let key = (timer, number);
            let member = match (self.instances.get(&key).copied(), done) {
                (None, _) => {
                    let name = self.instance(key);
                    self.error(format!("{name} is read, but no timer or counter has it"));
                    "Q"
                }
                (Some("CTU" | "CTUD"), true) => "QU",
                (Some("CTD"), true) => "QD",
                (_, true) => "Q",
                (Some("CTU" | "CTD" | "CTUD"), false) => "CV",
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

    pub(super) fn symbol(&mut self, net: &mut Net, a: &Address) -> u32 {
        let tag = self.tags.get(&(a.area, a.index));
        if let Some(tag) = tag.filter(|t| t.data_type.is_double()) {
            let message = format!(
                "{} has the type {}, but it is used here as a word of 16 bits",
                tag.name,
                type_name(tag.data_type)
            );
            self.error(message);
        }
        let path = self.path(a);
        self.access(net, a, &path)
    }

    /// A number of 32 bits, which takes the register `a` and the next one.
    fn double(&mut self, net: &mut Net, a: &Address, data_type: NumType) -> u32 {
        let kind = double_type(data_type);
        let text = format_double(a);
        if a.bit.is_some() || is_bit(a.area) || instance_of(a).is_some() {
            self.error(format!(
                "{} is no number of the type {kind}",
                format_siemens(a)
            ));
        }
        let key = (a.area, a.index);
        let tag = self.tags.get(&key).copied();
        if let Some(tag) = tag.filter(|t| type_name(t.data_type) != kind) {
            self.error(format!(
                "{} has the type {}, but this box works on {kind}",
                tag.name,
                type_name(tag.data_type)
            ));
        }
        if let Some(tag) = tag.filter(|t| t.name.contains('.')) {
            self.error(format!(
                "{}: a member of a data block of one's own cannot have 32 bits yet",
                tag.name
            ));
        }
        match self.doubles.insert(key, data_type) {
            Some(before) if before != data_type => {
                self.error(format!("{text} is used as DINT and as REAL"));
            }
            _ => {}
        }
        let name = tag.map(|t| t.name.clone());
        let path = match a.area {
            MemArea::Holding => vec![
                DATA_BLOCK.to_string(),
                name.unwrap_or_else(|| double_name(a.index)),
            ],
            _ => vec![name.unwrap_or_else(|| automatic_double(a))],
        };
        self.access(net, a, &path)
    }

    fn access(&mut self, net: &mut Net, a: &Address, path: &[String]) -> u32 {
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

    pub(super) fn literal(&mut self, net: &mut Net, data_type: &str, value: &str) -> u32 {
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
    pub(super) fn bit(&mut self, net: &mut Net, a: &Address, part: u32, pin: &str) {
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

    /// The type of a box: INT where the user chose it, else what the tags say.
    pub(super) fn box_type(
        &mut self,
        data_type: NumType,
        operands: &[&Address],
        math: bool,
    ) -> &'static str {
        if data_type.is_double() {
            return double_type(data_type);
        }
        if data_type != NumType::Int {
            return self.common_type(operands, math);
        }
        // A negative constant is a large word, which is no fault here.
        let places: Vec<&Address> = operands
            .iter()
            .copied()
            .filter(|a| a.area != MemArea::Constant)
            .collect();
        match self.common_type(&places, math) {
            "Time" => "Time",
            "Int" => "Int",
            other => {
                self.error(format!(
                    "this box works on INT, but its tags have the type {other}"
                ));
                "Int"
            }
        }
    }

    /// The type in which a box works on these operands.
    pub(super) fn common_type(&mut self, operands: &[&Address], math: bool) -> &'static str {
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
        if ["Bool", "DInt", "Real"].iter().any(|t| types.contains(t)) {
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

    pub(super) fn value(
        &mut self,
        net: &mut Net,
        a: &Address,
        data_type: &str,
        part: u32,
        pin: &str,
    ) {
        let number = match data_type {
            "DInt" => Some(NumType::DInt),
            "Real" => Some(NumType::Real),
            _ => None,
        };
        let access = match (a.area, number) {
            (MemArea::Constant, Some(number)) => {
                let value = double_text(number, a);
                self.literal(net, data_type, &value)
            }
            (_, Some(number)) => self.double(net, a, number),
            (MemArea::Constant, None) => {
                let value = match data_type {
                    "Time" => format!("T#{}ms", a.index),
                    "Word" => format!("16#{:X}", a.index),
                    "Int" => (a.index as i16).to_string(),
                    _ => a.index.to_string(),
                };
                self.literal(net, data_type, &value)
            }
            _ => self.symbol(net, a),
        };
        net.connect(&Source::Operand(access), part, pin);
    }

    /// Where a box writes to; `data_type` is that of the box.
    pub(super) fn target(&mut self, net: &mut Net, a: &Address, data_type: NumType) -> u32 {
        match data_type.is_double() {
            true => self.double(net, a, data_type),
            false => self.symbol(net, a),
        }
    }
}

pub(super) fn double_type(data_type: NumType) -> &'static str {
    match data_type {
        NumType::Real => "Real",
        _ => "DInt",
    }
}

/// Name of a tag for a number of 32 bits without one.
pub fn automatic_double(a: &Address) -> String {
    format!("Tag_{}", format_double(a).trim_start_matches('%'))
}

/// A constant as TIA Portal writes it: a Real always has a point.
pub(super) fn double_text(data_type: NumType, a: &Address) -> String {
    if data_type != NumType::Real {
        return data_type.constant_text(a);
    }
    let text = format!("{:?}", f32::from_bits(data_type.constant_bits(a)));
    match text.split_once('e') {
        Some((number, power)) if !number.contains('.') => format!("{number}.0e{power}"),
        _ => text,
    }
}
