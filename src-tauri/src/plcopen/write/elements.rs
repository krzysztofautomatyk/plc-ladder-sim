//! Elements of a network as contacts, coils and blocks of the standard.

use super::*;

impl Writer<'_> {
    pub(super) fn value(&mut self, expression: String) -> Power {
        let id = self.id();
        let children = vec![out(), Node::leaf("expression", &[], &expression)];
        self.put("inVariable", id, &[], children);
        vec![(id, "")]
    }

    pub(super) fn result(&mut self, power: &Power, expression: String) {
        let id = self.id();
        let children = vec![from(power), Node::leaf("expression", &[], &expression)];
        self.put("outVariable", id, &[], children);
    }

    pub(super) fn block(
        &mut self,
        kind: &str,
        instance: Option<&str>,
        inputs: Vec<(&str, Power)>,
        outputs: &[&str],
    ) -> u32 {
        let id = self.id();
        let mut attrs = vec![("typeName", kind)];
        attrs.extend(instance.map(|i| ("instanceName", i)));
        let pin = |name: &str, point: Node| {
            Node::new("variable", &[("formalParameter", name)], vec![point])
        };
        let inputs = inputs.iter().map(|(name, power)| pin(name, from(power)));
        let inputs = Node::new("inputVariables", &[], inputs.collect());
        let both = Node::new("inOutVariables", &[], vec![]);
        let outputs = outputs.iter().map(|name| pin(name, out())).collect();
        let outputs = Node::new("outputVariables", &[], outputs);
        self.put("block", id, &attrs, vec![inputs, both, outputs]);
        id
    }

    pub(super) fn contact(&mut self, a: &Address, attrs: &[(&str, &str)], power: &Power) -> Power {
        let id = self.id();
        let name = self.bit(a);
        let children = vec![from(power), out(), Node::leaf("variable", &[], &name)];
        self.put("contact", id, attrs, children);
        vec![(id, "")]
    }

    pub(super) fn coil(&mut self, a: &Address, attrs: &[(&str, &str)], power: &Power) {
        let id = self.id();
        let name = self.bit(a);
        let children = vec![from(power), out(), Node::leaf("variable", &[], &name)];
        self.put("coil", id, attrs, children);
    }

    /// A bit at an input of a block, straight from the variable.
    pub(super) fn wire(&mut self, a: &Option<Address>) -> Option<Power> {
        let name = self.bit(a.as_ref()?);
        Some(self.value(name))
    }

    pub(super) fn timer(
        &mut self,
        kind: &'static str,
        (number, preset): (u16, u32),
        reset: &Option<Address>,
        done: &Option<Address>,
        power: Power,
    ) -> Power {
        let name = self.instance(format!("T{number}"), kind);
        let mut inputs = vec![("IN", power)];
        if let Some(reset) = self.wire(reset) {
            inputs.push(("R", reset));
        }
        inputs.push(("PT", self.value(format!("T#{preset}ms"))));
        let id = self.block(kind, Some(&name), inputs, &["Q", "ET"]);
        self.done(done, id, "Q");
        vec![(id, "Q")]
    }

    pub(super) fn done(&mut self, done: &Option<Address>, id: u32, pin: &'static str) {
        if let Some(a) = done {
            let name = self.bit(a);
            self.result(&vec![(id, pin)], name);
        }
    }

    /// A function that works only with the power, and the power behind it.
    pub(super) fn function(
        &mut self,
        kind: &str,
        inputs: Vec<(&str, String)>,
        dest: String,
        power: Power,
    ) -> Power {
        let mut all = vec![("EN", power)];
        for (pin, text) in inputs {
            all.push((pin, self.value(text)));
        }
        let id = self.block(kind, None, all, &["ENO", "OUT"]);
        self.result(&vec![(id, "OUT")], dest);
        vec![(id, "ENO")]
    }

    pub(super) fn series(&mut self, elements: &[LadderElement], mut power: Power) -> Power {
        for e in elements {
            power = self.element(e, power);
        }
        power
    }

    pub(super) fn parallel(&mut self, branches: &[Vec<LadderElement>], power: &Power) -> Power {
        let (x, y) = (self.x, self.y);
        let mut all = Power::new();
        let mut widest = x;
        for (i, branch) in branches.iter().enumerate() {
            (self.x, self.y) = (x, y + 60 * i as u32);
            all.extend(self.series(branch, power.clone()));
            widest = widest.max(self.x);
        }
        (self.x, self.y) = (widest, y);
        all.dedup();
        all
    }

    pub(super) fn element(&mut self, e: &LadderElement, power: Power) -> Power {
        use LadderElement as E;
        match e {
            E::Wire { .. } => power,
            E::ParallelGroup { branches, .. } => self.parallel(branches, &power),
            E::ContactNo { address, .. } => self.contact(address, &[], &power),
            E::ContactNc { address, .. } => self.contact(address, &[("negated", "true")], &power),
            E::ContactRising { address, .. } => {
                self.contact(address, &[("edge", "rising")], &power)
            }
            E::ContactFalling { address, .. } => {
                self.contact(address, &[("edge", "falling")], &power)
            }
            E::Coil { address, .. } => {
                self.coil(address, &[], &power);
                power
            }
            E::CoilNegated { address, .. } => {
                self.coil(address, &[("negated", "true")], &power);
                power
            }
            E::CoilSet { address, .. } => {
                self.coil(address, &[("storage", "set")], &power);
                power
            }
            E::CoilReset { address, .. } => {
                self.coil(address, &[("storage", "reset")], &power);
                power
            }
            E::Ton {
                preset_ms,
                timer_index,
                done_address,
                ..
            } => self.timer(
                "TON",
                (*timer_index, *preset_ms),
                &None,
                done_address,
                power,
            ),
            E::Tof {
                preset_ms,
                timer_index,
                done_address,
                ..
            } => self.timer(
                "TOF",
                (*timer_index, *preset_ms),
                &None,
                done_address,
                power,
            ),
            E::Tp {
                preset_ms,
                timer_index,
                done_address,
                ..
            } => self.timer("TP", (*timer_index, *preset_ms), &None, done_address, power),
            E::Rto {
                preset_ms,
                timer_index,
                done_address,
                reset_address,
                ..
            } => {
                self.say(
                    Level::Warning,
                    "RTO is no block of the standard; it goes as TONR, which the other tool must have",
                );
                let preset = (*timer_index, *preset_ms);
                self.timer("TONR", preset, reset_address, done_address, power)
            }
            E::Ctu {
                preset,
                counter_index,
                done_address,
                reset_address,
                ..
            } => {
                let name = self.instance(format!("C{counter_index}"), "CTU");
                let mut inputs = vec![("CU", power)];
                inputs.extend(self.wire(reset_address).map(|w| ("R", w)));
                inputs.push(("PV", self.value(preset.to_string())));
                let id = self.block("CTU", Some(&name), inputs, &["Q", "CV"]);
                self.done(done_address, id, "Q");
                vec![(id, "Q")]
            }
            E::Ctd {
                preset,
                counter_index,
                done_address,
                load_address,
                ..
            } => {
                let name = self.instance(format!("C{counter_index}"), "CTD");
                let mut inputs = vec![("CD", power)];
                inputs.extend(self.wire(load_address).map(|w| ("LD", w)));
                inputs.push(("PV", self.value(preset.to_string())));
                let id = self.block("CTD", Some(&name), inputs, &["Q", "CV"]);
                self.done(done_address, id, "Q");
                vec![(id, "Q")]
            }
            E::Ctud {
                preset,
                counter_index,
                down_address,
                reset_address,
                load_address,
                done_address,
                zero_address,
                ..
            } => {
                let name = self.instance(format!("C{counter_index}"), "CTUD");
                let mut inputs = vec![("CU", power)];
                inputs.extend(self.wire(down_address).map(|w| ("CD", w)));
                inputs.extend(self.wire(reset_address).map(|w| ("R", w)));
                inputs.extend(self.wire(load_address).map(|w| ("LD", w)));
                inputs.push(("PV", self.value(preset.to_string())));
                let id = self.block("CTUD", Some(&name), inputs, &["QU", "QD", "CV"]);
                self.done(done_address, id, "QU");
                self.done(zero_address, id, "QD");
                vec![(id, "QU")]
            }
            E::Edge { op, .. } => {
                self.edges += 1;
                let kind = match op {
                    EdgeOp::P => "R_TRIG",
                    EdgeOp::N => "F_TRIG",
                };
                let name = self.instance(format!("trig_{}", self.edges), kind);
                let id = self.block(kind, Some(&name), vec![("CLK", power)], &["Q"]);
                vec![(id, "Q")]
            }
            // The digit 1 marks the input that wins, so SR of STEP 7 is RS of the standard.
            E::Bistable {
                op,
                address,
                other_address,
                ..
            } => {
                self.edges += 1;
                let (kind, first, second) = match op {
                    BistableOp::Sr => ("RS", "S", "R1"),
                    BistableOp::Rs => ("SR", "R", "S1"),
                };
                let name = self.instance(format!("flip_{}", self.edges), kind);
                let other = self.bit(other_address);
                let other = self.value(other);
                let inputs = vec![(first, power), (second, other)];
                let id = self.block(kind, Some(&name), inputs, &["Q1"]);
                self.done(&Some(address.clone()), id, "Q1");
                vec![(id, "Q1")]
            }
            E::Math {
                op,
                a,
                b,
                dest,
                data_type,
                ..
            } => {
                let shifts = matches!(op, MathOp::Shl | MathOp::Shr | MathOp::Rol | MathOp::Ror);
                let pins = if shifts { ["IN", "N"] } else { ["IN1", "IN2"] };
                let inputs = vec![
                    (pins[0], self.number(a, *data_type)),
                    (pins[1], self.number(b, *data_type)),
                ];
                let dest = self.number(dest, *data_type);
                self.function(op.name(), inputs, dest, power)
            }
            E::Move {
                source,
                dest,
                data_type,
                ..
            } => {
                let inputs = vec![("IN", self.number(source, *data_type))];
                let dest = self.number(dest, *data_type);
                self.function("MOVE", inputs, dest, power)
            }
            E::Convert {
                from,
                to,
                source,
                dest,
                ..
            } => {
                let inputs = vec![("IN", self.number(source, *from))];
                let dest = self.number(dest, *to);
                self.function(
                    &format!("{}_TO_{}", from.name(), to.name()),
                    inputs,
                    dest,
                    power,
                )
            }
            E::Function {
                op,
                a,
                b,
                c,
                d,
                dest,
                data_type,
                ..
            } => {
                let (pins, known) = match op {
                    FnOp::Limit => (["MN", "IN", "MX"], true),
                    FnOp::Sel => (["G", "IN0", "IN1"], true),
                    FnOp::Mux => (["K", "IN0", "IN1"], d.is_none()),
                    FnOp::NormX | FnOp::ScaleX => (["MIN", "VALUE", "MAX"], false),
                };
                if !known {
                    let name = op.name();
                    self.say(
                        Level::Warning,
                        format!("{name} as it is here is no function of the standard; the other tool must have it"),
                    );
                }
                let [of_a, of_b, of_c, of_dest] = op.types(*data_type);
                let first = match op {
                    FnOp::Sel => self.bit(a),
                    _ => self.number(a, of_a),
                };
                let mut inputs = vec![
                    (pins[0], first),
                    (pins[1], self.number(b, of_b)),
                    (pins[2], self.number(c, of_c)),
                ];
                if let Some(d) = d.as_ref().filter(|_| *op == FnOp::Mux) {
                    inputs.push(("ELSE", self.number(d, *data_type)));
                }
                let dest = self.number(dest, of_dest);
                self.function(op.name(), inputs, dest, power)
            }
            E::Compare {
                op,
                a,
                b,
                data_type,
                ..
            } => {
                let name = match op {
                    CmpOp::Eq => "EQ",
                    CmpOp::Ne => "NE",
                    CmpOp::Gt => "GT",
                    CmpOp::Ge => "GE",
                    CmpOp::Lt => "LT",
                    CmpOp::Le => "LE",
                };
                let (a, b) = (self.number(a, *data_type), self.number(b, *data_type));
                let inputs = vec![("IN1", self.value(a)), ("IN2", self.value(b))];
                let compared = vec![(self.block(name, None, inputs, &["OUT"]), "OUT")];
                // Without the power its output would keep an old value, so both are joined.
                let id = self.block(
                    "AND",
                    None,
                    vec![("IN1", power), ("IN2", compared)],
                    &["OUT"],
                );
                vec![(id, "OUT")]
            }
        }
    }
}
