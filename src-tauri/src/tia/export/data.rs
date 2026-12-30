//! Data blocks.

use super::operands::double_text;
use super::*;

fn double_of(data_type: DataType) -> Option<NumType> {
    match data_type {
        DataType::DInt => Some(NumType::DInt),
        DataType::Real => Some(NumType::Real),
        _ => None,
    }
}

impl Exporter<'_> {
    // -- data --------------------------------------------------------------

    fn start_value(&self, key: Key, data_type: DataType) -> Option<String> {
        let seed = self.project.seeds.iter().find(|s| (s.area, s.index) == key);
        if let Some(number) = double_of(data_type) {
            let seeds = &self.project.seeds;
            let half = |index: Option<u16>| {
                let found = seeds
                    .iter()
                    .find(|s| (s.area, Some(s.index)) == (key.0, index));
                found.map(|s| s.value)
            };
            let (high, low) = (half(Some(key.1)), half(key.1.checked_add(1)));
            // Nothing is said of a number whose words both begin with 0.
            high.or(low)?;
            let whole = Address {
                area: MemArea::Constant,
                index: low.unwrap_or_default(),
                bit: None,
                high: Some(high.unwrap_or_default()),
            };
            return Some(double_text(number, &whole));
        }
        let seed = seed?;
        Some(match data_type {
            DataType::Bool => (if seed.value != 0 { "TRUE" } else { "FALSE" }).to_string(),
            DataType::Word => format!("16#{:X}", seed.value),
            // The bits stay; only the sign of the text follows the type.
            DataType::Int => (seed.value as i16).to_string(),
            DataType::UInt | DataType::DInt | DataType::Real => seed.value.to_string(),
        })
    }

    pub(super) fn member(
        &self,
        name: &str,
        key: Key,
        data_type: DataType,
        tag: Option<&PlcSymbol>,
    ) -> Node {
        let var = Var {
            r#type: type_name(data_type).into(),
            start: self.start_value(key, data_type).unwrap_or_default(),
            comment: tag.map(|t| t.comment.clone()).unwrap_or_default(),
            siemens: tag.and_then(|t| t.siemens.clone()),
        };
        self.declared(name, &var)
    }

    fn declared(&self, name: &str, var: &Var) -> Node {
        let more = var.siemens.clone().unwrap_or_default();
        let mut member = Node {
            name: "Member".into(),
            attrs: vec![
                ("Name".into(), name.into()),
                ("Datatype".into(), var.r#type.clone()),
            ],
            ..Node::default()
        };
        let kind = var.r#type.to_uppercase();
        if more.retain {
            member.attrs.push(("Remanence".into(), "Retain".into()));
        } else if kind == "IEC_COUNTER" || kind.starts_with("CT") {
            // TIA Portal makes counters retentive when nothing is said.
            member.attrs.push(("Remanence".into(), "NonRetain".into()));
        }
        let access = access_attributes(&more);
        if !access.is_empty() {
            member.children.push(Node {
                name: "AttributeList".into(),
                children: access,
                ..Node::default()
            });
        }
        if !var.comment.is_empty() {
            member.children.push(self.comment(&var.comment));
        }
        if !var.start.is_empty() {
            member.children.push(leaf("StartValue", &var.start));
        }
        member
    }

    pub(super) fn comment(&self, text: &str) -> Node {
        let mut text = leaf("MultiLanguageText", text);
        text.attrs
            .push(("Lang".into(), self.target.culture.clone()));
        Node {
            name: "Comment".into(),
            children: vec![text],
            ..Node::default()
        }
    }

    /// The data block of TIA Portal with what has changed here. What the editor does not
    /// know stays as it came.
    fn patched(&self, old: &str, items: Vec<Item>) -> Result<String, String> {
        let mut block = xml::parse(old)?;
        let listed = block.attr(SKIPPED).is_some();
        block.attrs.retain(|(k, _)| k != SKIPPED);
        let missing = || "the data block from TIA Portal has no members".to_string();
        let mut section = &mut block;
        for name in ["AttributeList", "Interface", "Sections", "Section"] {
            let mut children = section.children.iter_mut();
            section = children.find(|n| n.name == name).ok_or_else(missing)?;
        }
        let mut known = BTreeSet::new();
        for item in items {
            let path: Vec<&str> = item.path.iter().map(String::as_str).collect();
            known.insert(path.join(".").to_lowercase());
            match find_member(&mut section.children, &path) {
                Some(there) => update_member(there, item.node, &item.comment),
                None => insert(&mut section.children, &path, item.node),
            }
        }
        drop_members(&mut section.children, "", &known, listed);
        retain_whole(&mut section.children, listed.then_some(&known));
        Ok(block.write())
    }

    fn db_group(&self, name: &str) -> String {
        self.db_groups.get(name).cloned().unwrap_or_default()
    }

    /// The two elements about the number of a data block, before and after its name.
    fn db_number(&self, name: &str) -> (&'static str, String) {
        let known = self.db_numbers.get(name).and_then(|n| n.parse().ok());
        let number = known.or((name == DATA_BLOCK).then_some(1));
        match number.filter(|n| self.target.is_free("DB", *n, name)) {
            Some(n) => (
                "<AutoNumber>false</AutoNumber>",
                format!("<Number>{n}</Number>"),
            ),
            None => ("<AutoNumber>true</AutoNumber>", String::new()),
        }
    }

    fn data_block(&self, name: &str, members: &[Node], optimized: bool) -> Block {
        let members: String = members.iter().map(Node::write).collect();
        let layout = if optimized { "Optimized" } else { "Standard" };
        let number = self.db_number(name);
        Block {
            name: name.to_string(),
            kind: BlockKind::Db,
            group: self.db_group(name),
            xml: self.document(&format!(
                "<SW.Blocks.GlobalDB ID=\"0\"><AttributeList>{}<Interface>{SECTIONS}\
                 <Section Name=\"Static\">{members}</Section></Sections></Interface>\
                 <MemoryLayout>{layout}</MemoryLayout>{}{}\
                 <ProgrammingLanguage>DB</ProgrammingLanguage></AttributeList></SW.Blocks.GlobalDB>",
                number.0,
                self.name(name),
                number.1
            )),
        }
    }

    pub(super) fn data_blocks(&mut self) -> Vec<Block> {
        let project = self.project;
        let mut blocks = Vec::new();
        let kept = metadata_of(project, keys::DATA_BLOCK);
        // Tags such as `Motor.Speed` are members of the block `Motor`.
        let mut named: BTreeMap<&str, Vec<Item>> = BTreeMap::new();
        for tag in &project.tags {
            let Some((block, member)) = tag.name.split_once('.') else {
                continue;
            };
            self.at = block.to_string();
            if matches!(
                tag.area,
                MemArea::Discrete | MemArea::Coil | MemArea::InputReg
            ) {
                self.error(format!(
                    "{}: an input or output cannot be in a data block",
                    tag.name
                ));
            }
            let path: Vec<String> = member.split('.').map(String::from).collect();
            let leaf = path.last().map_or("", String::as_str);
            let item = Item {
                node: self.member(leaf, (tag.area, tag.index), tag.data_type, Some(tag)),
                comment: tag.comment.clone(),
                path,
            };
            named.entry(block).or_default().push(item);
        }
        let vars = vars_of(project);
        for name in metadata_of(project, keys::VAR).keys() {
            if !vars.contains_key(name) {
                self.at = name.clone();
                self.error("the declaration of this member cannot be read");
            }
        }
        for (name, var) in &vars {
            let Some((block, member)) = name.split_once('.') else {
                continue;
            };
            let path: Vec<String> = member.split('.').map(String::from).collect();
            let leaf = path.last().map_or("", String::as_str);
            let item = Item {
                node: self.declared(leaf, var),
                comment: var.comment.clone(),
                path,
            };
            named.entry(block).or_default().push(item);
        }
        let orders = metadata_of(project, keys::ORDER);
        for (block, items) in &mut named {
            let order: Vec<String> = orders
                .get(*block)
                .map(|o| o.lines().map(str::to_lowercase).collect())
                .unwrap_or_default();
            items.sort_by_cached_key(|item| {
                let path = item.path.join(".").to_lowercase();
                order.iter().position(|o| *o == path).unwrap_or(order.len())
            });
        }
        // Behind the registers, unless the block of this name is one of the user.
        let addressed = |t: &PlcSymbol| t.name.split_once('.').is_some_and(|n| n.0 == DATA_BLOCK);
        let behind = match kept.contains_key(DATA_BLOCK) || project.tags.iter().any(addressed) {
            true => Vec::new(),
            false => named.remove(DATA_BLOCK).unwrap_or_default(),
        };
        let numbered = self.db_numbers.clone();
        let own_block = |name: &&String| {
            let instance = self.instances.keys().any(|k| self.instance(*k) == **name);
            !instance && *name != DATA_BLOCK && *name != EDGE_BLOCK
        };
        // Also blocks without any member yet.
        for name in kept.keys().chain(numbered.keys().filter(own_block)) {
            named.entry(name).or_default();
        }
        for (name, items) in named {
            self.at = name.to_string();
            if let Some(old) = kept.get(name) {
                match self.patched(old, items) {
                    Ok(xml) => blocks.push(Block {
                        name: name.to_string(),
                        kind: BlockKind::Db,
                        group: self.db_group(name),
                        xml: self.document(&xml),
                    }),
                    Err(e) => self.error(e),
                }
                continue;
            }
            let mut members = Vec::new();
            for item in items {
                let path: Vec<&str> = item.path.iter().map(String::as_str).collect();
                insert(&mut members, &path, item.node);
            }
            retain_whole(&mut members, None);
            blocks.push(self.data_block(name, &members, true));
        }
        // The registers without a block of their own keep their offsets.
        let own = |t: &PlcSymbol| t.area == MemArea::Holding && !t.name.contains('.');
        let free = |tags: &HashMap<Key, &PlcSymbol>, i: u16| {
            tags.get(&(MemArea::Holding, i)).is_none_or(|t| own(t))
        };
        let registers = project
            .tags
            .iter()
            .filter(|t| own(t))
            // One register more behind a number of 32 bits at the end: the import tells such a
            // number from a member that is only declared by a word that follows it.
            .map(|t| t.index + 2 * u16::from(t.data_type.is_double()))
            .chain(
                self.doubles
                    .keys()
                    .filter(|(area, _)| *area == MemArea::Holding)
                    .map(|(_, i)| i.saturating_add(2)),
            )
            .chain(
                self.used
                    .keys()
                    .filter(|(area, i)| *area == MemArea::Holding && free(&self.tags, *i))
                    .map(|(_, i)| *i),
            )
            .filter(|i| instance_of(&Address::holding(*i)).is_none());
        let count = registers.max().map_or(0, |last| last + 1);
        if count > 0 || !behind.is_empty() {
            // Without optimized access the whole block is retentive or none of it.
            let retain = project
                .tags
                .iter()
                .any(|t| own(t) && t.siemens.as_ref().is_some_and(|s| s.retain))
                || behind
                    .iter()
                    .any(|i| i.node.attr("Remanence") == Some("Retain"));
            let mut plain = Vec::new();
            let mut i = 0;
            while i < count {
                let key = (MemArea::Holding, i);
                let tag = self.tags.get(&key).copied().filter(|t| own(t));
                let double = match (tag, self.doubles.get(&key)) {
                    (Some(tag), _) => Some(tag.data_type).filter(|t| t.is_double()),
                    (None, Some(NumType::Real)) => Some(DataType::Real),
                    (None, Some(_)) => Some(DataType::DInt),
                    (None, None) => None,
                };
                plain.push(match (tag, double) {
                    (Some(tag), _) => self.member(&tag.name, key, tag.data_type, Some(tag)),
                    (None, Some(double)) => self.member(&double_name(i), key, double, None),
                    (None, None) => {
                        self.member(&register_name(i), key, self.type_without_tag(key), None)
                    }
                });
                if double.is_some() {
                    let lower = (MemArea::Holding, i.saturating_add(1));
                    let taken = [key, lower].iter().any(|k| self.used.contains_key(k))
                        || self.doubles.contains_key(&lower)
                        || self.tags.contains_key(&lower);
                    if taken {
                        self.at = DATA_BLOCK.into();
                        let a = Address::holding(i);
                        self.error(format!(
                            "{} is used as one number of 32 bits and as single words; a data block \
                             of Siemens has one member there",
                            format_double(&a)
                        ));
                    }
                    i = i.saturating_add(1);
                }
                i = i.saturating_add(1);
            }
            let members: Vec<Node> = plain
                .into_iter()
                .chain(behind.into_iter().map(|item| item.node))
                .map(|mut member| {
                    member.attrs.retain(|(name, _)| name != "Remanence");
                    if retain {
                        let all = ("Remanence".to_string(), "Retain".to_string());
                        member.attrs.push(all);
                    }
                    member
                })
                .collect();
            blocks.push(self.data_block(DATA_BLOCK, &members, false));
            if !self.target.is_free("DB", 1, DATA_BLOCK) {
                self.at = DATA_BLOCK.into();
                self.warn(
                    "DB1 is another block in TIA Portal, so this one gets a different number",
                );
            }
        }
        if self.edges > 0 {
            let members: Vec<Node> = (1..=self.edges)
                .map(|i| {
                    let nowhere = (MemArea::Constant, 0);
                    self.member(&format!("E{i}"), nowhere, DataType::Bool, None)
                })
                .collect();
            blocks.push(self.data_block(EDGE_BLOCK, &members, true));
        }
        for key in self.instances.keys() {
            let name = self.instance(*key);
            let library = if key.0 { "IEC_TIMER" } else { "IEC_COUNTER" };
            let number = self.db_number(&name);
            blocks.push(Block {
                group: self.db_group(&name),
                xml: self.document(&format!(
                    "<SW.Blocks.InstanceDB ID=\"0\"><AttributeList>{}\
                     <InstanceOfName>{library}</InstanceOfName><MemoryLayout>Optimized</MemoryLayout>\
                     {}{}<OfSystemLibElement>{library}</OfSystemLibElement>\
                     <OfSystemLibVersion>1.0</OfSystemLibVersion>\
                     <ProgrammingLanguage>DB</ProgrammingLanguage></AttributeList>\
                     </SW.Blocks.InstanceDB>",
                    number.0,
                    self.name(&name),
                    number.1
                )),
                name,
                kind: BlockKind::Instance,
            });
        }
        self.at = "tags".into();
        let lost = |s: &&crate::tia::model::StartValue| {
            // An input gets its value from outside, here as well as there.
            !matches!(s.area, MemArea::Holding | MemArea::Discrete) && s.value != 0
        };
        for seed in project.seeds.iter().filter(lost) {
            let key = (seed.area, seed.index);
            if self.tags.get(&key).is_some_and(|t| t.name.contains('.')) {
                continue;
            }
            let a = Address {
                area: seed.area,
                index: seed.index,
                bit: None,
                high: None,
            };
            self.warn(format!(
                "{} starts with {} here, but in a PLC of Siemens with 0: only data blocks have \
                 start values",
                format_siemens(&a),
                seed.value
            ));
        }
        blocks
    }
}
