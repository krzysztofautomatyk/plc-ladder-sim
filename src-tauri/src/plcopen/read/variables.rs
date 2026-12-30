//! Variables of a file and the addresses that they get here.

use super::*;

impl Reader {
    pub(super) fn is_free(&self, a: &Address, double: bool) -> bool {
        let one = |i: u16| !self.taken.contains(&(a.area, i));
        one(a.index) && (!double || one(a.index.saturating_add(1)))
    }

    /// Below the registers of the timers.
    pub(super) fn next(&self, area: MemArea, double: bool) -> Option<Address> {
        let step = if double { 2 } else { 1 };
        (0..TIMER_HR_BASE)
            .step_by(step)
            .map(|i| place(area, i))
            .find(|a| self.is_free(a, double))
    }

    pub(super) fn declare(&mut self, pou: &str, node: &Node) {
        let name = node.attr("name").unwrap_or_default().trim().to_string();
        let kind = node.child("type").and_then(|t| t.children.first());
        let Some(kind) = kind.filter(|_| !name.is_empty()) else {
            return;
        };
        let key = (pou.to_string(), name.to_lowercase());
        if kind.name == "derived" {
            let of = kind.attr("name").unwrap_or_default().to_uppercase();
            let timer = TIMERS.contains(&of.as_str());
            let found = if timer || COUNTERS.contains(&of.as_str()) {
                let used = if timer {
                    &mut self.timers
                } else {
                    &mut self.counters
                };
                // `T3` keeps its number.
                let letter = if timer { ['T', 't'] } else { ['C', 'c'] };
                let own = name.strip_prefix(letter).and_then(|n| n.parse().ok());
                let own = own.filter(|n: &u16| *n < 256 && !used.contains(n));
                let number = own.or_else(|| (0..256).find(|n| !used.contains(n)));
                let Some(number) = number else {
                    return self.say(Level::Error, format!("{name}: there are 256 at most"));
                };
                used.insert(number);
                Variable::Block(timer, number)
            } else if OWN.contains(&of.as_str()) {
                Variable::Own
            } else {
                return self.say(Level::Warning, format!("{name} has the unknown type {of}"));
            };
            self.variables.insert(key, found);
            return;
        }
        let Some(of) = data_type(&kind.name) else {
            return self.say(
                Level::Warning,
                format!("{name} has the type {}, which is not known here", kind.name),
            );
        };
        let bit = of == DataType::Bool;
        let about = documentation(node);
        // Our own files say where it was.
        let (own, comment) = about.split_once(" · ").unwrap_or((&about, ""));
        let own = parse_address(own).filter(|a| a.bit.is_none() && format_address(a) == own);
        let comment = if own.is_some() { comment } else { &about };
        let given = node.attr("address").filter(|a| !a.trim().is_empty());
        let wanted = own.or_else(|| given.and_then(from_iec));
        let fits = |a: &Address| {
            let of_bits = matches!(
                a.area,
                MemArea::Discrete | MemArea::Coil | MemArea::MemoryBit
            );
            of_bits == bit
        };
        let known = wanted.filter(|a| fits(a) && self.is_free(a, of.is_double()));
        let area = if bit {
            MemArea::MemoryBit
        } else {
            MemArea::Holding
        };
        let Some(address) = known.or_else(|| self.next(area, of.is_double())) else {
            return self.say(Level::Error, format!("there is no room for {name}"));
        };
        if let (Some(given), true) = (
            given,
            address.area == area && given.is_some_and(|g| from_iec(g).is_none()),
        ) {
            let here = format_address(&address);
            self.say(
                Level::Warning,
                format!("{name} was at {given}, which does not exist here; it is at {here} now"),
            );
        }
        self.taken.insert((address.area, address.index));
        if of.is_double() {
            self.taken
                .insert((address.area, address.index.saturating_add(1)));
        }
        let start = node.child("initialValue");
        let start = start.and_then(|v| v.child("simpleValue"));
        if let Some(text) = start.and_then(|v| v.attr("value")) {
            self.seed(&address, of, text);
        }
        // A name that is only the address needs no tag.
        if format_address(&address) != name {
            let short: String = name.chars().take(40).collect();
            let mut unique = short.clone();
            let mut n = 1;
            while self
                .project
                .tags
                .iter()
                .any(|t| t.name.eq_ignore_ascii_case(&unique))
            {
                n += 1;
                unique = format!("{}_{n}", short.chars().take(36).collect::<String>());
            }
            self.project.tags.push(PlcSymbol {
                id: format!("tag_po_{}", self.project.tags.len()),
                name: unique,
                area: address.area,
                index: address.index,
                data_type: of,
                comment: comment.trim().to_string(),
                address_display: format_address(&address),
                siemens: None,
            });
        }
        self.variables.insert(key, Variable::At(address, of));
    }

