//! Contacts and blocks of a diagram as elements of a network.

use super::variables::literal;
use super::*;

impl Reader {
    pub(super) fn expression(&self, d: &Diagram, id: u32, pin: &str) -> Way<Option<String>> {
        let feeds = d.feeds(id, pin);
        let Some(source) = feeds.first() else {
            return Ok(None);
        };
        let node = d.nodes.get(&source.id).copied();
        let only = feeds.len() == 1;
        // A single contact at the rail is the bit itself.
        let plain = |n: &Node| {
            n.name == "contact"
                && n.attr("negated") != Some("true")
                && n.attr("edge").unwrap_or("none") == "none"
                && d.power(source.id).iter().all(|s| s.id == RAIL)
        };
        let text = match node {
            Some(n) if only && n.name == "inVariable" && n.attr("negated") != Some("true") => {
                n.child("expression")
            }
            Some(n) if only && plain(n) => n.child("variable"),
            _ => return Err(format!("{pin} gets the result of other elements")),
        };
        Ok(text.map(|t| t.text.trim().to_string()))
    }

    pub(super) fn need(&self, d: &Diagram, id: u32, pin: &str) -> Way<String> {
        let found = self.expression(d, id, pin)?;
        found.ok_or_else(|| format!("{pin} is not connected"))
    }

    pub(super) fn input(&self, d: &Diagram, id: u32, pin: &str) -> Way<Option<Address>> {
        self.expression(d, id, pin)?
            .map(|t| self.bit(&t))
            .transpose()
    }

    /// The variables that an output is written to.
    pub(super) fn outputs(&self, d: &Diagram, id: u32, pin: &str) -> Way<Vec<String>> {
        let mut out = Vec::new();
        for other in &d.order {
            let from = d.feeds(*other, "");
            let hit = from.iter().any(|s| s.id == id && s.pin == pin);
            if hit && d.kind(*other) == "outVariable" {
                if from.len() > 1 {
                    return Err(format!("{pin} is joined with other lines"));
                }
                let node = d.nodes.get(other).and_then(|n| n.child("expression"));
                out.extend(node.map(|n| n.text.trim().to_string()));
            }
        }
        Ok(out)
    }

    pub(super) fn output_bit(&self, d: &Diagram, id: u32, pin: &str) -> Way<Option<Address>> {
        let all = self.outputs(d, id, pin)?;
        if all.len() > 1 {
            return Err(format!("{pin} goes to more than one variable"));
        }
        all.first().map(|t| self.bit(t)).transpose()
    }

    /// The type of the numbers of a box: that of its variables, which have to agree.
    pub(super) fn common_type(&self, texts: &[&str]) -> Way<NumType> {
        let mut found: Option<NumType> = None;
        for text in texts {
            if let Ok((_, of)) = self.address(text) {
                let of = number_type(of);
                if found.is_some_and(|f| f != of) {
                    return Err("its variables have different types".into());
                }
                found = Some(of);
            }
        }
        let real = texts.iter().any(|t| t.contains('.') || t.contains("REAL#"));
        Ok(found.unwrap_or(if real { NumType::Real } else { NumType::Int }))
    }

    pub(super) fn number(&self, text: &str, of: NumType) -> Way<Address> {
        if let Ok((a, own)) = self.address(text) {
            return match own != DataType::Bool && number_type(own) == of {
                true => Ok(a),
                false => Err(format!("{text} has another type than the block")),
            };
        }
        literal(text, of).ok_or_else(|| format!("{text} is no {} value", of.name()))
    }

    // -- elements ------------------------------------------------------------------

