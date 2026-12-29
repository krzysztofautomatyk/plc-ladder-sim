//! Interfaces, networks and operands of a block.

use super::*;

// ---------------------------------------------------------------------------
// One file
// ---------------------------------------------------------------------------

pub fn body(text: &str, culture: &str) -> Result<Body, String> {
    let root = xml::parse(text)?;
    let object = root
        .children
        .iter()
        .find(|n| n.name.starts_with("SW."))
        .ok_or("the file has no object of a program")?;
    let mut out = Body {
        title: comment_in(object, "Title", culture),
        comment: comment_in(object, "Comment", culture),
        ..Body::default()
    };
    for key in [
        "HeaderAuthor",
        "HeaderFamily",
        "HeaderName",
        "HeaderVersion",
        "MemoryLayout",
        "InstanceOfName",
        "ArrayDataType",
        "ArrayLimitUpperBound",
        "SecondaryType",
        "CyclicTime",
        "PhaseOffset",
        "PhaseShift",
    ] {
        let value = object.property(key);
        if !value.is_empty() {
            out.facts.insert(key.into(), value.into());
        }
    }
    let interface = object
        .child("AttributeList")
        .and_then(|a| a.child("Interface")?.child("Sections"));
    out.sections = sections(interface, culture);
    for node in object.all("ObjectList").flat_map(|l| &l.children) {
        match node.name.as_str() {
            "SW.Blocks.CompileUnit" => {
                let unit = net(node, culture);
                if let Some(graph) = source(node).filter(|s| s.name == "Graph") {
                    out.sequence = Some(sequence(graph));
                }
                out.networks.push(unit);
            }
            "SW.Tags.PlcTag" | "SW.Tags.PlcUserConstant" => {
                let constant = node.name == "SW.Tags.PlcUserConstant";
                out.tags.push(Tag {
                    name: node.property("Name").into(),
                    r#type: node.property("DataTypeName").into(),
                    address: node
                        .property(if constant { "Value" } else { "LogicalAddress" })
                        .into(),
                    comment: comment_in(node, "Comment", culture),
                    constant,
                    ..Tag::default()
                });
            }
            name if name.ends_with("TableEntry") => out.tags.push(Tag {
                name: node.property("Name").into(),
                r#type: node.property("DisplayFormat").into(),
                address: node.property("Address").into(),
                comment: comment_in(node, "Comment", culture),
                ..Tag::default()
            }),
            _ => {}
        }
    }
    Ok(out)
}

/// Between the texts of several languages: `\u{1}en-GB\u{2}text\u{1}sv-SE\u{2}text`.
const LANGUAGE: char = '\u{1}';

const TEXT: char = '\u{2}';

/// One text when all languages say the same, else all of them, that of the project first.
pub fn chosen<'a>(texts: impl Iterator<Item = (&'a str, &'a str)>, culture: &str) -> String {
    let mut texts: Vec<(&str, &str)> = texts
        .map(|(c, t)| (c, t.trim()))
        .filter(|(_, t)| !t.is_empty())
        .collect();
    texts.sort_by_key(|(c, _)| *c != culture);
    let Some((_, first)) = texts.first() else {
        return String::new();
    };
    if texts.iter().all(|(_, t)| t == first) {
        return first.to_string();
    }
    let all = texts.iter();
    all.map(|(c, t)| format!("{LANGUAGE}{c}{TEXT}{t}"))
        .collect()
}

/// One of the languages of a text, the first one when it has not the wanted one.
pub fn in_language<'a>(text: &'a str, language: &str) -> &'a str {
    if !text.starts_with(LANGUAGE) {
        return text;
    }
    let mut all = text
        .split(LANGUAGE)
        .filter_map(|part| part.split_once(TEXT));
    let first = all.clone().next();
    let own = all.find(|(c, _)| *c == language);
    own.or(first).map_or("", |(_, t)| t)
}

pub fn comment_in(object: &Node, composition: &str, culture: &str) -> String {
    let lists = object.all("ObjectList").flat_map(|l| &l.children);
    let texts = lists.filter(|n| n.attr("CompositionName") == Some(composition));
    let items = texts
        .flat_map(|t| t.all("ObjectList"))
        .flat_map(|l| &l.children);
    chosen(
        items.map(|i| (i.property("Culture"), i.property("Text"))),
        culture,
    )
}

