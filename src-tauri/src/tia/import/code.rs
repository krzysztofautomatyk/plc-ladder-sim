//! Blocks with code.

use super::*;

impl Importer {
    // -- code ----------------------------------------------------------------

    pub(super) fn code(&mut self, objects: &[Node], tree: &Tree) {
        let mut blocks = Vec::new();
        for block in objects {
            let name = block.property("Name").to_string();
            let main = block.name == "SW.Blocks.OB" && block.property("Number") == "1";
            match block.name.as_str() {
                "SW.Blocks.OB" if !main => {
                    let message = "only OB1 runs in the simulator; this block stays in TIA Portal";
                    self.report(Level::Warning, &name, message);
                    continue;
                }
                "SW.Blocks.OB" | "SW.Blocks.FC" => {}
                _ => continue,
            }
            let language = block.property("ProgrammingLanguage");
            if language != "LAD" {
                self.stays(&name, &format!("A block in {language}"));
                continue;
            }
            blocks.push((name, main, block));
        }
        let ids: HashMap<String, String> = blocks
            .iter()
            .enumerate()
            .map(|(i, (name, main, _))| {
                let id = if *main {
                    "main".to_string()
                } else {
                    format!("tia_fc_{i}")
                };
                (name.to_lowercase(), id)
            })
            .collect();
        let mut called = HashSet::new();
        let mut units = Vec::new();
        for (name, main, block) in blocks {
            let mut unit = self.unit(&name, main, block, &ids, &mut called);
            if let Some(group) = tree.blocks.get(&name).filter(|g| !g.is_empty()) {
                let metadata = &mut unit.program.metadata;
                metadata.insert(keys::GROUP.into(), group.clone());
            }
            units.push(unit);
        }
        if !units.iter().any(|u| u.kind == UnitKind::Main) {
            self.report(
                Level::Warning,
                "OB1",
                "the CPU has no OB1 in LAD, so nothing runs",
            );
            units.push(Unit {
                id: "main".into(),
                name: "Main".into(),
                kind: UnitKind::Main,
                description: String::new(),
                calls: Vec::new(),
                program: ladder("Main", "", Vec::new(), BTreeMap::new()),
            });
        }
        units.sort_by_key(|u| u.kind != UnitKind::Main);
        for unit in &mut units {
            if unit.kind == UnitKind::Main {
                unit.program.metadata.append(&mut self.main);
            }
        }
        self.out.project.programs = units;
    }