    pub(super) fn timer_or_counter(
        &mut self,
        d: &Diagram,
        id: u32,
        kind: &str,
    ) -> Way<LadderElement> {
        let node = d.nodes.get(&id).copied();
        let name = node
            .and_then(|n| n.attr("instanceName"))
            .unwrap_or_default();
        let timer = TIMERS.contains(&kind);
        let number = match self.find(name) {
            Some(Variable::Block(t, n)) if *t == timer => *n,
            _ => return Err(format!("the block {name} is not declared")),
        };
        let preset = self.need(d, id, if timer { "PT" } else { "PV" })?;
        let wrong = || format!("{preset} is not a constant that can stand here");
        let own = self.id();
        if timer {
            let preset_ms = milliseconds(&preset).filter(|n| *n > 0).ok_or_else(wrong)?;
            let done_address = self.output_bit(d, id, "Q")?;
            return Ok(match kind {
                "TON" => LadderElement::Ton {
                    id: own,
                    preset_ms,
                    timer_index: number,
                    done_address,
                },
                "TOF" => LadderElement::Tof {
                    id: own,
                    preset_ms,
                    timer_index: number,
                    done_address,
                },
                "TP" => LadderElement::Tp {
                    id: own,
                    preset_ms,
                    timer_index: number,
                    done_address,
                },
                _ => LadderElement::Rto {
                    id: own,
                    preset_ms,
                    timer_index: number,
                    done_address,
                    reset_address: self.input(d, id, "R")?,
                },
            });
        }
        let count = preset
            .rsplit('#')
            .next()
            .and_then(|n| n.parse::<u16>().ok());
        let preset = count.filter(|n| *n > 0).ok_or_else(wrong)?;
        Ok(match kind {
            "CTU" => LadderElement::Ctu {
                id: own,
                preset,
                counter_index: number,
                done_address: self.output_bit(d, id, "Q")?,
                reset_address: self.input(d, id, "R")?,
            },
            "CTD" => LadderElement::Ctd {
                id: own,
                preset,
                counter_index: number,
                done_address: self.output_bit(d, id, "Q")?,
                load_address: self.input(d, id, "LD")?,
            },
            _ => LadderElement::Ctud {
                id: own,
                preset,
                counter_index: number,
                down_address: self.input(d, id, "CD")?,
                reset_address: self.input(d, id, "R")?,
                load_address: self.input(d, id, "LD")?,
                done_address: self.output_bit(d, id, "QU")?,
                zero_address: self.output_bit(d, id, "QD")?,
            },
        })
    }

    pub(super) fn calculation(&mut self, d: &Diagram, id: u32, kind: &str) -> Way<LadderElement> {
        let own = self.id();
        let mut dests = self.outputs(d, id, "OUT")?;
        dests.extend(self.outputs(d, id, "")?);
        let [dest] = dests.as_slice() else {
            return Err("its result has to go to one variable".into());
        };
        if let Some((from, to)) = kind.split_once("_TO_") {
            let (Some(from), Some(to)) = (NumType::by_name(from), NumType::by_name(to)) else {
                return Err(format!("the conversion {kind} does not exist here"));
            };
            return Ok(LadderElement::Convert {
                id: own,
                from,
                to,
                source: self.number(&self.need(d, id, "IN")?, from)?,
                dest: self.number(dest, to)?,
            });
        }
        if kind == "MOVE" {
            let source = self.need(d, id, "IN")?;
            let data_type = self.common_type(&[&source, dest])?;
            return Ok(LadderElement::Move {
                id: own,
                source: self.number(&source, data_type)?,
                dest: self.number(dest, data_type)?,
                data_type,
            });
        }
        if let Some((_, op)) = MathOp::ALL.iter().find(|(name, _)| *name == kind) {
            let shifts = matches!(op, MathOp::Shl | MathOp::Shr | MathOp::Rol | MathOp::Ror);
            let (first, second) = if shifts { ("IN", "N") } else { ("IN1", "IN2") };
            let (a, b) = (self.need(d, id, first)?, self.need(d, id, second)?);
            if !d.feeds(id, "IN3").is_empty() {
                return Err("it has more than two inputs".into());
            }
            let data_type = self.common_type(&[&a, &b, dest])?;
            return Ok(LadderElement::Math {
                id: own,
                op: *op,
                a: self.number(&a, data_type)?,
                b: self.number(&b, data_type)?,
                dest: self.number(dest, data_type)?,
                data_type,
            });
        }
        let Some((_, op)) = FnOp::ALL.iter().find(|(name, _)| *name == kind) else {
            return Err(format!("the block {kind} does not exist here"));
        };
        let pins = match op {
            FnOp::Limit => ["MN", "IN", "MX"],
            FnOp::Sel => ["G", "IN0", "IN1"],
            FnOp::Mux => ["K", "IN0", "IN1"],
            FnOp::NormX | FnOp::ScaleX => ["MIN", "VALUE", "MAX"],
        };
        if !d.feeds(id, "IN2").is_empty() {
            return Err("it has more than two inputs to choose from".into());
        }
        let [a, b, c] = pins.map(|pin| self.need(d, id, pin));
        let (a, b, c) = (a?, b?, c?);
        let data_type = match op {
            FnOp::NormX => self.common_type(&[&a, &b, &c])?,
            FnOp::ScaleX => self.common_type(&[&a, &c, dest])?,
            FnOp::Limit => self.common_type(&[&a, &b, &c, dest])?,
            FnOp::Sel | FnOp::Mux => self.common_type(&[&b, &c, dest])?,
        };
        let [of_a, of_b, of_c, of_dest] = op.types(data_type);
        let other = self.expression(d, id, "ELSE")?;
        Ok(LadderElement::Function {
            id: own,
            op: *op,
            a: match op {
                FnOp::Sel => self.bit(&a)?,
                _ => self.number(&a, of_a)?,
            },
            b: self.number(&b, of_b)?,
            c: self.number(&c, of_c)?,
            d: other.map(|o| self.number(&o, data_type)).transpose()?,
            dest: self.number(dest, of_dest)?,
            data_type,
        })
    }