pub(super) fn member_comment(member: &Node, culture: &str) -> String {
    let texts = member.all("Comment").flat_map(|c| &c.children);
    chosen(
        texts.map(|t| (t.attr("Lang").unwrap_or_default(), t.text.as_str())),
        culture,
    )
}

pub(in crate::tia) fn sections(interface: Option<&Node>, culture: &str) -> Vec<Section> {
    let all = interface.into_iter().flat_map(|s| s.all("Section"));
    all.map(|s| Section {
        name: s.attr("Name").unwrap_or_default().into(),
        members: s.all("Member").map(|m| member(m, culture)).collect(),
    })
    .collect()
}

fn member(node: &Node, culture: &str) -> Member {
    let access = access_of(node);
    let no = [
        (access.accessible, 'a'),
        (access.writable, 'w'),
        (access.visible, 'v'),
    ];
    // The parts of a data type stand in sections of their own.
    let inner = node
        .all("Sections")
        .flat_map(|s| s.all("Section"))
        .flat_map(|s| s.all("Member"));
    Member {
        name: node.attr("Name").unwrap_or_default().into(),
        r#type: node.attr("Datatype").unwrap_or_default().into(),
        start: node
            .child("StartValue")
            .map_or(String::new(), |v| v.text.trim().into()),
        comment: member_comment(node, culture),
        retain: access.retain,
        setpoint: access.setpoint,
        no: no.iter().filter(|(yes, _)| !yes).map(|(_, c)| c).collect(),
        elements: node
            .all("Subelement")
            .filter_map(|e| {
                let value = e.child("StartValue")?.text.trim().to_string();
                Some((e.attr("Path")?.to_string(), value))
            })
            .collect(),
        members: node
            .all("Member")
            .chain(inner)
            .map(|m| member(m, culture))
            .collect(),
    }
}

pub(in crate::tia) fn source(unit: &Node) -> Option<&Node> {
    let list = unit.child("AttributeList")?;
    list.child("NetworkSource")?.children.first()
}

pub(in crate::tia) fn net(unit: &Node, culture: &str) -> Net {
    let mut out = Net {
        title: comment_in(unit, "Title", culture),
        comment: comment_in(unit, "Comment", culture),
        language: unit.property("ProgrammingLanguage").into(),
        ..Net::default()
    };
    match source(unit) {
        Some(s) if s.name == "FlgNet" => out.graph = Some(graph(s)),
        Some(s) if s.name == "StatementList" => out.text = Some(statements(s, culture)),
        Some(s) if s.name == "StructuredText" => {
            let mut text = String::new();
            s.children.iter().for_each(|n| scl(n, &mut text));
            out.text = Some(text);
        }
        _ => {}
    }
    out
}

// ---------------------------------------------------------------------------
// Names
// ---------------------------------------------------------------------------

/// Whether TIA Portal writes the name without quotes behind a dot.
pub(in crate::tia) fn plain(name: &str) -> bool {
    let mut chars = name.chars();
    chars.next().is_some_and(|c| c.is_alphabetic() || c == '_')
        && chars.all(|c| c.is_alphanumeric() || c == '_')
}

pub(super) fn slice(modifier: &str) -> String {
    format!(".%{}", modifier.to_uppercase())
}

fn component(node: &Node, first: bool, local: bool, out: &mut String) {
    let name = node.attr("Name").unwrap_or_default();
    match (first, local, plain(name)) {
        (true, true, true) => out.push_str(&format!("#{name}")),
        (true, true, false) => out.push_str(&format!("#\"{name}\"")),
        // TIA Portal keeps the two as tags.
        (true, false, _) if ["TRUE", "FALSE"].contains(&name) => out.push_str(name),
        (true, false, _) => out.push_str(&format!("\"{name}\"")),
        (false, _, true) => out.push_str(name),
        (false, _, false) => out.push_str(&format!("\"{name}\"")),
    }
    if node.attr("AccessModifier") == Some("Array") {
        let index: Vec<String> = node.all("Access").map(operand).collect();
        out.push_str(&format!("[{}]", index.join(", ")));
    }
    if let Some(modifier) = node.attr("SliceAccessModifier") {
        out.push_str(&slice(modifier));
    }
}

