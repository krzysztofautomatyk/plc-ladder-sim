//! Parts and wires of one network to elements.

use super::*;

// ---------------------------------------------------------------------------
// A network
// ---------------------------------------------------------------------------

type Pin = (u32, String);

#[derive(Debug, Clone)]
pub(super) enum Operand {
    Address(Address, bool),
    /// Two registers with one number.
    Double(Address, NumType),
    Literal(String),
    Time(u32),
    /// Why the editor cannot use it; no harm where nothing reads it.
    Unknown(String),
}

pub(super) struct Part {
    pub(super) name: String,
    pub(super) negated: bool,
    pub(super) count: usize,
    pub(super) data_type: String,
    /// What CONVERT makes.
    pub(super) to: String,
    pub(super) instance: Option<(bool, u16)>,
}

pub(super) struct Network {
    pub(super) prefix: String,
    parts: HashMap<u32, Part>,
    /// Operand at an input or output pin of a part.
    operands: HashMap<Pin, Operand>,
    /// Pins that take power from a source; the rail is `(0, "")`.
    power: HashMap<Pin, Vec<Pin>>,
    seen: BTreeSet<u32>,
    pub(super) ids: usize,
}

pub(super) type Read<T> = Result<T, String>;

const COILS: [&str; 3] = ["Coil", "SCoil", "RCoil"];

const BOXES: [&str; 6] = ["Move", "Add", "Sub", "Mul", "Div", "Convert"];

const COMPARES: [&str; 6] = ["Eq", "Ne", "Gt", "Ge", "Lt", "Le"];

/// `Int` counts below zero; `UInt`, `Word` and `Time` are plain words here.
fn number_type(name: &str) -> NumType {
    match name {
        "Int" => NumType::Int,
        "DInt" => NumType::DInt,
        "Real" => NumType::Real,
        _ => NumType::Word,
    }
}

/// Whether a box can calculate with it here.
fn is_number(name: &str) -> bool {
    is_16_bit(name) || matches!(name, "DInt" | "Real")
}

