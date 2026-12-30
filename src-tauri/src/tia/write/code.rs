//! SCL word by word, and the statements in the actions of GRAPH, which have fewer words.

use super::*;

const KEYWORDS: &str = "IF THEN ELSIF ELSE END_IF CASE OF END_CASE FOR TO BY DO END_FOR WHILE \
END_WHILE REPEAT UNTIL END_REPEAT CONTINUE EXIT RETURN GOTO AND OR XOR NOT MOD DIV REGION END_REGION";

/// Two signs that belong together.
const PAIRS: [&str; 12] = [
    ":=", "=>", "<=", ">=", "<>", "**", "+=", "-=", "*=", "/=", "?=", "..",
];

fn gap(kind: &str, n: usize) -> Node {
    match n {
        1 => Node::new(kind, &[], Vec::new()),
        n => Node::new(kind, &[("Num", &n.to_string())], Vec::new()),
    }
}

fn sign(text: &str) -> Node {
    Node::new("Token", &[("Text", text)], Vec::new())
}

/// How long a value is: `16#FF`, `T#1h_2m`, `3.5E-3`, `'text'`, `DINT#5`.
fn value(text: &str) -> usize {
    if let Some(rest) = text.strip_prefix('\'') {
        let mut skip = false;
        for (i, c) in rest.char_indices() {
            match c {
                _ if skip => skip = false,
                '$' => skip = true,
                '\'' => return i + 2,
                _ => {}
            }
        }
        return text.len();
    }
    let mut before = ' ';
    let typed = word(text).len();
    let dated = text.get(typed..).is_some_and(|r| r.starts_with('#'))
        && !text.starts_with(|c: char| c.is_ascii_digit());
    if let Some(quoted) = text
        .get(typed + 1..)
        .filter(|r| dated && r.starts_with('\''))
    {
        return typed + 1 + value(quoted);
    }
    for (i, c) in text.char_indices() {
        let next = text.get(i + c.len_utf8()..).and_then(|r| r.chars().next());
        let digit = next.is_some_and(|n| n.is_ascii_digit());
        let goes_on = c.is_alphanumeric()
            || c == '_'
            || c == '#'
            || (c == '.' && digit && before != '.')
            || (c == ':' && dated && digit)
            // The sign of an exponent, of a value behind its type and inside a date.
            || (c == '-' && digit && dated)
            || (['-', '+'].contains(&c) && digit && ['e', 'E'].contains(&before)
                && text.get(..i).is_some_and(|t| !t.contains('#')));
        if !goes_on {
            return i;
        }
        before = c;
    }
    text.len()
}

pub(super) struct Writer<'p, 'a> {
    pub(super) pen: &'p Pen<'a>,
    /// In an action of GRAPH a name has no signs of its own, and nothing is called.
    pub(super) action: bool,
}

impl Writer<'_, '_> {
    fn sample(&self, name: &str) -> Option<&Node> {
        self.pen.calls.get(&name.to_lowercase())
    }

    /// The names of a path with the dots and brackets between them.
    fn components(&self, parts: &[Part1]) -> Result<Vec<Node>, String> {
        if self.action {
            return self.pen.components(parts);
        }
        let mut out = Vec::new();
        for (i, part) in parts.iter().enumerate() {
            if i > 0 {
                out.push(sign("."));
            }
            let mut node = Node::new("Component", &[("Name", &part.name)], Vec::new());
            if !part.slice.is_empty() {
                node.set("SliceAccessModifier", &part.slice);
            }
            if !part.index.is_empty() {
                node.set("AccessModifier", "Array");
                node.children.push(sign("["));
                for (i, index) in part.index.iter().enumerate() {
                    if i > 0 {
                        node.children.push(sign(","));
                    }
                    node.children.extend(self.nodes(index)?);
                }
                node.children.push(sign("]"));
            }
            out.push(node);
        }
        Ok(out)
    }