fn symbol(node: &Node, scope: &str) -> String {
    let mut out = String::new();
    let local = matches!(scope, "LocalVariable" | "LocalConstant");
    for (i, part) in node.all("Component").enumerate() {
        if i > 0 {
            out.push('.');
        }
        component(part, i == 0, local, &mut out);
    }
    out
}

pub(super) fn width(name: &str) -> &'static str {
    match name.to_lowercase().as_str() {
        "bool" | "bit" => "",
        "byte" | "sint" | "usint" | "char" => "B",
        "word" | "int" | "uint" => "W",
        "dword" | "dint" | "udint" | "real" | "time" | "double" => "D",
        _ => "?",
    }
}

/// An absolute address such as `%DB5.DBW2` or `%MD20`.
pub(super) fn absolute(node: &Node) -> String {
    let bits: u32 = node
        .attr("BitOffset")
        .and_then(|b| b.parse().ok())
        .unwrap_or_default();
    let kind = node.attr("Type").unwrap_or_default();
    if kind == "Block_DB" {
        // To open a block: its number stands where the bits are otherwise.
        return format!(
            "%DB{}",
            node.attr("BlockNumber")
                .map_or(bits.to_string(), String::from)
        );
    }
    let at = match width(kind) {
        "" => format!("X{}.{}", bits / 8, bits % 8),
        w => format!("{w}{}", bits / 8),
    };
    let short = at.trim_start_matches('X');
    let area = node.attr("Area").unwrap_or_default();
    match (area, node.attr("BlockNumber")) {
        ("DB", Some(n)) => format!("%DB{n}.DB{at}"),
        ("DB", None) => format!("%DB{at}"),
        ("Memory", _) => format!("%M{short}"),
        ("Input", _) => format!("%I{short}"),
        ("Output", _) => format!("%Q{short}"),
        ("PeripheryInput", _) => format!("%I{short}:P"),
        ("PeripheryOutput", _) => format!("%Q{short}:P"),
        ("Local", _) => format!("%L{short}"),
        ("Timer", _) => format!("%T{bits}"),
        ("Counter", _) => format!("%C{bits}"),
        (area, _) => format!("{area} {at}"),
    }
}

fn indirect(node: &Node) -> String {
    let area = match node.attr("Area").unwrap_or_default() {
        "Local" => "L",
        "Memory" => "M",
        "Input" => "I",
        "Output" => "Q",
        "DB" => "DB",
        "DI" => "DI",
        _ => "",
    };
    let w = width(node.attr("Width").unwrap_or_default());
    if let Some(register) = node.attr("Register") {
        let bits: u32 = node
            .attr("BitOffset")
            .and_then(|b| b.parse().ok())
            .unwrap_or_default();
        return format!("{area}{w}[{register}, P#{}.{}]", bits / 8, bits % 8);
    }
    let inner: Vec<String> = node.all("Access").map(operand).collect();
    format!("{area}{w}[{}]", inner.join(", "))
}

pub(super) fn constant(node: &Node, scope: &str) -> String {
    if let Some(name) = node.attr("Name") {
        return match scope {
            "LocalConstant" => format!("#{name}"),
            _ => format!("\"{name}\""),
        };
    }
    let value = node.child("ConstantValue").map_or("", |v| v.text.as_str());
    value.to_string()
}

/// The text of an operand as the editors of TIA Portal show it.
pub fn operand(access: &Node) -> String {
    let scope = access.attr("Scope").unwrap_or_default();
    let Some(node) = access.children.iter().find(|n| n.name != "LineComment") else {
        return String::new();
    };
    match node.name.as_str() {
        "Symbol" => symbol(node, scope),
        "Constant" => constant(node, scope),
        "Address" => absolute(node),
        "Indirect" => indirect(node),
        "Label" => node.attr("Name").unwrap_or_default().into(),
        "CallInfo" | "Instruction" => node.attr("Name").unwrap_or_default().into(),
        other => format!("<{other}>"),
    }
}

pub(super) fn instance(node: &Node) -> String {
    let Some(instance) = node.child("Instance") else {
        return String::new();
    };
    symbol(instance, instance.attr("Scope").unwrap_or_default())
}

// ---------------------------------------------------------------------------
// LAD and FBD
// ---------------------------------------------------------------------------

pub(in crate::tia) fn uid(node: &Node) -> u32 {
    let id = node.attr("UId").and_then(|id| id.parse().ok());
    id.unwrap_or_default()
}