fn uid(node: &Node) -> Read<u32> {
    let id = node.attr("UId").and_then(|id| id.parse().ok());
    id.ok_or_else(|| "a part has no number".to_string())
}
impl Network {
    pub(super) fn read(source: &Node, project: &Importer, prefix: &str) -> Read<Self> {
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

    pub(super) fn id(&mut self) -> String {
        self.ids += 1;
        format!("{}_{}", self.prefix, self.ids)
    }

    pub(super) fn part(&self, id: u32) -> Read<&Part> {
        self.parts
            .get(&id)
            .ok_or_else(|| "a part is missing".into())
    }

    pub(super) fn rung(mut self) -> Read<(Vec<Vec<LadderElement>>, Vec<LadderElement>)> {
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
                Some(_) if self.part(next.0)?.name == "CTUD" => (next.0, "QU".to_string()),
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

    pub(super) fn group(&mut self, starts: &[Pin]) -> Read<(LadderElement, u32)> {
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

    pub(super) fn bit(&self, id: u32, pin: &str) -> Read<Address> {
        match self.operand(id, pin)? {
            Operand::Address(a, true) => Ok(a.clone()),
            _ => Err(format!("{pin} is not a bit that the editor knows")),
        }
    }

    /// An input that may be left open.
    pub(super) fn input(&self, id: u32, pin: &str) -> Read<Option<Address>> {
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

    pub(super) fn word(&self, id: u32, pin: &str, data_type: &str) -> Read<Address> {
        let constant = |index| Address {
            area: MemArea::Constant,
            index,
            bit: None,
            high: None,
        };
        match self.operand(id, pin)? {
            Operand::Address(a, false) => Ok(a.clone()),
            Operand::Address(..) => Err(format!("{pin} is a bit")),
            Operand::Double(..) => Err(format!("{pin} is a number of 32 bits")),
            Operand::Time(ms) => u16::try_from(*ms)
                .map(constant)
                .map_err(|_| "it compares with a time above 65 s".to_string()),
            Operand::Unknown(reason) => Err(reason.clone()),
            Operand::Literal(text) => {
                // A number that 16 bits do not hold has no place here.
                let kind = if data_type == "Int" {
                    DataType::Int
                } else {
                    DataType::Word
                };
                // MOVE does not say its type; a number below zero does.
                let value = bits_of(text, kind).or_else(|| bits_of(text, DataType::Int));
                value
                    .map(constant)
                    .ok_or_else(|| format!("the simulator has no constant {text}"))
            }
        }
    }

    /// An operand of a box that works on `data_type`.
    fn number(&self, id: u32, pin: &str, data_type: &str) -> Read<Address> {
        let kind = number_type(data_type);
        if !kind.is_double() {
            return self.word(id, pin, data_type);
        }
        match self.operand(id, pin)? {
            Operand::Double(a, own) if *own == kind => Ok(a.clone()),
            Operand::Literal(text) => double_of(text, kind).ok_or_else(|| {
                format!("the simulator has no constant {text} of the type {data_type}")
            }),
            _ => Err(format!("{pin} has another type than the box, {data_type}")),
        }
    }

    /// MOVE does not say its type, but where it writes to has one.
    fn moved(&self, id: u32) -> Read<&'static str> {
        Ok(match self.operand(id, "out1")? {
            Operand::Double(_, NumType::Real) => "Real",
            Operand::Double(..) => "DInt",
            _ => "Word",
        })
    }

    /// The bit that `QD` of a counter goes to, if it goes to one coil and nowhere else.
    fn zero(&mut self, id: u32) -> Read<Option<Address>> {
        let source = (id, "QD".to_string());
        if self.operands.contains_key(&source) {
            return Err("QD of CTUD is written to an operand".into());
        }
        let Some(sinks) = self.power.get(&source).cloned() else {
            return Ok(None);
        };
        let [(coil, _)] = sinks.as_slice() else {
            return Err("QD of CTUD goes to more than one coil".into());
        };
        let part = self.part(*coil)?;
        let behind = self.power.contains_key(&(*coil, "out".to_string()));
        if part.name != "Coil" || part.negated || behind {
            return Err("QD of CTUD goes to more than one coil".into());
        }
        let address = self.bit(*coil, "operand")?;
        self.seen.insert(*coil);
        Ok(Some(address))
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
            "TON" | "TOF" | "TP" | "TONR" => "IN",
            "CTU" | "CTUD" => "CU",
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
            if name == "CTUD" {
                let zero_address = self.zero(id)?;
                return Ok(LadderElement::Ctud {
                    id: element_id,
                    preset: self.preset(id)?,
                    counter_index: number,
                    down_address: self.input(id, "CD")?,
                    reset_address: self.input(id, "R")?,
                    load_address: self.input(id, "LD")?,
                    done_address: None,
                    zero_address,
                });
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
            "Move" if part.count <= 1 => {
                let kind = self.moved(id)?;
                LadderElement::Move {
                    id: element_id,
                    source: self.number(id, "in", kind)?,
                    dest: self.number(id, "out1", kind)?,
                    data_type: number_type(kind),
                }
            }
            "Convert" if is_number(data_type) && is_number(&part.to) => LadderElement::Convert {
                id: element_id,
                from: number_type(data_type),
                to: number_type(&part.to),
                source: self.number(id, "in", data_type)?,
                dest: self.number(id, "out", &part.to)?,
            },
            "Add" | "Sub" | "Mul" | "Div" if two && is_number(data_type) => LadderElement::Math {
                id: element_id,
                op: match name {
                    "Add" => MathOp::Add,
                    "Sub" => MathOp::Sub,
                    "Mul" => MathOp::Mul,
                    _ => MathOp::Div,
                },
                a: self.number(id, "in1", data_type)?,
                b: self.number(id, "in2", data_type)?,
                dest: self.number(id, "out", data_type)?,
                data_type: number_type(data_type),
            },
            _ if COMPARES.contains(&name) && (is_number(data_type) || data_type == "Time") => {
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
                    a: self.number(id, "in1", data_type)?,
                    b: self.number(id, "in2", data_type)?,
                    data_type: number_type(data_type),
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

    fn preset(&self, id: u32) -> Read<u16> {
        match self.word(id, "PV", "Int")? {
            a if a.area == MemArea::Constant && a.index > 0 => Ok(a.index),
            _ => Err("the count PV is not a constant above 0".to_string()),
        }
    }

    pub(super) fn block(
        &self,
        id: u32,
        element_id: String,
        name: &str,
        number: u16,
    ) -> Read<LadderElement> {
        let preset_ms = || match self.operand(id, "PT")? {
            Operand::Time(ms) => Ok(*ms),
            _ => Err("the time PT is not a constant".to_string()),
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
            "TP" => LadderElement::Tp {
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
                preset: self.preset(id)?,
                counter_index: number,
                done_address: None,
                reset_address: self.input(id, "R")?,
            },
            "CTD" => LadderElement::Ctd {
                id: element_id,
                preset: self.preset(id)?,
                counter_index: number,
                done_address: None,
                load_address: self.input(id, "LD")?,
            },
            _ => return Err(format!("the editor has no {name}")),
        })
    }
}
