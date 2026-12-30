//! Interfaces and members of data blocks.

use super::*;

/// Instances of the system whose version is known from tests with TIA Portal.
fn is_timer(kind: &str) -> bool {
    let kind = kind.to_ascii_uppercase();
    let start = kind.split('_').next().unwrap_or_default();
    ["TON", "TOF", "TP", "TONR", "CTU", "CTD", "CTUD"].contains(&start) && kind.contains('_')
        || ["IEC_TIMER", "IEC_COUNTER"].contains(&kind.as_str())
}

const ACCESS: [(char, &str); 3] = [
    ('a', "ExternalAccessible"),
    ('v', "ExternalVisible"),
    ('w', "ExternalWritable"),
];

fn place(name: &str) -> usize {
    let order = [
        "AttributeList",
        "Member",
        "Sections",
        "StartValue",
        "Comment",
        "Subelement",
    ];
    order.iter().position(|n| *n == name).unwrap_or(order.len())
}

/// Whether a start value stands anywhere in these members.
pub(super) fn has_starts(members: &[Member]) -> bool {
    let own = |m: &Member| !m.start.is_empty() || !m.elements.is_empty() || has_starts(&m.members);
    members.iter().any(own)
}

impl Pen<'_> {
    fn attributes(&self, node: &mut Node, new: &Member, old: &Member) {
        if new.no == old.no && new.setpoint == old.setpoint {
            return;
        }
        let mut list = node.child("AttributeList").cloned().unwrap_or_default();
        list.name = "AttributeList".into();
        node.children.retain(|c| c.name != "AttributeList");
        let mut put = |name: &str, value: bool, usual: bool| {
            list.children.retain(|c| c.attr("Name") != Some(name));
            if value != usual {
                let attrs = [("Name", name), ("SystemDefined", "true")];
                let value = if value { "true" } else { "false" };
                list.children
                    .push(Node::leaf("BooleanAttribute", &attrs, value));
            }
        };
        for (short, name) in ACCESS {
            put(name, !new.no.contains(short), true);
        }
        put("SetPoint", new.setpoint, false);
        if !list.children.is_empty() {
            node.children.push(list);
        }
    }

    fn comment_node(&self, new: &str, old: Option<&Node>) -> Option<Node> {
        let old = old.map(|c| c.children.clone()).unwrap_or_default();
        let known = old.iter().map(|t| {
            let lang = t.attr("Lang").unwrap_or_default().to_string();
            (lang, t.text.clone())
        });
        let texts = self.languages(new, known.collect());
        let texts = texts.into_iter().filter(|(_, t)| !t.is_empty());
        let nodes: Vec<Node> = texts
            .map(|(lang, t)| Node::leaf("MultiLanguageText", &[("Lang", &lang)], &t))
            .collect();
        (!nodes.is_empty()).then(|| Node::new("Comment", &[], nodes))
    }

    /// The parts that a data type gives to its members stand in the type itself.
    pub(super) fn is_plain(&self, new: &Member) -> bool {
        let kind = new.r#type.trim_matches('"');
        let item = self.around.items.iter().find(|i| {
            let named = i.kind == "type" || i.class == "FB";
            named && i.name.eq_ignore_ascii_case(kind)
        });
        let Some(body) = item.and_then(|i| i.body.as_ref()) else {
            return !has_starts(&new.members);
        };
        fn starts(members: &[Member], at: &str, out: &mut Vec<(String, String)>) {
            for m in members {
                let at = format!("{at}.{}", m.name.to_lowercase());
                if !m.start.is_empty() {
                    out.push((at.clone(), m.start.clone()));
                }
                out.extend(
                    m.elements
                        .iter()
                        .map(|(p, v)| (format!("{at}[{p}]"), v.clone())),
                );
                starts(&m.members, &at, out);
            }
        }
        let (mut own, mut usual) = (Vec::new(), Vec::new());
        starts(&new.members, "", &mut own);
        body.sections
            .iter()
            .for_each(|s| starts(&s.members, "", &mut usual));
        own.iter().all(|o| usual.contains(o))
    }

    fn member(&self, new: &Member, old: Option<&Node>) -> Result<Node, String> {
        let was = old.map(|n| mirror::sections(Some(&wrapped(n)), self.around.culture));
        let was = was.and_then(|s| s.into_iter().next()?.members.into_iter().next());
        if let (Some(old), Some(was)) = (old, &was) {
            if was == new {
                return Ok(old.clone());
            }
        }
        let same_type = was
            .as_ref()
            .is_some_and(|w| w.r#type.eq_ignore_ascii_case(&new.r#type));
        let mut node = match old {
            Some(old) => old.clone(),
            None => Node::new("Member", &[("Name", &new.name)], Vec::new()),
        };
        let usual = Member::default();
        let before = was.as_ref().unwrap_or(&usual);
        node.set("Name", &new.name);
        node.set("Datatype", &new.r#type);
        if !same_type {
            node.attrs.retain(|(k, _)| k != "Version");
            node.children
                .retain(|c| ["AttributeList", "Comment"].contains(&c.name.as_str()));
            let sample = self.versions.get(&new.r#type);
            let sample = sample.or(self.around.samples.versions.get(&new.r#type));
            if let Some(version) = sample.map(String::as_str) {
                node.set("Version", version);
            } else if is_timer(&new.r#type) {
                node.set("Version", "1.0");
            } else if new.r#type.starts_with("G7_") {
                return Err(format!("{}: {} has no pattern", new.name, new.r#type));
            }
        }
        if new.retain != before.retain {
            node.attrs.retain(|(k, _)| k != "Remanence");
            if new.retain {
                node.set("Remanence", "Retain");
            }
        }
        self.attributes(&mut node, new, before);
        if new.comment != before.comment {
            let old = node.child("Comment").cloned();
            node.children.retain(|c| c.name != "Comment");
            node.children
                .extend(self.comment_node(&new.comment, old.as_ref()));
        }
        if new.start != before.start || !same_type {
            node.children.retain(|c| c.name != "StartValue");
            if !new.start.is_empty() {
                node.children
                    .push(Node::leaf("StartValue", &[], &new.start));
            }
        }
        if new.elements != before.elements || !same_type {
            let old: Vec<Node> = node.all("Subelement").cloned().collect();
            node.children.retain(|c| c.name != "Subelement");
            for (path, value) in &new.elements {
                let known = old.iter().find(|n| n.attr("Path") == Some(path)).cloned();
                let mut one =
                    known.unwrap_or_else(|| Node::new("Subelement", &[("Path", path)], Vec::new()));
                one.children.retain(|c| c.name != "StartValue");
                one.children.insert(0, Node::leaf("StartValue", &[], value));
                node.children.push(one);
            }
        }
        let structure = new.r#type.eq_ignore_ascii_case("Struct")
            || new.r#type.to_ascii_lowercase().ends_with(" of struct");
        if new.members != before.members || !same_type {
            if structure {
                let old: Vec<Node> = node.all("Member").cloned().collect();
                node.children.retain(|c| c.name != "Member");
                node.children.extend(self.members(&new.members, &old)?);
            } else {
                let old = node.child("Sections").cloned();
                node.children.retain(|c| c.name != "Sections");
                if let Some(mut sections) = old {
                    for section in &mut sections.children {
                        let old: Vec<Node> = section.all("Member").cloned().collect();
                        let own = |m: &&Member| old.iter().any(|o| o.attr("Name") == Some(&m.name));
                        let own: Vec<Member> = new.members.iter().filter(own).cloned().collect();
                        section.children = self.members(&own, &old)?;
                    }
                    node.children.push(sections);
                } else if !self.is_plain(new) {
                    let inner = self.members(&new.members, &[])?;
                    let inner = Node::new("Section", &[("Name", "None")], inner);
                    node.children.push(Node::new("Sections", &[], vec![inner]));
                }
            }
        }
        node.children.sort_by_key(|c| place(&c.name));
        Ok(node)
    }

    fn members(&self, new: &[Member], old: &[Node]) -> Result<Vec<Node>, String> {
        let known = |m: &Member| {
            let same = |n: &&Node| {
                let name = n.attr("Name");
                name.is_some_and(|n| n.eq_ignore_ascii_case(&m.name))
            };
            old.iter().find(same)
        };
        new.iter().map(|m| self.member(m, known(m))).collect()
    }

    pub(super) fn interface(&self, old: Option<&Node>) -> Result<Node, String> {
        let mut out = Node::new("Sections", &[], Vec::new());
        out.attrs = self.space("Sections", old);
        let olds: Vec<&Node> = old.into_iter().flat_map(|o| o.all("Section")).collect();
        for section in &self.body.sections {
            let was = olds.iter().find(|n| n.attr("Name") == Some(&section.name));
            let members: Vec<Node> = was
                .into_iter()
                .flat_map(|w| w.all("Member"))
                .cloned()
                .collect();
            let mut node = Node::new("Section", &[("Name", &section.name)], Vec::new());
            node.children = self.members(&section.members, &members)?;
            out.children.push(node);
        }
        // One that the editor does not list stays.
        for (i, was) in olds.iter().enumerate() {
            let name = was.attr("Name").unwrap_or_default();
            if !self.body.sections.iter().any(|s| s.name == name) {
                out.children
                    .insert(i.min(out.children.len()), Node::clone(was));
            }
        }
        Ok(out)
    }
}

fn wrapped(member: &Node) -> Node {
    let section = Node::new("Section", &[("Name", "Static")], vec![member.clone()]);
    Node::new("Sections", &[], vec![section])
}
