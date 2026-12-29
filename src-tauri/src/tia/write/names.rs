//! Operands: from the text that the editors show to the names and values of a file.

use super::*;

/// One name of a path, with what stands in its brackets and the slice behind it.
#[derive(Debug, Default)]
pub(super) struct Part1 {
    pub(super) name: String,
    pub(super) index: Vec<String>,
    pub(super) slice: String,
}

/// The signs of a text without what stands in quotes and comments.
fn signs(text: &str) -> Vec<(usize, char)> {
    let mut out = Vec::new();
    let mut at = 0;
    while let Some(rest) = text.get(at..).filter(|r| !r.is_empty()) {
        let c = rest.chars().next().unwrap_or(' ');
        let to = |end: &str, from: usize| {
            let found = rest.get(from..).and_then(|r| r.find(end));
            found.map_or(rest.len(), |i| from + i + end.len())
        };
        at += match c {
            '"' => to("\"", 1),
            '\'' => to("'", 1),
            '/' if rest.starts_with("//") => to("\n", 2),
            '(' if rest.starts_with("(*") => to("*)", 2),
            c => {
                out.push((at, c));
                c.len_utf8()
            }
        };
    }
    out
}

/// The place behind the bracket that closes the first one of the text.
pub(super) fn closing(text: &str) -> Option<usize> {
    let mut depth = 0_usize;
    for (i, c) in signs(text) {
        match c {
            '(' | '[' => depth += 1,
            ')' | ']' => {
                depth = depth.checked_sub(1)?;
                if depth == 0 {
                    return Some(i + 1);
                }
            }
            _ => {}
        }
    }
    None
}

/// Splits at the commas that stand in no bracket.
pub(super) fn listed(text: &str) -> Vec<&str> {
    let (mut depth, mut from) = (0_i32, 0);
    let mut out = Vec::new();
    for (i, c) in signs(text) {
        match c {
            '(' | '[' => depth += 1,
            ')' | ']' => depth -= 1,
            ',' if depth == 0 => {
                out.push(text.get(from..i).unwrap_or_default());
                from = i + 1;
            }
            _ => {}
        }
    }
    out.push(text.get(from..).unwrap_or_default());
    out
}

/// How much of the text is blank or a comment before the first word.
pub(super) fn leading(text: &str) -> usize {
    let mut at = 0;
    while let Some(rest) = text.get(at..) {
        let blank = rest.len() - rest.trim_start().len();
        let own = |end: &str| rest.find(end).map_or(rest.len(), |i| i + end.len());
        at += match blank {
            0 if rest.starts_with("(*") => own("*)"),
            0 if rest.starts_with("//") => own("\n"),
            0 => return at,
            blank => blank,
        };
    }
    text.len()
}

pub(super) fn word(text: &str) -> &str {
    let end = text.find(|c: char| !c.is_alphanumeric() && c != '_');
    text.get(..end.unwrap_or(text.len())).unwrap_or_default()
}

fn name(text: &str) -> Option<(&str, usize)> {
    if let Some(rest) = text.strip_prefix('"') {
        let end = rest.find('"')?;
        return Some((rest.get(..end)?, end + 2));
    }
    let own = word(text);
    (!own.is_empty()).then_some((own, own.len()))
}

/// `#a.b[#i, 2]."c d".%X3`: whether it is local, its names, and how long it is.
pub(super) fn path(text: &str) -> Option<(bool, Vec<Part1>, usize)> {
    let local = text.starts_with('#');
    let mut at = usize::from(local);
    let mut out: Vec<Part1> = Vec::new();
    loop {
        let (own, used) = name(text.get(at..)?)?;
        at += used;
        let mut part = Part1 {
            name: own.into(),
            ..Part1::default()
        };
        let rest = text.get(at..)?;
        if rest.starts_with('[') {
            let end = closing(rest)?;
            let inner = rest.get(1..end - 1)?;
            part.index = listed(inner).into_iter().map(String::from).collect();
            at += end;
        }
        let rest = text.get(at..)?;
        if let Some(slice) = rest.strip_prefix(".%") {
            let own = word(slice);
            part.slice = own.to_lowercase();
            at += 2 + own.len();
            out.push(part);
            break;
        }
        out.push(part);
        let goes_on = rest.strip_prefix('.').and_then(|r| r.chars().next());
        if !goes_on.is_some_and(|c| c == '"' || c == '_' || c.is_alphanumeric()) {
            break;
        }
        at += 1;
    }
    Some((local, out, at))
}

fn bits(text: &str) -> Option<u32> {
    let (byte, bit) = text.split_once('.').unwrap_or((text, "0"));
    let (byte, bit): (u32, u32) = (byte.parse().ok()?, bit.parse().ok()?);
    (bit < 8).then_some(byte.checked_mul(8)?.checked_add(bit)?)
}