    pub(super) fn unit(
        &mut self,
        name: &str,
        main: bool,
        block: &Node,
        ids: &HashMap<String, String>,
        called: &mut HashSet<String>,
    ) -> Unit {
        let own = ids.get(&name.to_lowercase()).cloned().unwrap_or_default();
        let mut metadata = BTreeMap::new();
        if !main {
            metadata.insert(
                keys::NUMBER.to_string(),
                block.property("Number").to_string(),
            );
        }
        let interface = block
            .child("AttributeList")
            .and_then(|a| a.child("Interface"));
        if let Some(sections) = interface.and_then(|i| i.child("Sections")) {
            let mut members = sections.children.iter().flat_map(|s| s.all("Member"));
            let own = |m: &Node| {
                m.attr("Name") != Some("Ret_Val") && m.attr("Informative") != Some("true")
            };
            if members.any(own) {
                metadata.insert(keys::INTERFACE.to_string(), sections.write());
            }
        }
        let (mut rungs, mut calls, mut waiting) = (Vec::new(), Vec::new(), Vec::<String>::new());
        let networks = block.all("ObjectList").flat_map(|l| l.children.iter());
        for (i, unit) in networks
            .filter(|n| n.name == "SW.Blocks.CompileUnit")
            .enumerate()
        {
            let at = format!("{name}, network {}", i + 1);
            let title = comment_of(unit, "Title");
            let more = comment_of(unit, "Comment");
            let comment = [title, more].join("\n").trim().to_string();
            let id = format!("{own}_net_{}", i + 1);
            let attributes = unit.child("AttributeList");
            let source = attributes.and_then(|a| a.child("NetworkSource"));
            let Some(content) = source.and_then(|s| s.children.first()) else {
                // An empty network does nothing on either side.
                continue;
            };
            if let Some(callee) = plain_call(content).and_then(|c| ids.get(&c.to_lowercase())) {
                // The editor runs a program once in a scan.
                if *callee != own && called.insert(callee.clone()) {
                    calls.push(callee.clone());
                    waiting.push(callee.clone());
                    continue;
                }
            }
            for callee in waiting.drain(..) {
                metadata.insert(format!("{}{callee}", keys::CALL_AT), id.clone());
            }
            let read = match unit.property("ProgrammingLanguage") {
                "LAD" => Network::read(content, self, &id).and_then(Network::rung),
                other => Err(format!("it is written in {other}")),
            };
            let (or_branches, elements, enabled) = match read {
                Ok((or_branches, elements)) => {
                    self.out.networks += 1;
                    (or_branches, elements, true)
                }
                Err(reason) => {
                    self.out.kept += 1;
                    let message = format!(
                        "kept as it is and not simulated: {reason}. It goes back to TIA Portal \
                         unchanged"
                    );
                    self.report(Level::Warning, &at, message);
                    let language = unit.property("ProgrammingLanguage");
                    let kept = format!("{language}\n{}", content.write());
                    metadata.insert(format!("{}{id}", keys::NETWORK), kept);
                    (Vec::new(), Vec::new(), false)
                }
            };
            rungs.push(Rung {
                id,
                comment,
                elements,
                or_branches,
                enabled,
            });
        }
        let description = comment_of(block, "Comment");
        Unit {
            id: own,
            name: name.to_string(),
            kind: if main {
                UnitKind::Main
            } else {
                UnitKind::Program
            },
            calls,
            program: ladder(name, &description, rungs, metadata),
            description,
        }
    }
}

fn ladder(
    name: &str,
    description: &str,
    rungs: Vec<Rung>,
    metadata: BTreeMap<String, String>,
) -> LadderProgram {
    LadderProgram {
        name: name.to_string(),
        version: "1.0.0".into(),
        description: description.to_string(),
        rungs,
        metadata,
    }
}

pub fn access_of(member: &Node) -> SiemensTag {
    let list = member.child("AttributeList");
    let is = |name: &str| {
        let mut all = list.into_iter().flat_map(|l| &l.children);
        let found = all.find(|a| a.attr("Name") == Some(name));
        found.map(|a| a.text.trim() == "true")
    };
    SiemensTag {
        retain: member.attr("Remanence") == Some("Retain"),
        accessible: is("ExternalAccessible").unwrap_or(true),
        writable: is("ExternalWritable").unwrap_or(true),
        visible: is("ExternalVisible").unwrap_or(true),
        setpoint: is("SetPoint").unwrap_or(false),
        table: String::new(),
    }
}

pub(super) fn member_comment(member: &Node) -> String {
    let texts = member.child("Comment").map(|c| &c.children);
    let mut texts = texts.into_iter().flatten().map(|t| t.text.trim());
    texts
        .find(|t| !t.is_empty())
        .unwrap_or_default()
        .to_string()
}

/// The block that a network calls, if it does nothing else and in every scan.
fn plain_call(source: &Node) -> Option<&str> {
    let [call] = source.child("Parts")?.children.as_slice() else {
        return None;
    };
    let info = call
        .child("CallInfo")
        .filter(|i| i.child("Parameter").is_none())?;
    let [wire] = source.child("Wires")?.children.as_slice() else {
        return None;
    };
    let from_rail = wire.children.first()?.name == "Powerrail" && wire.children.len() == 2;
    (from_rail && info.attr("BlockType") == Some("FC")).then_some(info.attr("Name")?)
}
