//! Networks and blocks with code.

use super::operands::double_type;
use super::*;

impl Exporter<'_> {
    // -- networks ----------------------------------------------------------

    /// Writes elements in series and gives the source of the power behind them.
    fn series(&mut self, net: &mut Net, list: &[LadderElement], mut power: Source) -> Source {
        for e in list {
            power = self.element(net, e, power);
        }
        power
    }

    pub(super) fn group(
        &mut self,
        net: &mut Net,
        branches: &[Vec<LadderElement>],
        power: Source,
    ) -> Source {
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
        // TIA Portal wants to hear of every output, also of one that goes nowhere.
        let outputs: &[&'static str] = match name {
            "CTUD" => &["QU", "QD"],
            _ => &["Q"],
        };
        net.blocks.extend(outputs.iter().map(|pin| (part, *pin)));
        part
    }

    #[allow(clippy::too_many_arguments)]
    pub(super) fn timer(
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

    /// CTUD: the power counts up, everything else is an operand.
    fn up_and_down(&mut self, net: &mut Net, e: &LadderElement, power: &Source) -> Source {
        let LadderElement::Ctud {
            preset,
            counter_index,
            down_address,
            reset_address,
            load_address,
            done_address,
            zero_address,
            ..
        } = e
        else {
            return power.clone();
        };
        if *preset > 32_767 {
            self.error("a counter of the type Int counts to 32767");
        }
        let part = self.instance_part(net, (false, *counter_index), "CTUD");
        net.connect(power, part, "CU");
        for (pin, a) in [
            ("CD", down_address),
            ("R", reset_address),
            ("LD", load_address),
        ] {
            self.input(net, a.as_ref(), part, pin);
        }
        let count = self.literal(net, "Int", &preset.to_string());
        net.connect(&Source::Operand(count), part, "PV");
        net.leave_open(part, "CV");
        if let Some(zero) = zero_address {
            self.coil(net, "Coil", zero, false, &Source::Pin(part, "QD"));
        }
        let q = Source::Pin(part, "QU");
        if let Some(done) = done_address {
            self.coil(net, "Coil", done, false, &q);
        }
        q
    }

    fn destination(
        &mut self,
        net: &mut Net,
        dest: &Address,
        data_type: NumType,
        part: u32,
        pin: &'static str,
    ) {
        if matches!(dest.area, MemArea::InputReg | MemArea::Constant)
            || is_bit(dest.area)
            || instance_of(dest).is_some()
        {
            self.error(format!("{} cannot take the result", format_siemens(dest)));
        }
        let access = self.target(net, dest, data_type);
        net.output(part, pin, access);
    }

    /// The form of this box in the files of TIA Portal has not been tried yet.
    fn cannot_go(&mut self, name: &str) {
        self.error(format!(
            "{name} does not go to TIA Portal yet; make this network there"
        ));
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
            E::Tp {
                preset_ms,
                timer_index,
                done_address,
                ..
            } => {
                let done = done_address.as_ref();
                return self.timer(net, "TP", *timer_index, *preset_ms, None, done, &power);
            }
            E::Ctud { .. } => return self.up_and_down(net, e, &power),
            E::Convert {
                from,
                to,
                source,
                dest,
                ..
            } => {
                let source_type = self.box_type(*from, &[source], true);
                let dest_type = self.box_type(*to, &[dest], true);
                let choice = |name: &str, kind: &str| {
                    format!("<TemplateValue Name=\"{name}\" Type=\"Type\">{kind}</TemplateValue>")
                };
                let inner = choice("SrcType", source_type) + &choice("DestType", dest_type);
                let part = net.part("Convert", " DisabledENO=\"true\"", &inner);
                net.connect(&power, part, "en");
                self.value(net, source, source_type, part, "in");
                self.destination(net, dest, *to, part, "out");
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
            E::Compare {
                op,
                a,
                b,
                data_type,
                ..
            } => {
                let here = *data_type;
                let data_type = self.box_type(here, &[a, b], false);
                if !matches!(op, CmpOp::Eq | CmpOp::Ne) {
                    self.warn_of_the_sign(here, data_type, &[a, b]);
                }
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
            E::Edge { op, .. } => self.cannot_go(op.name()),
            E::Bistable { op, .. } => self.cannot_go(op.name()),
            E::Function { op, .. } => self.cannot_go(op.name()),
            E::Math { op, .. }
                if !matches!(op, MathOp::Add | MathOp::Sub | MathOp::Mul | MathOp::Div) =>
            {
                self.cannot_go(op.name());
            }
            E::Math {
                op,
                a,
                b,
                dest,
                data_type,
                ..
            } => {
                let here = *data_type;
                let data_type = self.box_type(here, &[a, b, dest], true);
                self.warn_of_the_sign(here, data_type, &[a, b, dest]);
                let card = "<TemplateValue Name=\"Card\" Type=\"Cardinality\">2</TemplateValue>";
                let (name, card) = match op {
                    MathOp::Add => ("Add", card),
                    MathOp::Sub => ("Sub", ""),
                    MathOp::Mul => ("Mul", card),
                    _ => ("Div", ""),
                };
                let inner = format!("{card}{}", source_type(data_type));
                let part = net.part(name, " DisabledENO=\"true\"", &inner);
                net.connect(&power, part, "en");
                self.value(net, a, data_type, part, "in1");
                self.value(net, b, data_type, part, "in2");
                self.destination(net, dest, here, part, "out");
            }
            E::Move {
                source,
                dest,
                data_type: data_type_here,
                ..
            } => {
                let data_type = match source.area {
                    _ if data_type_here.is_double() => double_type(*data_type_here),
                    MemArea::Constant => self.box_type(*data_type_here, &[source, dest], false),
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
                self.destination(net, dest, *data_type_here, part, "out1");
            }
        }
        power
    }

    pub(super) fn network(&mut self, rung: &Rung) -> String {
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

    pub(super) fn code_block(&mut self, unit: &Unit) -> Block {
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
}