    /// The brackets of a call with what stands in them.
    fn arguments(&self, text: &str) -> Result<Vec<Node>, String> {
        let inner = text.get(1..text.len() - 1).unwrap_or_default();
        let mut out = vec![sign("(")];
        if inner.trim().is_empty() {
            out.extend(self.nodes(inner)?);
            out.push(sign(")"));
            return Ok(out);
        }
        for (i, piece) in listed(inner).into_iter().enumerate() {
            if i > 0 {
                out.push(sign(","));
            }
            let (front, start) = piece.split_at(leading(piece));
            out.extend(self.nodes(front)?);
            let own = match start.strip_prefix('"').and_then(|r| r.split_once('"')) {
                Some((name, rest)) => Some((name, rest)),
                None => start.split_at_checked(word(start).len()),
            };
            let named = own.filter(|(name, rest)| {
                let rest = rest.trim_start();
                !name.is_empty() && (rest.starts_with(":=") || rest.starts_with("=>"))
            });
            out.push(match named {
                Some((name, rest)) => Node::new("Parameter", &[("Name", name)], self.nodes(rest)?),
                None => Node::new("NamelessParameter", &[], self.nodes(start)?),
            });
        }
        out.push(sign(")"));
        Ok(out)
    }

    /// The types of the variables among the operands of a call. Of an expression it is not
    /// known, and then no pattern with a type fits.
    fn operand_types(&self, text: &str) -> Vec<String> {
        let inner = text.get(1..text.len() - 1).unwrap_or_default();
        let mut out = Vec::new();
        for piece in listed(inner) {
            let value = piece.split_once(":=").map_or(piece, |(_, v)| v).trim();
            if constant(value, "").is_ok() {
                continue;
            }
            let whole = path(value).is_some_and(|(_, _, end)| end == value.len());
            let kind = self.pen.type_at(value).filter(|_| whole);
            out.push(kind.unwrap_or_else(|| "?".into()));
        }
        out
    }

    fn call(&self, name: &str, text: &str) -> Result<Node, String> {
        if self.action {
            return Err(format!(
                "the call of „{name}” in an action is new; write the first one in TIA Portal"
            ));
        }
        let quoted = name.starts_with(['"', '#']);
        let bare = name.trim_matches('"');
        let access = |inner: Node| Node::new("Access", &[("Scope", "Call")], vec![inner]);
        let block = |item: &Item| {
            let info = [("Name", item.name.as_str()), ("BlockType", &item.class)];
            Node::new("CallInfo", &info, Vec::new())
        };
        if !quoted {
            let known = self.sample(name).and_then(|a| a.child("Instruction"));
            let known = known.or_else(|| {
                let kinds = self.operand_types(text);
                self.pen.around.samples.instruction(name, &kinds)
            });
            let mut node = known.cloned().ok_or_else(|| {
                format!(
                    "no block of this CPU has the instruction {name} for these types yet, and only \
                     TIA Portal knows its version; insert the first one there"
                )
            })?;
            node.children.retain(|c| c.name == "TemplateValue");
            node.children.extend(self.arguments(text)?);
            return Ok(access(node));
        }
        if !name.starts_with('#') {
            if let Some(item) = self.pen.callee(bare).filter(|i| i.class == "FC") {
                let mut node = block(item);
                node.children = self.arguments(text)?;
                return Ok(access(node));
            }
        }
        let of = self
            .pen
            .type_at(name)
            .ok_or_else(|| format!("the block „{bare}” is not known"))?;
        let mut node = match self.pen.callee(of.trim_matches('"')) {
            Some(item) if item.class == "FB" => block(item),
            _ => {
                // `TON_TIME` is made by `TON`.
                let short = of.split('_').next().unwrap_or_default();
                let known = self.sample(&of).or_else(|| self.sample(short));
                let known = known.and_then(|a| a.child("Instruction"));
                // The type of the instance says the type of the instruction.
                let time = match of.contains("LTIME") {
                    true => "LTime",
                    false => "Time",
                };
                let library = self.pen.around.samples;
                let named = |n: &str| library.instruction(n, &[time.into()]);
                let known = known.or_else(|| named(&of).or_else(|| named(short)));
                let mut node = known.cloned().ok_or_else(|| {
                    format!(
                        "no block of this CPU calls {of} yet; insert the first call in TIA Portal, \
                         which knows its version"
                    )
                })?;
                node.children.retain(|c| c.name == "TemplateValue");
                node
            }
        };
        let (local, parts, _) = path(name).ok_or("a strange name")?;
        let scope = match local {
            true => "LocalVariable",
            false => "GlobalVariable",
        };
        let place = Node::new("Instance", &[("Scope", scope)], self.components(&parts)?);
        node.children.insert(0, place);
        node.children.extend(self.arguments(text)?);
        Ok(access(node))
    }

