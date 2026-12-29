//! Networks of STL: the opposite of `mirror::statements`.

use super::*;

/// The tokens of the schema `SW.PlcBlocks.STL`.
const TOKENS: &str = "A AN O ON X XN S R Assign Rise Fall L T LAR1 LAR2 TAR1 TAR2 Extend Free LC \
OffDelay Retentive OnDelay Pulse CD CU CALL CC UC OPEN_DB OPEN_DI LT_I LT_R LT_D LE_I LE_R LE_D EQ_I \
EQ_R EQ_D GE_I GE_R GE_D GT_I GT_R GT_D NE_I NE_R NE_D JU JC JO JZ JP JM JN JCN JCB JNB JBI JNBI JOS \
JUN JMZ JPZ LOOP JL ADD SLD SLW SRD SRW SRSD SRSW RLD RRD BLD ADDAR1 ADDAR2 INC DEC AW OW XW AD OD XD \
A_BRACK AN_BRACK O_BRACK ON_BRACK X_BRACK XN_BRACK INV_I NEG_I INV_D NEG_D NEG_R ABS_R SQRT SQR LN \
EXP SIN ASIN COS ACOS TAN ATAN RLDA RRDA BTI ITB BTD DTB DTR RND RND_M RND_P TRUNC ITD CAW CAD \
TAR1_ACCU1 TAR2_ACCU1 ADD_I SUB_I MUL_I DIV_I ADD_D SUB_D MUL_D DIV_D MOD_D L_DBLG L_DILG L_DBNO \
L_DINO ADD_R SUB_R MUL_R DIV_R CAC LEAVE PUSH POP SET NEG CLR BEC BRACKET SAVE NOP_0 NOP_1 MCR_BRACK \
BRACK_MCR MCRA MCRD ENT LAR1_ACCU1 LAR1_AR2 LAR2_ACCU1 TAR1_AR2 CAR CDB BE BEU";

/// The token of an instruction, and whether its operand is a part of it, as in `NOP 0`.
fn token(op: &str, operand: &str) -> Option<(&'static str, bool)> {
    let find = |wanted: &str| {
        TOKENS
            .split_whitespace()
            .find(|t| mirror::mnemonic(t).eq_ignore_ascii_case(wanted))
    };
    if operand.is_empty() {
        let own = format!("{op}_ACCU1").to_ascii_uppercase();
        if let Some(token) = TOKENS.split_whitespace().find(|t| *t == own) {
            return Some((token, false));
        }
        return find(op).map(|t| (t, false));
    }
    if let Some(token) = find(&format!("{op} {operand}")) {
        return Some((token, true));
    }
    find(op).map(|t| (t, false))
}

const JUMPS: [&str; 18] = [
    "JU", "JC", "JO", "JZ", "JP", "JM", "JN", "JCN", "JCB", "JNB", "JBI", "JNBI", "JOS", "JUO",
    "JMZ", "JPZ", "LOOP", "JL",
];

/// Cuts a line at its comment, which begins with `//` outside of quotes.
fn commented(line: &str) -> (&str, Option<&str>) {
    let (mut quote, mut from) = (None, 0);
    for (i, c) in line.char_indices() {
        match (quote, c) {
            (Some(q), c) if q == c => quote = None,
            (None, '"' | '\'') => quote = Some(c),
            (None, '/') if line.get(i..).is_some_and(|r| r.starts_with("//")) => {
                from = i + 2;
                break;
            }
            _ => {}
        }
    }
    match from {
        0 => (line.trim_end(), None),
        n => (
            line.get(..n - 2).unwrap_or_default().trim_end(),
            line.get(n..).map(str::trim_end),
        ),
    }
}

struct Line<'t> {
    label: &'t str,
    op: &'t str,
    operand: &'t str,
    comment: Option<&'t str>,
}

fn split(line: &str) -> Line<'_> {
    let (code, comment) = commented(line);
    let code = code.trim();
    let own = word(code);
    let (label, code) = match code.get(own.len()..).and_then(|r| r.strip_prefix(':')) {
        Some(rest) if !own.is_empty() && !rest.starts_with('=') => (own, rest.trim_start()),
        _ => ("", code),
    };
    let end = code.find(char::is_whitespace).unwrap_or(code.len());
    let (op, operand) = code.split_at(end);
    Line {
        label,
        op,
        operand: operand.trim().trim_end_matches(';').trim_end(),
        comment,
    }
}

fn note(text: &str) -> Node {
    let text = Node::leaf("Text", &[], text);
    Node::new("LineComment", &[], vec![text])
}