    pub(super) fn seed(&mut self, a: &Address, of: DataType, text: &str) {
        let value = match of {
            DataType::Bool => {
                let on = matches!(text.trim().to_uppercase().as_str(), "TRUE" | "1");
                Some(place(MemArea::Constant, u16::from(on)))
            }
            _ => literal(text, number_type(of)),
        };
        let Some(value) = value else {
            return self.say(
                Level::Warning,
                format!("the start value {text} was not read"),
            );
        };
        let words = match value.high {
            Some(high) => vec![high, value.index],
            None => vec![value.index],
        };
        for (index, value) in (a.index..).zip(words).filter(|(_, v)| *v != 0) {
            self.project.seeds.push(StartValue {
                area: a.area,
                index,
                value,
            });
        }
    }

    pub(super) fn find(&self, name: &str) -> Option<&Variable> {
        let name = name.to_lowercase();
        let own = self.variables.get(&(self.pou.clone(), name.clone()));
        own.or_else(|| self.variables.get(&(String::new(), name)))
    }

    /// `Name`, `Word.3`, `T0.Q`, `%IX0.1`.
    pub(super) fn address(&self, text: &str) -> Way<(Address, DataType)> {
        let text = text.trim();
        let unknown = || format!("the variable {text} is not declared");
        if text.starts_with('%') {
            let a = from_iec(text).ok_or_else(|| format!("{text} does not exist here"))?;
            let bit = matches!(
                a.area,
                MemArea::Discrete | MemArea::Coil | MemArea::MemoryBit
            );
            return Ok((a, if bit { DataType::Bool } else { DataType::Word }));
        }
        if let Some(Variable::At(a, of)) = self.find(text) {
            return Ok((a.clone(), *of));
        }
        let (name, part) = text.rsplit_once('.').ok_or_else(unknown)?;
        match self.find(name) {
            Some(Variable::At(a, _)) => {
                let bit = part.trim_start_matches(['%', 'X', 'x']).parse().ok();
                let bit = bit.filter(|b: &u8| *b < 16).ok_or_else(unknown)?;
                Ok((
                    Address {
                        bit: Some(bit),
                        ..a.clone()
                    },
                    DataType::Bool,
                ))
            }
            Some(Variable::Block(timer, number)) => {
                let base = if *timer {
                    TIMER_HR_BASE
                } else {
                    COUNTER_HR_BASE
                };
                match part.to_uppercase().as_str() {
                    "Q" | "QU" => Ok((
                        place(MemArea::Holding, base + 2 * number + 1),
                        DataType::Bool,
                    )),
                    "ET" | "CV" => Ok((place(MemArea::Holding, base + 2 * number), DataType::Word)),
                    _ => Err(format!("{text} is no value that can be read here")),
                }
            }
            _ => Err(unknown()),
        }
    }

    pub(super) fn bit(&self, text: &str) -> Way<Address> {
        let (a, of) = self.address(text)?;
        match of {
            DataType::Bool => Ok(a),
            _ => Err(format!("{text} is no bit")),
        }
    }
}

/// `5`, `INT#-5`, `16#FF`, `REAL#1.5`.
pub(super) fn literal(text: &str, of: NumType) -> Option<Address> {
    let text = text.trim().replace('_', "");
    let (prefix, value) = text.rsplit_once('#').unwrap_or(("", &text));
    let base = match prefix.rsplit('#').next().unwrap_or_default() {
        "16" => Some(16),
        "8" => Some(8),
        "2" => Some(2),
        _ => None,
    };
    let Some(base) = base else {
        return of.parse_constant(value);
    };
    let bits = u32::from_str_radix(value, base).ok()?;
    match of {
        NumType::Word => of.parse_constant(&bits.to_string()),
        NumType::Int => of.parse_constant(&(u16::try_from(bits).ok()? as i16).to_string()),
        NumType::DInt => of.parse_constant(&(bits as i32).to_string()),
        NumType::Real => None,
    }
}