    pub(super) fn nodes(&self, text: &str) -> Result<Vec<Node>, String> {
        let mut out: Vec<Node> = Vec::new();
        let mut at = 0;
        while let Some(rest) = text.get(at..).filter(|r| !r.is_empty()) {
            let c = rest.chars().next().unwrap_or(' ');
            let run = |of: char| rest.chars().take_while(|c| *c == of).count();
            match c {
                '\r' => at += 1,
                '\n' => {
                    let n = rest.chars().take_while(|c| ['\n', '\r'].contains(c));
                    let (all, lines) =
                        n.fold((0, 0), |(a, l), c| (a + 1, l + usize::from(c == '\n')));
                    out.push(gap("NewLine", lines));
                    at += all;
                }
                '\t' => {
                    out.push(gap("Blank", 4 * run('\t')));
                    at += run('\t');
                }
                ' ' => {
                    out.push(gap("Blank", run(' ')));
                    at += run(' ');
                }
                '/' if rest.starts_with("//") => {
                    let end = rest.find('\n').unwrap_or(rest.len());
                    let words = rest.get(2..end).unwrap_or_default().trim_end_matches('\r');
                    let words = Node::leaf("Text", &[], words);
                    out.push(Node::new("LineComment", &[], vec![words]));
                    at += end;
                }
                '(' if rest.starts_with("(*") => {
                    let end = rest.find("*)").ok_or("a comment has no end")?;
                    let words = Node::leaf("Text", &[], rest.get(2..end).unwrap_or_default());
                    let inserted = [("Inserted", "true")];
                    out.push(Node::new("LineComment", &inserted, vec![words]));
                    at += end + 2;
                }
                '#' | '"' => {
                    let (local, parts, used) =
                        path(rest).ok_or_else(|| format!("„{rest}” is no name"))?;
                    let name = rest.get(..used).unwrap_or_default();
                    let behind = rest.get(used..).unwrap_or_default();
                    if behind.starts_with('(') {
                        let end = closing(behind).ok_or("a bracket is not closed")?;
                        let inner = behind.get(..end).unwrap_or_default();
                        out.push(self.call(name, inner)?);
                        at += used + end;
                        continue;
                    }
                    let scope = self.pen.scope(local, &parts);
                    let inner = match parts.first() {
                        Some(p) if scope.ends_with("Constant") => {
                            Node::new("Constant", &[("Name", &p.name)], Vec::new())
                        }
                        _ => Node::new("Symbol", &[], self.components(&parts)?),
                    };
                    out.push(Node::new("Access", &[("Scope", scope)], vec![inner]));
                    at += used;
                }
                '%' => {
                    let end =
                        rest.find(|c: char| !c.is_alphanumeric() && !['%', '.', ':'].contains(&c));
                    let mut own = rest.get(..end.unwrap_or(rest.len())).unwrap_or_default();
                    // `%MW2:=5` has an address and a sign.
                    if let Some((before, after)) = own.split_once(':') {
                        if !after.eq_ignore_ascii_case("P") {
                            own = before;
                        }
                    }
                    out.push(self.pen.access(own, "")?);
                    at += own.len();
                }
                c if c.is_ascii_digit() || c == '\'' => {
                    let used = value(rest);
                    out.push(self.constant(rest.get(..used).unwrap_or_default())?);
                    at += used;
                }
                c if c.is_alphabetic() || c == '_' => {
                    let own = word(rest);
                    let behind = rest.get(own.len()..).unwrap_or_default();
                    let upper = own.to_uppercase();
                    if behind.starts_with('#') {
                        let used = value(rest);
                        out.push(self.constant(rest.get(..used).unwrap_or_default())?);
                        at += used;
                    } else if ["TRUE", "FALSE"].contains(&upper.as_str()) {
                        out.push(self.constant(own)?);
                        at += own.len();
                    } else if KEYWORDS.split_whitespace().any(|k| k == upper) || own == "ENO" {
                        out.push(sign(own));
                        at += own.len();
                        if upper == "REGION" {
                            // Its name goes to the end of the line.
                            let line = behind.find('\n').unwrap_or(behind.len());
                            let line = behind
                                .get(..line)
                                .unwrap_or_default()
                                .trim_end_matches('\r');
                            let name = line.trim_start();
                            let blanks = line.len() - name.len();
                            if blanks > 0 {
                                out.push(gap("Blank", blanks));
                            }
                            if !name.is_empty() {
                                out.push(Node::leaf("Text", &[], name));
                            }
                            at += line.len();
                        }
                    } else if behind.starts_with('(') {
                        let end = closing(behind).ok_or("a bracket is not closed")?;
                        let inner = behind.get(..end).unwrap_or_default();
                        out.push(self.call(own, inner)?);
                        at += own.len() + end;
                    } else {
                        return Err(format!("„{own}” is not known"));
                    }
                }
                _ => {
                    let pair = PAIRS.iter().find(|p| rest.starts_with(**p));
                    let own = pair
                        .copied()
                        .unwrap_or_else(|| rest.get(..c.len_utf8()).unwrap_or_default());
                    out.push(sign(own));
                    at += own.len();
                }
            }
        }
        Ok(out)
    }