    pub(super) fn compare(&mut self, d: &Diagram, id: u32, op: CmpOp) -> Way<LadderElement> {
        let (a, b) = (self.need(d, id, "IN1")?, self.need(d, id, "IN2")?);
        let data_type = self.common_type(&[&a, &b])?;
        Ok(LadderElement::Compare {
            id: self.id(),
            op,
            a: self.number(&a, data_type)?,
            b: self.number(&b, data_type)?,
            data_type,
        })
    }

    /// The element for a node of a line.
    pub(super) fn element(&mut self, d: &Diagram, id: u32) -> Way<Vec<LadderElement>> {
        let node = d.nodes.get(&id).copied().ok_or("a line leads to nothing")?;
        let variable = || {
            let text = node.child("variable").map(|v| v.text.trim());
            text.ok_or("a contact has no variable")
        };
        if node.name == "contact" {
            let address = self.bit(variable()?)?;
            let not = node.attr("negated") == Some("true");
            let id = self.id();
            return Ok(vec![match (node.attr("edge").unwrap_or("none"), not) {
                ("none", false) => LadderElement::ContactNo { id, address },
                ("none", true) => LadderElement::ContactNc { id, address },
                ("rising", false) => LadderElement::ContactRising { id, address },
                ("falling", false) => LadderElement::ContactFalling { id, address },
                _ => return Err("a negated contact with an edge does not exist here".into()),
            }]);
        }
        let kind = d.block(id);
        let kind = kind.as_str();
        if let Some((_, op)) = COMPARE.iter().find(|(name, _)| *name == kind) {
            return Ok(vec![self.compare(d, id, *op)?]);
        }
        let one = match kind {
            "" => return Err(format!("{} cannot stand in a line", node.name)),
            // The other input is a condition of its own, in series with the first.
            "AND" if d.feeds(id, "EN").is_empty() => {
                let mut out = Vec::new();
                let other = d.feeds(id, "IN2");
                if !d.feeds(id, "IN3").is_empty() {
                    return Err("AND has more than two inputs".into());
                }
                self.series(d, &other, RAIL, &mut out)?;
                return Ok(out);
            }
            "R_TRIG" | "F_TRIG" => LadderElement::Edge {
                id: self.id(),
                op: if kind == "R_TRIG" {
                    EdgeOp::P
                } else {
                    EdgeOp::N
                },
            },
            "RS" | "SR" => {
                let (op, other) = match kind {
                    "RS" => (BistableOp::Sr, "R1"),
                    _ => (BistableOp::Rs, "S1"),
                };
                let address = self.output_bit(d, id, "Q1")?;
                LadderElement::Bistable {
                    id: self.id(),
                    op,
                    address: address.ok_or("its output Q1 has to go to a variable")?,
                    other_address: self.input(d, id, other)?.ok_or("an input is open")?,
                }
            }
            _ if TIMERS.contains(&kind) || COUNTERS.contains(&kind) => {
                self.timer_or_counter(d, id, kind)?
            }
            _ => self.calculation(d, id, kind)?,
        };
        Ok(vec![one])
    }
}