/// `X`, `B`, `W` or `D` in front of the number, and nothing for a bit.
fn sized(text: &str) -> Option<(&'static str, u32)> {
    let (kind, rest) = match text.chars().next()? {
        'X' => ("Bool", text.get(1..)?),
        'B' => ("Byte", text.get(1..)?),
        'W' => ("Word", text.get(1..)?),
        'D' => ("DWord", text.get(1..)?),
        _ => ("Bool", text),
    };
    if (kind == "Bool") != rest.contains('.') {
        return None;
    }
    Some((kind, bits(rest)?))
}

/// `%MW20`, `%I0.0:P`, `%DB5.DBX0.1`, `%T3`
fn address(text: &str) -> Option<Node> {
    let text = text.strip_prefix('%')?.to_ascii_uppercase();
    let make = |area: &str, kind: &str, bit: u32, block: Option<&str>| {
        let bit = bit.to_string();
        let mut attrs = vec![("Area", area), ("Type", kind)];
        attrs.extend(block.map(|n| ("BlockNumber", n)));
        attrs.push(("BitOffset", &bit));
        Some(Node::new("Address", &attrs, Vec::new()))
    };
    if let Some(rest) = text.strip_prefix("DB") {
        if let Some((number, inside)) = rest.split_once(".DB") {
            number.parse::<u32>().ok()?;
            let (kind, bit) = sized(inside)?;
            return make("DB", kind, bit, Some(number));
        }
        if let Ok(number) = rest.parse() {
            return make("DB", "Block_DB", number, None);
        }
        let (kind, bit) = sized(rest).filter(|_| rest.starts_with(['X', 'B', 'W', 'D']))?;
        return make("DB", kind, bit, None);
    }
    let (text, outside) = match text.strip_suffix(":P") {
        Some(rest) => (rest, true),
        None => (text.as_str(), false),
    };
    let (area, rest) = (text.get(..1)?, text.get(1..)?);
    let area = match (area, outside) {
        ("T", false) => return make("Timer", "Timer", rest.parse().ok()?, None),
        ("C", false) => return make("Counter", "Counter", rest.parse().ok()?, None),
        ("M", false) => "Memory",
        ("L", false) => "Local",
        ("I", false) => "Input",
        ("Q", false) => "Output",
        ("I", true) => "PeripheryInput",
        ("Q", true) => "PeripheryOutput",
        _ => return None,
    };
    let (kind, bit) = sized(rest)?;
    make(area, kind, bit, None)
}

/// The type of a value that says nothing about it itself.
fn usual(text: &str) -> &'static str {
    let digits = text.trim_start_matches(['-', '+']);
    if text.starts_with('\'') {
        return if text.chars().count() == 3 {
            "Char"
        } else {
            "String"
        };
    }
    if let Some(hex) = digits.strip_prefix("16#") {
        return match hex.replace('_', "").len() {
            0..=4 => "Word",
            5..=8 => "DWord",
            _ => "LWord",
        };
    }
    if digits.contains('.') {
        return "Real";
    }
    match text.replace('_', "").parse::<i64>() {
        Ok(n) if i16::try_from(n).is_ok() => "Int",
        Ok(n) if i32::try_from(n).is_ok() => "DInt",
        Ok(_) => "LInt",
        Err(_) => "Word",
    }
}

/// A value: `5`, `16#FF`, `T#5s`, `'text'`, `TRUE`. `kind` is the type at its pin.
pub(super) fn constant(text: &str, kind: &str) -> Result<Node, String> {
    let wrong = || format!("„{text}” is no operand and no constant");
    let access = |scope: &str, inner: Vec<Node>| {
        let constant = Node::new("Constant", &[], inner);
        Node::new("Access", &[("Scope", scope)], vec![constant])
    };
    if text.to_ascii_uppercase().starts_with("P#") {
        return Err(format!("the pointer {text} is new; write it in TIA Portal"));
    }
    crate::s7::value::literal(text).ok_or_else(wrong)?;
    let value = Node::leaf("ConstantValue", &[], text);
    let typed = text
        .split_once('#')
        .is_some_and(|(kind, _)| !kind.is_empty() && !kind.bytes().all(|b| b.is_ascii_digit()));
    if typed && !text.starts_with('\'') {
        return Ok(access("TypedConstant", vec![value]));
    }
    let kind = match text.to_ascii_uppercase().as_str() {
        "TRUE" | "FALSE" => "Bool",
        _ if kind.is_empty() || kind.contains(['"', '[', ' ']) => usual(text),
        _ if ["Variant", "Any", "Void"].contains(&kind) => usual(text),
        _ => kind,
    };
    Ok(access(
        "LiteralConstant",
        vec![Node::leaf("ConstantType", &[], kind), value],
    ))
}