    /// The compiler finds the type of a value by its place.
    fn constant(&self, text: &str) -> Result<Node, String> {
        let mut node = constant(text, "")?;
        if !self.action {
            for inner in &mut node.children {
                inner.children.retain(|c| c.name != "ConstantType");
            }
        }
        Ok(node)
    }
}

/// Numbers for all that has one in SCL.
fn numbered(node: &mut Node, id: &mut u32) {
    for child in &mut node.children {
        let outside = child.name.ends_with("Attribute") || child.name == "MultiLanguageText";
        if !outside {
            *id += 1;
            child.set("UId", &id.to_string());
        }
        numbered(child, id);
    }
}

impl Pen<'_> {
    pub(super) fn scl(&self, text: &str, old: Option<&Node>) -> Result<Node, String> {
        let writer = Writer {
            pen: self,
            action: false,
        };
        let mut out = Node::new("StructuredText", &[], writer.nodes(text)?);
        out.attrs = self.space("StructuredText", old);
        numbered(&mut out, &mut 20);
        Ok(out)
    }

    /// The type of an instance: a member of this block, a data block or a member of one.
    fn type_at(&self, text: &str) -> Option<String> {
        let (local, parts, _) = path(text)?;
        let mut names = parts.iter();
        let first = names.next()?;
        let same = |a: &str| a.eq_ignore_ascii_case(&first.name);
        let mut at: &[Member] = &[];
        let mut kind = String::new();
        if local {
            let own = self.body.sections.iter().flat_map(|s| &s.members);
            let found = own.into_iter().find(|m| same(&m.name))?;
            (at, kind) = (&found.members, found.r#type.clone());
        } else {
            let item = self.around.items.iter().find(|i| same(&i.name))?;
            if let Some(body) = &item.body {
                let of = body.facts.get("InstanceOfName");
                kind = of.map_or(String::new(), |n| format!("\"{n}\""));
                let inside = body.sections.iter().find(|s| s.name == "Static");
                at = inside.map_or(&[], |s| &s.members);
            }
        }
        for name in names {
            let next = at
                .iter()
                .find(|m| m.name.eq_ignore_ascii_case(&name.name))?;
            (at, kind) = (&next.members, next.r#type.clone());
        }
        // Of an array it is the type of one.
        let one = kind.split_once("] of ").map(|(_, k)| k.to_string());
        Some(one.unwrap_or(kind)).filter(|k| !k.is_empty())
    }
}
