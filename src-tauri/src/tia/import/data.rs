//! Tables of tags and data blocks.

use super::*;

/// What a tag of the table `table` says besides its type.
fn tag_access(tag: &Node, table: &str) -> SiemensTag {
    // Left out means yes.
    let is = |key: &str| tag.property(key) != "false";
    SiemensTag {
        accessible: is("ExternalAccessible"),
        writable: is("ExternalWritable"),
        visible: is("ExternalVisible"),
        table: table.to_string(),
        ..SiemensTag::default()
    }
}

impl Importer {
    pub(super) fn stays(&mut self, name: &str, kind: &str) {
        self.report(
            Level::Warning,
            name,
            format!("{kind} is not supported by the editor; it stays in TIA Portal as it is"),
        );
    }

    pub(super) fn symbol(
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
                false if data_type.is_double() => format_double(&a),
                false => format_siemens(&a),
            },
            siemens: (more != SiemensTag::default()).then_some(more),
        });
    }

    // -- tags and data -------------------------------------------------------

    pub(super) fn tag_table(&mut self, table: &Node, tree: &Tree) {
        let own = table.property("Name");
        let own = if own == tree.default_table { "" } else { own };
        let objects = table.all("ObjectList").flat_map(|l| &l.children);
        for tag in objects.filter(|o| o.name == "SW.Tags.PlcTag") {
            let name = tag.property("Name").to_string();
            let (kind, at) = (tag.property("DataTypeName"), tag.property("LogicalAddress"));
            if let (Some((data_type, number)), Some(address)) =
                (double_type(kind), parse_double(at))
            {
                let key = name.to_lowercase();
                self.names.insert(key.clone(), address.clone());
                self.doubles.insert(key, number);
                if name != automatic_double(&address) {
                    let more = tag_access(tag, own);
                    self.symbol(&name, address, data_type, comment_of(tag, "Comment"), more);
                }
                continue;
            }
            let address = parse_siemens(at).filter(|a| a.bit.is_none());
            let (Some(data_type), Some(address)) = (data_type(kind), address) else {
                let message = format!("the tag {at} of the type {kind} is not supported");
                self.report(Level::Info, &name, message);
                continue;
            };
            self.names.insert(name.to_lowercase(), address.clone());
            if name != automatic_name(&address) {
                let more = tag_access(tag, own);
                self.symbol(&name, address, data_type, comment_of(tag, "Comment"), more);
            }
        }
    }

    pub(super) fn instance_block(&mut self, block: &Node) {
        let name = block.property("Name").to_string();
        let of = format!(
            "{} {}",
            block.property("InstanceOfName"),
            block.property("OfSystemLibElement")
        )
        .to_uppercase();
        let timer = ["TIMER", "TON", "TOF", "TP_"]
            .iter()
            .any(|t| of.contains(t));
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

    pub(super) fn data_block(&mut self, block: &Node) {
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
        let double = |m: &Node| m.attr("Datatype").and_then(double_type);
        // The registers come first, up to the last word of 16 bits; what follows them is only
        // declared. A number of 32 bits among them takes two registers.
        let count = flat()
            .take_while(|m| words(m) || double(m).is_some())
            .enumerate()
            .filter(|(_, m)| words(m))
            .last()
            .map_or(0, |(i, _)| i + 1);
        let size = |m: &Node| 1 + usize::from(double(m).is_some());
        let taken: usize = flat().take(count).map(size).sum();
        let plain = |m: &Node| {
            let kind = m.attr("Datatype").unwrap_or_default();
            kind != "Struct" && !m.attr("Name").unwrap_or_default().contains('.')
        };
        let registers = name == DATA_BLOCK
            && block.property("MemoryLayout") == "Standard"
            && taken <= usize::from(FIRST_WORD)
            && flat().skip(count).all(|m| !words(m) && plain(m));
        if registers {
            let mut order = Vec::new();
            for member in flat().skip(count) {
                let own = member.attr("Name").unwrap_or_default();
                order.push(own.to_string());
                self.var(&format!("{name}.{own}"), member, access_of(member));
            }
            self.order(&name, &order);
            let mut next = 0u16;
            for member in flat().take(count) {
                let index = next;
                let member_name = member.attr("Name").unwrap_or_default().to_string();
                let a = Address::holding(index);
                let key = format!("{name}.{member_name}").to_lowercase();
                self.names.insert(key.clone(), a.clone());
                if let Some((kind, number)) = double(member) {
                    next = next.saturating_add(2);
                    self.doubles.insert(key, number);
                    self.double_seed(member, &a, number);
                    if member_name != double_name(index) {
                        let more = access_of(member);
                        self.symbol(&member_name, a, kind, member_comment(member), more);
                    }
                    continue;
                }
                next = next.saturating_add(1);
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
    pub(super) fn members(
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
                high: None,
            };
            self.names.insert(name.to_lowercase(), a.clone());
            self.seed(member, &a, kind);
            self.symbol(&name, a, kind, member_comment(member), more);
        }
        left_out
    }

    fn double_seed(&mut self, member: &Node, a: &Address, kind: NumType) {
        let text = member.child("StartValue").map_or("", |n| n.text.as_str());
        let Some(value) = double_of(text, kind) else {
            return;
        };
        let words = [value.high.unwrap_or_default(), value.index];
        for (index, value) in (a.index..).zip(words).filter(|(_, v)| *v != 0) {
            self.out.project.seeds.push(StartValue {
                area: a.area,
                index,
                value,
            });
        }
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
}
