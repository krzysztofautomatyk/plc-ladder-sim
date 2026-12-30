//! Words of a network to its elements.

use super::*;
use std::collections::BTreeMap;

impl Reader<'_> {
    fn peek(&self) -> Option<&Token> {
        self.tokens.get(self.next).map(|(_, token)| token)
    }

    pub(super) fn column(&self) -> usize {
        self.tokens.get(self.next).map_or(self.end, |(at, _)| *at)
    }

    fn fail<T>(&self, message: impl Into<String>) -> Parsed<T> {
        Err(NotationError {
            column: self.column(),
            message: message.into(),
        })
    }

    fn take(&mut self, token: &Token) -> bool {
        let found = self.peek() == Some(token);
        if found {
            self.next += 1;
        }
        found
    }

    fn need(&mut self, token: &Token, text: &str) -> Parsed<()> {
        if self.take(token) {
            return Ok(());
        }
        self.fail(format!("expected `{text}`"))
    }

    pub(super) fn id(&mut self) -> String {
        self.ids += 1;
        format!("{}_{}", self.prefix, self.ids)
    }

    pub(super) fn network(&mut self) -> Parsed<Network> {
        let mut or_branches = Vec::new();
        let mut elements = Vec::new();
        let is_true = matches!(self.peek(), Some(Token::Word(w)) if w.eq_ignore_ascii_case("true"));
        if is_true {
            self.next += 1;
        } else if self.peek() != Some(&Token::Arrow) {
            elements = self.series(false)?;
            // The editor keeps a group in the first place apart from the others.
            if let Some(LadderElement::ParallelGroup { .. }) = elements.first() {
                if let LadderElement::ParallelGroup { branches, .. } = elements.remove(0) {
                    or_branches = branches;
                }
            }
        }
        if self.take(&Token::Arrow) {
            loop {
                let output = self.output()?;
                elements.push(output);
                if !self.take(&Token::Comma) {
                    break;
                }
            }
        } else if !elements
            .iter()
            .chain(or_branches.iter().flatten())
            .any(acts)
        {
            return self.fail("the network does nothing: add `-> Q0` or another output");
        }
        if self.next < self.tokens.len() {
            return self.fail("expected `&`, `->`, `,` or the end of the network");
        }
        Ok(Network {
            or_branches,
            elements,
        })
    }

    pub(super) fn series(&mut self, in_group: bool) -> Parsed<Vec<LadderElement>> {
        let mut elements = vec![self.item(in_group)?];
        while self.take(&Token::And) {
            elements.push(self.item(in_group)?);
        }
        Ok(elements)
    }

    fn item(&mut self, in_group: bool) -> Parsed<LadderElement> {
        if self.peek() == Some(&Token::Open) {
            if in_group {
                return self.fail(
                    "a group inside a group cannot be drawn; put the inner one into a network \
                     of its own that sets a marker, for example `(I1 | I2) -> M10`",
                );
            }
            self.next += 1;
            let id = self.id();
            let mut branches = vec![self.series(true)?];
            while self.take(&Token::Or) {
                branches.push(self.series(true)?);
            }
            self.need(&Token::Close, ")")?;
            return Ok(LadderElement::ParallelGroup { id, branches });
        }
        if self.take(&Token::Not) {
            let address = self.address()?;
            return Ok(LadderElement::ContactNc {
                id: self.id(),
                address,
            });
        }
        if let Some(name) = self.function() {
            return self.block(&name);
        }
        let first = self.address()?;
        if let Some(Token::Compare(op)) = self.peek().cloned() {
            self.next += 1;
            let second = self.address()?;
            return Ok(LadderElement::Compare {
                id: self.id(),
                op,
                a: first,
                b: second,
                data_type: NumType::Word,
            });
        }
        if self.peek() == Some(&Token::Or) && !in_group {
            return self.fail("put parallel branches in parentheses: `(a | b)`");
        }
        Ok(LadderElement::ContactNo {
            id: self.id(),
            address: first,
        })
    }

    /// The name of a call, `NAME(`, without taking it.
    fn function(&self) -> Option<String> {
        match (self.peek(), self.tokens.get(self.next + 1)) {
            (Some(Token::Word(name)), Some((_, Token::Open))) => Some(name.to_uppercase()),
            _ => None,
        }
    }

    fn output(&mut self) -> Parsed<LadderElement> {
        if self.take(&Token::Not) {
            let address = self.writable()?;
            return Ok(LadderElement::CoilNegated {
                id: self.id(),
                address,
            });
        }
        let Some(name) = self.function() else {
            let address = self.writable()?;
            return Ok(LadderElement::Coil {
                id: self.id(),
                address,
            });
        };
        if name != "SET" && name != "RESET" {
            let (bare, _) = split_types(&name);
            if matches!(bare, "MOVE" | "CONV") || math(bare).is_some() || function(bare).is_some() {
                return self.block(&name);
            }
            return self.fail(format!(
                "`{name}` goes before `->`; after it stand coils, SET, RESET, MOVE and math"
            ));
        }
        self.next += 2;
        let address = self.writable()?;
        self.need(&Token::Close, ")")?;
        let id = self.id();
        Ok(match name.as_str() {
            "SET" => LadderElement::CoilSet { id, address },
            _ => LadderElement::CoilReset { id, address },
        })
    }

    pub(super) fn block(&mut self, name: &str) -> Parsed<LadderElement> {
        let (name, types) = split_types(name);
        let comparison = COMPARE_NAMES.iter().find(|(known, _)| *known == name);
        let typed = match (name, types.len()) {
            ("CONV", 2) => true,
            ("CONV", _) => return self.fail("write both types, as in `CONV.INT.REAL(IW4, R10)`"),
            ("MOVE", 0 | 1) => true,
            (name, 0 | 1) if math(name).is_some() || function(name).is_some() => true,
            (_, 1) => comparison.is_some(),
            (_, 0) => false,
            _ => return self.fail(format!("`{name}` does not have so many types")),
        };
        if !types.is_empty() && !typed {
            return self.fail(format!("`{name}` has no type"));
        }
        let mut known_types = Vec::new();
        for name in &types {
            match NumType::by_name(name) {
                Some(t) => known_types.push(t),
                None => {
                    return self.fail(format!("`{name}` is no type; use WORD, INT, DINT or REAL"))
                }
            }
        }
        let data_type = known_types.first().copied().unwrap_or_default();
        if matches!(name, "SET" | "RESET") {
            return self.fail(format!("`{name}` is an output: write it after `->`"));
        }
        let known = matches!(
            name,
            "P" | "N"
                | "TON"
                | "TOF"
                | "RTO"
                | "CTU"
                | "CTD"
                | "TP"
                | "CTUD"
                | "CONV"
                | "MOVE"
                | "P_TRIG"
                | "N_TRIG"
                | "SR"
                | "RS"
        ) || math(name).is_some()
            || function(name).is_some()
            || (typed && comparison.is_some());
        if !known {
            return self.fail(format!("there is no block `{name}`"));
        }
        self.next += 2;
        let element = match name {
            "P" => LadderElement::ContactRising {
                address: self.address()?,
                id: self.id(),
            },
            "N" => LadderElement::ContactFalling {
                address: self.address()?,
                id: self.id(),
            },
            "MOVE" => {
                let source = self.value(data_type)?;
                self.need(&Token::Comma, ",")?;
                let dest = self.writable()?;
                LadderElement::Move {
                    id: self.id(),
                    source,
                    dest,
                    data_type,
                }
            }
            "CONV" => {
                let source = self.value(data_type)?;
                self.need(&Token::Comma, ",")?;
                let dest = self.writable()?;
                LadderElement::Convert {
                    id: self.id(),
                    from: data_type,
                    to: known_types.get(1).copied().unwrap_or_default(),
                    source,
                    dest,
                }
            }
            "P_TRIG" | "N_TRIG" => LadderElement::Edge {
                id: self.id(),
                op: match name {
                    "P_TRIG" => EdgeOp::P,
                    _ => EdgeOp::N,
                },
            },
            "SR" | "RS" => {
                let address = self.writable()?;
                let (op, key) = match name {
                    "SR" => (BistableOp::Sr, "reset"),
                    _ => (BistableOp::Rs, "set"),
                };
                self.need(&Token::Comma, ",")?;
                self.key(name, key)?;
                LadderElement::Bistable {
                    id: self.id(),
                    op,
                    address,
                    other_address: self.address()?,
                }
            }
            _ if math(name).is_some() => {
                let a = self.value(data_type)?;
                self.need(&Token::Comma, ",")?;
                let b = self.value(data_type)?;
                self.need(&Token::Comma, ",")?;
                let dest = self.writable()?;
                LadderElement::Math {
                    id: self.id(),
                    op: math(name).unwrap_or(MathOp::Add),
                    a,
                    b,
                    dest,
                    data_type,
                }
            }
            _ if function(name).is_some() => {
                let op = function(name).unwrap_or(FnOp::Limit);
                let [of_a, of_b, of_c, _] = op.types(data_type);
                let a = match op {
                    FnOp::Sel => self.address()?,
                    _ => self.value(of_a)?,
                };
                self.need(&Token::Comma, ",")?;
                let b = self.value(of_b)?;
                self.need(&Token::Comma, ",")?;
                let c = self.value(of_c)?;
                self.need(&Token::Comma, ",")?;
                let dest = self.writable()?;
                let mut d = None;
                if op == FnOp::Mux && self.take(&Token::Comma) {
                    self.key(name, "else")?;
                    d = Some(self.value(data_type)?);
                }
                LadderElement::Function {
                    id: self.id(),
                    op,
                    a,
                    b,
                    c,
                    d,
                    dest,
                    data_type,
                }
            }
            _ if typed => {
                let a = self.value(data_type)?;
                self.need(&Token::Comma, ",")?;
                let b = self.value(data_type)?;
                LadderElement::Compare {
                    id: self.id(),
                    op: comparison.map_or(CmpOp::Eq, |(_, op)| *op),
                    a,
                    b,
                    data_type,
                }
            }
            _ => self.instance(name)?,
        };
        self.need(&Token::Close, ")")?;
        Ok(element)
    }

    /// `reset=` and the like, where only one name can stand.
    fn key(&mut self, block: &str, name: &str) -> Parsed<()> {
        match self.peek() {
            Some(Token::Word(word)) if word.eq_ignore_ascii_case(name) => self.next += 1,
            _ => return self.fail(format!("{block} takes {name}= here")),
        }
        self.need(&Token::Assign, "=")
    }

    /// A timer or a counter: number, preset and the named addresses.
    fn instance(&mut self, name: &str) -> Parsed<LadderElement> {
        let timer = matches!(name, "TON" | "TOF" | "TP" | "RTO");
        let (letter, base) = match timer {
            true => ("T", TIMER_HR_BASE),
            false => ("C", COUNTER_HR_BASE),
        };
        let number = match self.peek() {
            Some(Token::Word(word)) => word
                .to_ascii_uppercase()
                .strip_prefix(letter)
                .filter(|rest| !rest.starts_with('V'))
                .and_then(|_| parse_address(word))
                .map(|a| (a.index - base) / 2),
            _ => None,
        };
        let Some(number) = number else {
            return self.fail(format!(
                "{name} starts with its number, {letter}0 to {letter}255"
            ));
        };
        self.next += 1;
        self.need(&Token::Comma, ",")?;
        let preset = match self.peek() {
            Some(&Token::Number(value, is_time)) if timer || !is_time => value,
            _ if timer => return self.fail("expected a time such as 500ms or 2s"),
            _ => return self.fail("expected a count such as 5"),
        };
        let too_large = !timer && preset > u32::from(u16::MAX);
        if preset == 0 || too_large {
            return self.fail("the preset must be at least 1, and a count at most 65535");
        }
        self.next += 1;
        // The named addresses, in the order in which the message tells them.
        let names: &[&str] = match name {
            "RTO" | "CTU" => &["reset", "done"],
            "CTD" => &["load", "done"],
            "CTUD" => &["down", "reset", "load", "done", "zero"],
            _ => &["done"],
        };
        let mut given: BTreeMap<&str, Address> = BTreeMap::new();
        while self.take(&Token::Comma) {
            let key = match self.peek() {
                Some(Token::Word(word)) => word.to_lowercase(),
                _ => String::new(),
            };
            let Some(key) = names.iter().copied().find(|known| **known == key) else {
                let names: Vec<String> = names.iter().map(|n| format!("{n}=")).collect();
                return self.fail(format!("{name} takes {} here", names.join(" or ")));
            };
            if given.contains_key(key) {
                return self.fail(format!("`{key}` is given twice"));
            }
            self.next += 1;
            self.need(&Token::Assign, "=")?;
            let address = match key {
                "done" | "zero" => self.writable()?,
                _ => self.address()?,
            };
            given.insert(key, address);
        }
        if name == "CTD" && !given.contains_key("load") {
            return self.fail("CTD counts only after `load=` was on once; give it an address");
        }
        if name == "CTUD" && !given.contains_key("down") {
            return self.fail("CTUD needs `down=`, the bit that counts down; else use CTU");
        }
        let id = self.id();
        let (done_address, index) = (given.remove("done"), number);
        let mut input = |key: &str| given.remove(key);
        Ok(match name {
            "TON" => LadderElement::Ton {
                id,
                preset_ms: preset,
                timer_index: index,
                done_address,
            },
            "TOF" => LadderElement::Tof {
                id,
                preset_ms: preset,
                timer_index: index,
                done_address,
            },
            "TP" => LadderElement::Tp {
                id,
                preset_ms: preset,
                timer_index: index,
                done_address,
            },
            "CTUD" => LadderElement::Ctud {
                id,
                preset: preset as u16,
                counter_index: index,
                down_address: input("down"),
                reset_address: input("reset"),
                load_address: input("load"),
                done_address,
                zero_address: input("zero"),
            },
            "RTO" => LadderElement::Rto {
                id,
                preset_ms: preset,
                timer_index: index,
                done_address,
                reset_address: input("reset"),
            },
            "CTU" => LadderElement::Ctu {
                id,
                preset: preset as u16,
                counter_index: index,
                done_address,
                reset_address: input("reset"),
            },
            _ => LadderElement::Ctd {
                id,
                preset: preset as u16,
                counter_index: index,
                done_address,
                load_address: input("load"),
            },
        })
    }

    /// An operand of a box with a number type: an address, or a constant of the type.
    fn value(&mut self, data_type: NumType) -> Parsed<Address> {
        let text = match self.peek() {
            Some(Token::Number(n, false)) if !data_type.is_word() => n.to_string(),
            Some(Token::Decimal(text)) if !data_type.is_word() => text.clone(),
            _ => return self.address(),
        };
        let Some(constant) = data_type.parse_constant(&text) else {
            return self.fail(format!("{} has no constant {text}", data_type.name()));
        };
        self.next += 1;
        Ok(constant)
    }

    pub(super) fn address(&mut self) -> Parsed<Address> {
        let word = match self.peek() {
            Some(Token::Word(word)) => word.clone(),
            Some(&Token::Number(value, false)) => match u16::try_from(value) {
                Ok(index) => {
                    self.next += 1;
                    return Ok(Address {
                        area: MemArea::Constant,
                        index,
                        bit: None,
                        high: None,
                    });
                }
                Err(_) => return self.fail("a constant is at most 65535"),
            },
            Some(Token::Decimal(_)) => {
                return self.fail("a word is a whole number from 0; name a type, as in `ADD.REAL`")
            }
            Some(Token::Number(..)) => {
                return self.fail("a time stands only in a timer; give the number of ms")
            }
            _ => return self.fail("expected an address such as I0 or the name of a tag"),
        };
        match parse_address(&word).or_else(|| (self.resolve)(&word)) {
            Some(address) => {
                self.next += 1;
                Ok(address)
            }
            None => self.fail(format!(
                "`{word}` is neither an address nor the name of a tag"
            )),
        }
    }

    /// An address that a program may write.
    fn writable(&mut self) -> Parsed<Address> {
        let start = self.next;
        let address = self.address()?;
        let name = format_address(&address);
        if address.area == MemArea::Constant {
            self.next = start;
            return self.fail(format!("nothing can be written to the constant {name}"));
        }
        if address.area == MemArea::InputReg || name.starts_with(['T', 'C']) {
            self.next = start;
            return self.fail(format!(
                "{name} belongs to the controller; write to R, MR, M or Q"
            ));
        }
        Ok(address)
    }
}

/// `ADD.REAL` is ADD with the type REAL.
fn math(name: &str) -> Option<MathOp> {
    let found = MathOp::ALL.iter().find(|(known, _)| *known == name);
    found.map(|(_, op)| *op)
}

fn function(name: &str) -> Option<FnOp> {
    let found = FnOp::ALL.iter().find(|(known, _)| *known == name);
    found.map(|(_, op)| *op)
}

fn split_types(name: &str) -> (&str, Vec<&str>) {
    let mut parts = name.split('.');
    (parts.next().unwrap_or_default(), parts.collect())
}