impl Pen<'_> {
    /// Whether the name is a constant of this block or of the CPU.
    fn is_constant(&self, name: &str, local: bool) -> bool {
        let same = |n: &str| n.eq_ignore_ascii_case(name);
        if local {
            let own = self.body.sections.iter().filter(|s| s.name == "Constant");
            return own.flat_map(|s| &s.members).any(|m| same(&m.name));
        }
        let tables = self.around.items.iter().filter(|i| i.kind == "tags");
        let tags = tables.filter_map(|i| i.body.as_ref()).flat_map(|b| &b.tags);
        tags.filter(|t| t.constant).any(|t| same(&t.name))
    }

    pub(super) fn scope(&self, local: bool, parts: &[Part1]) -> &'static str {
        let one = match parts {
            [p] if p.index.is_empty() && p.slice.is_empty() => Some(&p.name),
            _ => None,
        };
        match (one.is_some_and(|n| self.is_constant(n, local)), local) {
            (true, true) => "LocalConstant",
            (true, false) => "GlobalConstant",
            (false, true) => "LocalVariable",
            (false, false) => "GlobalVariable",
        }
    }

    /// The names one behind the other, as LAD, FBD, STL and GRAPH have them.
    pub(super) fn components(&self, parts: &[Part1]) -> Result<Vec<Node>, String> {
        let mut out = Vec::new();
        for part in parts {
            let mut node = Node::new("Component", &[("Name", &part.name)], Vec::new());
            if !part.slice.is_empty() {
                node.set("SliceAccessModifier", &part.slice);
            }
            if !part.index.is_empty() {
                node.set("AccessModifier", "Array");
                let index = part.index.iter().map(|i| self.access(i, "DInt"));
                node.children = index.collect::<Result<_, _>>()?;
            }
            out.push(node);
        }
        Ok(out)
    }

    /// `DBW[#x]`, `LW[AR1, P#2.4]`
    fn indirect(&self, text: &str) -> Option<Result<Node, String>> {
        let (head, inner) = text.strip_suffix(']')?.split_once('[')?;
        let (area, size) = [
            ("DB", "DB"),
            ("DI", "DI"),
            ("L", "Local"),
            ("M", "Memory"),
            ("I", "Input"),
            ("Q", "Output"),
            ("", ""),
        ]
        .iter()
        .find_map(|(short, area)| {
            let size = head.strip_prefix(short)?;
            let width = match size {
                "" => "Bit",
                "B" => "Byte",
                "W" => "Word",
                "D" => "Double",
                _ => return None,
            };
            Some((*area, width))
        })?;
        let mut node = Node::new("Indirect", &[("Width", size)], Vec::new());
        if !area.is_empty() {
            node.set("Area", area);
        }
        match inner.split_once(',') {
            Some((register, offset)) => {
                let offset = offset.trim().strip_prefix("P#").and_then(bits)?;
                node.set("Register", register.trim());
                node.set("BitOffset", &offset.to_string());
            }
            None => match self.access(inner, "DWord") {
                Ok(inner) => node.children.push(inner),
                Err(e) => return Some(Err(e)),
            },
        }
        Some(Ok(Node::new("Access", &[("Scope", "Address")], vec![node])))
    }

    /// An operand from its text. What the block already uses is written as TIA Portal did.
    pub(super) fn access(&self, text: &str, kind: &str) -> Result<Node, String> {
        let text = text.trim();
        let wrong = || format!("„{text}” is no operand");
        if let Some(known) = self.places.get(text) {
            return Ok(known.clone());
        }
        match text.chars().next() {
            None => Err("an operand is missing".into()),
            Some('%') => {
                let inner = vec![address(text).ok_or_else(wrong)?];
                Ok(Node::new("Access", &[("Scope", "Address")], inner))
            }
            Some('#' | '"') => {
                let (local, parts, used) = path(text).ok_or_else(wrong)?;
                if used != text.len() {
                    return Err(wrong());
                }
                let scope = self.scope(local, &parts);
                let inner = match parts.first() {
                    Some(p) if scope.ends_with("Constant") => {
                        Node::new("Constant", &[("Name", &p.name)], Vec::new())
                    }
                    _ => Node::new("Symbol", &[], self.components(&parts)?),
                };
                Ok(Node::new("Access", &[("Scope", scope)], vec![inner]))
            }
            Some(_) => match self.indirect(text) {
                Some(found) => found,
                None => constant(text, kind),
            },
        }
    }

    /// The place of the values of a timer, a counter or an FB.
    pub(super) fn instance(&self, text: &str) -> Result<Node, String> {
        let wrong = || format!("„{text}” is no instance");
        let (local, parts, used) = path(text).ok_or_else(wrong)?;
        if used != text.len() {
            return Err(wrong());
        }
        let scope = if local {
            "LocalVariable"
        } else {
            "GlobalVariable"
        };
        let inner = self.components(&parts)?;
        Ok(Node::new("Instance", &[("Scope", scope)], inner))
    }
}
