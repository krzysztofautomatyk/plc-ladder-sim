//! A changed block as a file for TIA Portal, which is the way back of `mirror`.
//!
//! The file that TIA Portal has just made of the block is the frame: what was not touched
//! goes back as it came. Only the changed networks, texts and members are new. What cannot
//! be said for sure, such as the version of an instruction that the block never had, is an
//! error with its place and never a guess. At the end the file is read again and has to show
//! the same as the editor.

mod check;
mod code;
mod graph;
mod interface;
mod names;
mod samples;
mod sequence;
mod statements;
#[cfg(test)]
#[allow(clippy::unwrap_used, clippy::indexing_slicing)]
mod tests;

pub use check::same;
use names::*;
pub use samples::Samples;

use super::mirror::{self, Body, Graph, Item, Member, Net, Part, Sequence, Step, Transition};
use super::xml::{self, Node};
use std::collections::HashMap;

/// What a block needs to know about the project around it.
#[derive(Debug, Clone, Copy)]
pub struct Around<'a> {
    /// Of TIA Portal, for example 19.
    pub version: u32,
    /// The language in which the project is edited.
    pub culture: &'a str,
    /// All of the CPU: blocks, types and tags.
    pub items: &'a [Item],
    /// Patterns for instructions that a block has not had yet.
    pub samples: &'a Samples,
}

struct Pen<'a> {
    around: &'a Around<'a>,
    body: &'a Body,
    /// Operands by their text, as TIA Portal has written them.
    places: HashMap<String, Node>,
    /// Boxes by their name.
    boxes: HashMap<String, Node>,
    /// Calls in STL and SCL by the name of what is called.
    calls: HashMap<String, Node>,
    /// Data types of the system with their versions.
    versions: HashMap<String, String>,
    /// The name spaces of the parts of the file.
    spaces: HashMap<String, Vec<(String, String)>>,
}

/// An operand without its number and the comment behind it.
fn plain_node(access: &Node) -> Node {
    let mut node = access.clone();
    node.attrs.retain(|(k, _)| k != "UId");
    let aside = ["LineComment", "Comment", "Blank", "NewLine"];
    node.children.retain(|c| !aside.contains(&c.name.as_str()));
    node
}

impl<'a> Pen<'a> {
    fn new(around: &'a Around<'a>, body: &'a Body, old: Option<&Node>) -> Self {
        let mut pen = Self {
            around,
            body,
            places: HashMap::new(),
            boxes: HashMap::new(),
            calls: HashMap::new(),
            versions: HashMap::new(),
            spaces: HashMap::new(),
        };
        if let Some(old) = old {
            pen.learn(old, false);
        }
        pen
    }

    fn learn(&mut self, node: &Node, words: bool) {
        let words = words || node.name == "StructuredText";
        let named = |n: &Node| n.attr("Name").unwrap_or_default().to_string();
        if let Some(space) = node.attr("xmlns") {
            let space = vec![("xmlns".to_string(), space.to_string())];
            self.spaces.entry(node.name.clone()).or_insert(space);
        }
        match node.name.as_str() {
            "Access" => {
                let scope = node.attr("Scope").unwrap_or_default();
                let call = ["CallInfo", "Instruction"]
                    .iter()
                    .find_map(|n| node.child(n));
                if let Some(call) = call {
                    let known = plain_node(node);
                    self.calls
                        .entry(named(call).to_lowercase())
                        .or_insert(known);
                } else if !words && !["LiteralConstant", "TypedConstant", "Label"].contains(&scope)
                {
                    let text = mirror::operand(node);
                    self.places.entry(text).or_insert_with(|| plain_node(node));
                }
            }
            "Part" => {
                self.boxes
                    .entry(named(node))
                    .or_insert_with(|| node.clone());
            }
            "Member" => {
                let kind = node.attr("Datatype").unwrap_or_default();
                if let Some(version) = node.attr("Version") {
                    self.versions.insert(kind.into(), version.into());
                }
            }
            _ => {}
        }
        node.children.iter().for_each(|c| self.learn(c, words));
    }