impl Pen<'_> {
    /// `CALL "Motor", "Motor_DB"` with its parameters.
    fn stl_call(&self, operand: &str, args: &[(String, &str)]) -> Result<Node, String> {
        let pieces = listed(operand);
        let name = pieces.first().map_or("", |n| n.trim());
        let place = pieces.get(1).map(|n| n.trim()).filter(|n| !n.is_empty());
        let bare = name.trim_matches('"');
        let mut access = match self.calls.get(&bare.to_lowercase()) {
            Some(known) => known.clone(),
            None => {
                let kind = self.callee(bare).ok_or_else(|| {
                    format!("the block „{bare}” is not known; insert the first call in TIA Portal")
                })?;
                let info = [("Name", kind.name.as_str()), ("BlockType", &kind.class)];
                let mut info = Node::new("CallInfo", &info, Vec::new());
                info.children = self
                    .pins_of(kind)
                    .map(|(name, section, kind)| {
                        let attrs = [("Name", name), ("Section", section), ("Type", kind)];
                        Node::new("Parameter", &attrs, Vec::new())
                    })
                    .collect();
                Node::new("Access", &[("Scope", "Call")], vec![info])
            }
        };
        access.children.retain(|c| c.name != "LineComment");
        let info = access.children.iter_mut();
        let info = info
            .last()
            .filter(|n| ["CallInfo", "Instruction"].contains(&n.name.as_str()))
            .ok_or("this call has a form that is not known")?;
        info.children.retain(|c| c.name != "Instance");
        if let Some(place) = place {
            info.children.insert(0, self.instance(place)?);
        } else if info.attr("BlockType") == Some("FB") {
            return Err(format!("{bare} has no instance"));
        }
        let given = |n: &str| args.iter().find(|(a, _)| a.eq_ignore_ascii_case(n));
        for (name, _) in args {
            let there = info.all("Parameter").any(|p| {
                let own = p.attr("Name").unwrap_or_default();
                own.eq_ignore_ascii_case(name)
            });
            if !there {
                return Err(format!("{bare} has no parameter „{name}”"));
            }
        }
        for parameter in info.children.iter_mut().filter(|c| c.name == "Parameter") {
            let name = parameter.attr("Name").unwrap_or_default().to_string();
            let kind = parameter.attr("Type").unwrap_or_default().to_string();
            let old = parameter.child("Access").map(mirror::operand);
            let new = given(&name).map(|(_, v)| *v).filter(|v| !v.is_empty());
            if old.as_deref() == new {
                continue;
            }
            parameter.children.retain(|c| c.name != "Access");
            if let Some(text) = new {
                let made = self.access(text, &kind);
                let made = made.map_err(|e| format!("{bare}.{name}: {e}"))?;
                parameter.children.push(made);
            }
        }
        Ok(access)
    }

    fn statement(&self, line: &Line, args: &[(String, &str)]) -> Result<Node, String> {
        let mut out = Node::new("StlStatement", &[], Vec::new());
        if !line.label.is_empty() {
            let label = Node::new("Label", &[("Name", line.label)], Vec::new());
            let label = Node::new("LabelDeclaration", &[], vec![label]);
            out.children.push(label);
        }
        let mut put = |token: &str| {
            let token = Node::new("StlToken", &[("Text", token)], Vec::new());
            out.children.push(token);
        };
        if line.op.is_empty() {
            match line.comment.filter(|_| line.label.is_empty()) {
                Some(text) => {
                    put("COMMENT");
                    out.children.insert(0, note(text));
                }
                None => put("EMPTY_LINE"),
            }
            return Ok(out);
        }
        let op = line.op.to_ascii_uppercase();
        let (token, whole) = token(&op, line.operand)
            .ok_or_else(|| format!("„{}” is no instruction of STL", line.op))?;
        put(token);
        let mut access = match line.operand {
            _ if whole => None,
            "" if op == "CALL" || JUMPS.contains(&op.as_str()) => {
                return Err(format!("{op} has no target"));
            }
            "" => None,
            to if JUMPS.contains(&op.as_str()) => {
                let label = Node::new("Label", &[("Name", to)], Vec::new());
                Some(Node::new("Access", &[("Scope", "Label")], vec![label]))
            }
            text if op == "CALL" => Some(self.stl_call(text, args)?),
            text => Some(self.access(text, "")?),
        };
        if let Some(text) = line.comment.filter(|t| !t.is_empty()) {
            // Behind the operand when there is one.
            match &mut access {
                Some(access) => access.children.push(note(text)),
                None => out.children.push(note(text)),
            }
        }
        out.children.extend(access);
        Ok(out)
    }

    pub(super) fn stl(&self, text: &str, old: Option<&Node>) -> Result<Node, String> {
        let shown = |node: &Node| {
            let list = Node::new("StatementList", &[], vec![node.clone()]);
            mirror::statements(&list, self.around.culture)
        };
        let olds = old.into_iter().flat_map(|o| o.all("StlStatement"));
        let known: HashMap<String, &Node> = olds.map(|n| (shown(n), n)).collect();
        let mut list = Node::new("StatementList", &[], Vec::new());
        list.attrs = self.space("StatementList", old);
        let lines: Vec<&str> = text.split('\n').map(str::trim_end).collect();
        let mut at = 0;
        while let Some(first) = lines.get(at) {
            let number = at + 1;
            let from = at;
            at += 1;
            let line = split(first);
            let mut args = Vec::new();
            if line.op.eq_ignore_ascii_case("CALL") {
                // Empty lines and comments may stand between the parameters.
                loop {
                    let rest = lines.get(at..).unwrap_or_default();
                    let ahead = rest.iter().position(|l| !commented(l).0.trim().is_empty());
                    let Some(ahead) = ahead else { break };
                    let code = rest.get(ahead).map_or("", |l| commented(l).0);
                    let Some((name, value)) = code.split_once(":=") else {
                        break;
                    };
                    let name = name.trim().trim_matches('"').to_string();
                    args.push((name, value.trim().trim_end_matches(',').trim_end()));
                    at += ahead + 1;
                }
            }
            let whole = lines.get(from..at).unwrap_or_default().join("\n");
            let made = match known.get(&whole) {
                Some(node) => Node::clone(node),
                None => self
                    .statement(&line, &args)
                    .map_err(|e| format!("line {number}: {e}"))?,
            };
            list.children.push(made);
        }
        let mut id = 20;
        for statement in &mut list.children {
            id += 1;
            statement.set("UId", &id.to_string());
            if let Some(token) = statement.child_mut("StlToken") {
                id += 1;
                token.set("UId", &id.to_string());
            }
        }
        Ok(list)
    }
}