    /// The name space of a part, which tells the version of its form.
    fn space(&self, name: &str, old: Option<&Node>) -> Vec<(String, String)> {
        let own = old.and_then(|o| o.attr("xmlns"));
        if let Some(own) = own {
            return vec![("xmlns".into(), own.into())];
        }
        if let Some(known) = self.spaces.get(name) {
            return known.clone();
        }
        let new = self.around.version >= 19;
        let tail = match name {
            "FlgNet" => format!("NetworkSource/FlgNet/v{}", if new { 5 } else { 4 }),
            "StatementList" => format!("NetworkSource/StatementList/v{}", if new { 5 } else { 4 }),
            "StructuredText" => {
                format!("NetworkSource/StructuredText/v{}", if new { 4 } else { 3 })
            }
            _ => "Interface/v5".into(),
        };
        let space = format!("http://www.siemens.com/automation/Openness/SW/{tail}");
        vec![("xmlns".into(), space)]
    }

    fn callee(&self, name: &str) -> Option<&'a Item> {
        let code = |i: &&Item| ["FB", "FC"].contains(&i.class.as_str());
        let mut all = self.around.items.iter().filter(code);
        all.find(|i| i.name.eq_ignore_ascii_case(name))
    }

    /// Name, section and type of each parameter.
    fn pins_of<'i>(&self, item: &'i Item) -> impl Iterator<Item = (&'i str, &'i str, &'i str)> {
        let sections = item.body.iter().flat_map(|b| &b.sections);
        let sections =
            sections.filter(|s| ["Input", "Output", "InOut", "Return"].contains(&&*s.name));
        sections.flat_map(|s| {
            let members = s.members.iter().filter(|m| m.r#type != "Void");
            members.map(|m| (&*m.name, &*s.name, &*m.r#type))
        })
    }

    /// A text in its languages. One text for all of them replaces each that was there.
    fn languages(&self, new: &str, old: Vec<(String, String)>) -> Vec<(String, String)> {
        let pairs = old.iter().map(|(c, t)| (c.as_str(), t.as_str()));
        if mirror::chosen(pairs, self.around.culture) == new.trim() {
            return old;
        }
        let mut out = old;
        let mut put = |culture: &str, text: &str| match out.iter_mut().find(|(c, _)| c == culture) {
            Some((_, old)) => *old = text.into(),
            None => out.push((culture.into(), text.into())),
        };
        if new.starts_with('\u{1}') {
            for (culture, text) in new.split('\u{1}').filter_map(|p| p.split_once('\u{2}')) {
                put(culture, text);
            }
            return out;
        }
        put(self.around.culture, new);
        for (_, text) in out.iter_mut().filter(|(_, t)| !t.trim().is_empty()) {
            *text = new.into();
        }
        out
    }

    /// Sets the title or comment of a block or network.
    fn text(&self, object: &mut Node, composition: &str, new: &str) {
        let is_text = |n: &Node| {
            n.name == "MultilingualText" && n.attr("CompositionName") == Some(composition)
        };
        let list = match object.child("ObjectList") {
            Some(_) => object.child_mut("ObjectList"),
            None => {
                object
                    .children
                    .push(Node::new("ObjectList", &[], Vec::new()));
                object.children.last_mut()
            }
        };
        let Some(list) = list else { return };
        let old = list.children.iter().find(|n| is_text(n));
        let items = old.and_then(|o| o.child("ObjectList"));
        let known = items.into_iter().flat_map(|l| &l.children);
        let known = known.map(|i| (i.property("Culture").into(), i.property("Text").into()));
        let known: Vec<(String, String)> = known.collect();
        let texts = self.languages(new, known.clone());
        if texts == known {
            return;
        }
        let items = texts.iter().map(|(culture, text)| {
            let values = vec![
                Node::leaf("Culture", &[], culture),
                Node::leaf("Text", &[], text),
            ];
            let attrs = [("ID", ""), ("CompositionName", "Items")];
            let values = Node::new("AttributeList", &[], values);
            Node::new("MultilingualTextItem", &attrs, vec![values])
        });
        let items = Node::new("ObjectList", &[], items.collect());
        let attrs = [("ID", ""), ("CompositionName", composition)];
        let made = Node::new("MultilingualText", &attrs, vec![items]);
        match list.children.iter_mut().find(|n| is_text(n)) {
            Some(old) => *old = made,
            // The comment stands before the networks and the title behind them.
            None if composition == "Comment" => list.children.insert(0, made),
            None => list.children.push(made),
        }
    }

    fn network(&self, new: &Net, old: Option<&Node>) -> Result<Node, String> {
        let mut unit = old.cloned().unwrap_or_else(|| {
            let attrs = [("ID", ""), ("CompositionName", "CompileUnits")];
            Node::new("SW.Blocks.CompileUnit", &attrs, Vec::new())
        });
        let source = old.and_then(mirror::source);
        let of = |name: &str| source.filter(|s| s.name == name);
        let made = match (&new.graph, &new.text) {
            _ if new.language == "GRAPH" => {
                let sequence = self.body.sequence.as_ref().ok_or("there is no sequence")?;
                let old = of("Graph").ok_or(
                    "a new block of GRAPH has to be made in TIA Portal first; then its sequence \
                     can be sent",
                )?;
                Some(self.graph(sequence, old)?)
            }
            (_, Some(text)) if new.language.contains("STL") => {
                (!text.trim().is_empty()).then_some(self.stl(text, of("StatementList"))?)
            }
            (_, Some(text)) => (!text.is_empty()).then_some(self.scl(text, of("StructuredText"))?),
            (Some(graph), None) => self.flgnet(graph, of("FlgNet"))?,
            (None, None) => None,
        };
        let network = Node::new("NetworkSource", &[], made.into_iter().collect());
        let language = Node::leaf("ProgrammingLanguage", &[], &new.language);
        match unit.child_mut("AttributeList") {
            Some(list) => {
                for value in [network, language] {
                    put(list, value);
                }
            }
            None => {
                let list = Node::new("AttributeList", &[], vec![network, language]);
                unit.children.insert(0, list);
            }
        }
        self.text(&mut unit, "Comment", &new.comment);
        self.text(&mut unit, "Title", &new.title);
        Ok(unit)
    }

    /// The networks in their new order. One that did not change is the one of TIA Portal.
    fn networks(&self, old: &[Node]) -> Result<Vec<Node>, Vec<String>> {
        let known: Vec<Net> = old
            .iter()
            .map(|n| mirror::net(n, self.around.culture))
            .collect();
        let new = &self.body.networks;
        // The sequence of GRAPH stands beside its network and may have changed.
        let still = |net: &Net| net.language != "GRAPH";
        let mut used = vec![false; old.len()];
        let mut pairs: Vec<(Option<usize>, bool)> = vec![(None, false); new.len()];
        for (i, net) in new.iter().enumerate().filter(|(_, n)| still(n)) {
            let fits = |at: &usize| known.get(*at) == Some(net) && used.get(*at) == Some(&false);
            let found = Some(i).filter(fits).or_else(|| (0..old.len()).find(fits));
            if let (Some(at), Some(pair)) = (found, pairs.get_mut(i)) {
                *pair = (Some(at), true);
                if let Some(used) = used.get_mut(at) {
                    *used = true;
                }
            }
        }
        for (i, net) in new.iter().enumerate() {
            if pairs.get(i).is_some_and(|(at, _)| at.is_some()) {
                continue;
            }
            let free = known.iter().enumerate();
            let free = free.filter(|(at, _)| used.get(*at) == Some(&false));
            let best = free
                .map(|(at, old)| (alike(net, old) + usize::from(at == i), at))
                .max_by_key(|(score, at)| (*score, usize::MAX - at));
            if let (Some((1.., at)), Some(pair)) = (best, pairs.get_mut(i)) {
                pair.0 = Some(at);
                if let Some(used) = used.get_mut(at) {
                    *used = true;
                }
            }
        }
        let mut wrong = Vec::new();
        let mut out = Vec::new();
        for (i, (net, (at, whole))) in new.iter().zip(pairs).enumerate() {
            let old = at.and_then(|at| old.get(at));
            match old.filter(|_| whole) {
                Some(old) => out.push(old.clone()),
                None => match self.network(net, old) {
                    Ok(unit) => out.push(unit),
                    Err(e) => wrong.push(format!("network {}: {e}", i + 1)),
                },
            }
        }
        if wrong.is_empty() {
            Ok(out)
        } else {
            Err(wrong)
        }
    }
}

/// How much two networks have in common.
fn alike(a: &Net, b: &Net) -> usize {
    let parts = |n: &Net| {
        n.graph
            .as_ref()
            .map(|g| g.parts.clone())
            .unwrap_or_default()
    };
    let (one, two) = (parts(a), parts(b));
    let same = one.iter().filter(|p| {
        let twin = |q: &&Part| q.id == p.id && q.name == p.name;
        two.iter().any(|q| twin(&q))
    });
    let lines = |n: &Net| n.text.clone().unwrap_or_default();
    let (first, second) = (lines(a), lines(b));
    let there: Vec<&str> = second.lines().filter(|l| !l.trim().is_empty()).collect();
    let common = first.lines().filter(|l| there.contains(l)).count();
    let title = usize::from(!a.title.is_empty() && a.title == b.title) * 3;
    let graph = usize::from(a.language == "GRAPH" && b.language == "GRAPH");
    2 * same.count() + 2 * common + title + graph
}

/// Replaces a value in an `AttributeList`, or puts it where the alphabet wants it.
fn put(list: &mut Node, value: Node) {
    if let Some(old) = list.child_mut(&value.name) {
        *old = value;
        return;
    }
    let at = list.children.iter().position(|c| c.name > value.name);
    list.children
        .insert(at.unwrap_or(list.children.len()), value);
}

/// Numbers for the objects that have none yet.
fn numbered(node: &mut Node) {
    fn highest(node: &Node) -> u32 {
        let own = node
            .attr("ID")
            .and_then(|id| u32::from_str_radix(id, 16).ok());
        let inner = node.children.iter().map(highest).max();
        own.max(inner).unwrap_or(0)
    }
    fn give(node: &mut Node, next: &mut u32) {
        if node.attr("ID") == Some("") {
            *next += 1;
            node.set("ID", &format!("{next:X}"));
        }
        node.children.iter_mut().for_each(|c| give(c, next));
    }
    let mut next = highest(node);
    give(node, &mut next);
}

/// The frame of a block that TIA Portal does not have yet.
fn frame(item: &Item, around: &Around) -> Result<Node, String> {
    let class = match item.class.as_str() {
        "DB" => "GlobalDB",
        class @ ("OB" | "FB" | "FC" | "GlobalDB" | "InstanceDB") => class,
        other => return Err(format!("a new {other} cannot be sent")),
    };
    let of = item
        .body
        .as_ref()
        .and_then(|b| b.facts.get("InstanceOfName"));
    let class = if of.is_some() { "InstanceDB" } else { class };
    let data = class.ends_with("DB");
    let mut list = Node::new("AttributeList", &[], Vec::new());
    let mut add = |name: &str, text: &str| put(&mut list, Node::leaf(name, &[], text));
    let cyclic = class == "OB" && item.number == 1;
    add("AutoNumber", if item.number > 0 { "false" } else { "true" });
    if item.number > 0 {
        add("Number", &item.number.to_string());
    }
    add("MemoryLayout", "Optimized");
    add("Name", &item.name);
    if around.version >= 19 {
        add("Namespace", "");
    }
    let language = match item.language.as_str() {
        _ if data => "DB",
        "" => "LAD",
        own => own,
    };
    add("ProgrammingLanguage", language);
    if class == "OB" && (cyclic || item.number >= 123) {
        add("SecondaryType", "ProgramCycle");
    } else if class == "OB" {
        return Err("a new OB that is not cyclic has to be made in TIA Portal first".into());
    }
    if let Some(of) = of {
        let upper = of.to_ascii_uppercase();
        let library = match upper.split('_').next().unwrap_or_default() {
            _ if around.items.iter().any(|i| i.name.eq_ignore_ascii_case(of)) => None,
            "TON" | "TOF" | "TP" | "TONR" => Some("IEC_TIMER"),
            "CTU" | "CTD" | "CTUD" => Some("IEC_COUNTER"),
            "IEC" if ["IEC_TIMER", "IEC_COUNTER"].contains(&&*upper) => Some(&*upper),
            _ => return Err(format!("the block {of} of this instance is not known")),
        };
        add("InstanceOfName", library.unwrap_or(of));
        if let Some(library) = library {
            add("OfSystemLibElement", library);
            add("OfSystemLibVersion", "1.0");
        }
    } else {
        put(&mut list, Node::new("Interface", &[], Vec::new()));
    }
    let name = format!("SW.Blocks.{class}");
    let objects = Node::new("ObjectList", &[], Vec::new());
    let block = Node::new(&name, &[("ID", "0")], vec![list, objects]);
    let version = format!("V{}", around.version);
    let engineering = Node::new("Engineering", &[("version", &version)], Vec::new());
    Ok(Node::new("Document", &[], vec![engineering, block]))
}

/// The file of a block. `old` is what TIA Portal has now; a new block has none.
pub fn block(item: &Item, old: Option<&str>, around: &Around) -> Result<String, Vec<String>> {
    let one = |e: String| vec![e];
    let body = item
        .body
        .as_ref()
        .ok_or_else(|| one("the block is empty".into()))?;
    if item.protected || item.language.starts_with("F_") {
        return Err(one(
            "protected blocks and those of the safety program are changed in TIA Portal only"
                .into(),
        ));
    }
    if item.kind != "block" {
        return Err(one(
            "data types cannot be imported this way; use the source for TIA Portal".into(),
        ));
    }
    let mut root = match old {
        Some(text) => xml::parse(text).map_err(one)?,
        None => frame(item, around).map_err(one)?,
    };
    let known = old.map(|_| root.clone());
    let pen = Pen::new(around, body, known.as_ref());
    let block = root.children.iter_mut().find(|n| n.name.starts_with("SW."));
    let block = block.ok_or_else(|| one("the file has no block".into()))?;
    let of_library = old.is_none()
        && block
            .child("AttributeList")
            .is_some_and(|l| l.child("Interface").is_none());

    let mut wrong = Vec::new();
    if let Some(list) = block.child_mut("AttributeList") {
        let interface = list.child("Interface").and_then(|i| i.child("Sections"));
        if interface.is_some() || !of_library {
            match pen.interface(interface) {
                Ok(sections) => put(list, Node::new("Interface", &[], vec![sections])),
                Err(e) => wrong.push(format!("the interface: {e}")),
            }
        }
        for (name, value) in &body.facts {
            // What an instance is made of is not changed here.
            let fixed = [
                "InstanceOfName",
                "SecondaryType",
                "ArrayDataType",
                "ArrayLimitUpperBound",
            ];
            let own = list.child(name).map_or("", |n| n.text.trim());
            if own != value && !fixed.contains(&name.as_str()) {
                put(list, Node::leaf(name, &[], value));
            }
        }
    }
    let is_unit = |n: &Node| n.name == "SW.Blocks.CompileUnit";
    let list = block.child("ObjectList").map(|l| l.children.clone());
    let list = list.unwrap_or_default();
    let units: Vec<Node> = list.iter().filter(|n| is_unit(n)).cloned().collect();
    let networks = match pen.networks(&units) {
        Ok(networks) => networks,
        Err(more) => {
            wrong.extend(more);
            Vec::new()
        }
    };
    if !wrong.is_empty() {
        return Err(wrong);
    }
    let first = list.iter().position(is_unit);
    let behind = list.iter().rposition(is_unit).map_or(0, |at| at + 1);
    let mut objects: Vec<Node> = list.iter().take(first.unwrap_or(0)).cloned().collect();
    objects.extend(networks);
    objects.extend(list.into_iter().skip(behind));
    match block.child_mut("ObjectList") {
        Some(list) => list.children = objects,
        None => block.children.push(Node::new("ObjectList", &[], objects)),
    }
    pen.text(block, "Comment", &body.comment);
    pen.text(block, "Title", &body.title);
    numbered(&mut root);

    let text = format!(
        "<?xml version=\"1.0\" encoding=\"utf-8\"?>\n{}\n",
        root.write()
    );
    let mut read = mirror::body(&text, around.culture).map_err(one)?;
    if of_library {
        // The members come from what it is an instance of, and with them their start values.
        read.sections.clone_from(&body.sections);
        let kind = body
            .facts
            .get("InstanceOfName")
            .cloned()
            .unwrap_or_default();
        let members = body
            .sections
            .iter()
            .flat_map(|s| &s.members)
            .cloned()
            .collect();
        let whole = Member {
            r#type: kind.clone(),
            members,
            ..Member::default()
        };
        if !pen.is_plain(&whole) {
            return Err(one(
                "send the new instance first; its own start values can be changed after that"
                    .into(),
            ));
        }
        read.facts.insert("InstanceOfName".into(), kind);
    }
    let wrong = pen.differences(&read);
    if wrong.is_empty() {
        Ok(text)
    } else {
        let told = wrong.into_iter();
        Err(told
            .map(|w| format!("{w}: the file would not say the same as the editor"))
            .collect())
    }
}
