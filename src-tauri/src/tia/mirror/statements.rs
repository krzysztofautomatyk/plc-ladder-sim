//! Networks of STL.

use super::*;

// ---------------------------------------------------------------------------
// STL
// ---------------------------------------------------------------------------

pub(super) fn words(node: &Node, culture: &str) -> String {
    let mut texts = node.all("Text").map(|t| t.text.as_str());
    if let Some(text) = texts.next() {
        return text.trim_end().to_string();
    }
    member_comment(node, culture)
}

/// The mnemonics that TIA Portal shows for the tokens of its files.
pub(in crate::tia) fn mnemonic(token: &str) -> String {
    let compare = |op: &str| match op {
        "EQ" => Some("=="),
        "NE" => Some("<>"),
        "GT" => Some(">"),
        "LT" => Some("<"),
        "GE" => Some(">="),
        "LE" => Some("<="),
        "ADD" => Some("+"),
        "SUB" => Some("-"),
        "MUL" => Some("*"),
        "DIV" => Some("/"),
        _ => None,
    };
    if let Some((op, kind)) = token.split_once('_') {
        if let (Some(sign), "I" | "D" | "R") = (compare(op), kind) {
            return format!("{sign}{kind}");
        }
    }
    let shown = match token {
        "Assign" => "=",
        "Rise" => "FP",
        "Fall" => "FN",
        "Extend" => "SE",
        "Free" => "FR",
        "OffDelay" => "SF",
        "Retentive" => "SS",
        "OnDelay" => "SD",
        "Pulse" => "SP",
        "OPEN_DB" => "OPN",
        "OPEN_DI" => "OPNDI",
        "ADD" => "+",
        "ADDAR1" => "+AR1",
        "ADDAR2" => "+AR2",
        "RND_M" => "RND-",
        "RND_P" => "RND+",
        "BRACKET" => ")",
        "MCR_BRACK" => "MCR(",
        "BRACK_MCR" => ")MCR",
        "ABS_R" => "ABS",
        "MOD_D" => "MOD",
        "SRSD" => "SSD",
        "SRSW" => "SSI",
        "JUN" => "JUO",
        "LAR1_ACCU1" => "LAR1",
        "LAR2_ACCU1" => "LAR2",
        "TAR1_ACCU1" => "TAR1",
        "TAR2_ACCU1" => "TAR2",
        other => other,
    };
    match shown.split_once('_') {
        Some((op, "BRACK")) => format!("{op}("),
        Some((op @ ("INV" | "NEG"), kind)) => format!("{op}{kind}"),
        // `L_DBLG`, `NOP_0`, `LAR1_AR2`
        Some((op, rest)) => format!("{op} {rest}"),
        None => shown.into(),
    }
}

pub(in crate::tia) fn statements(source: &Node, culture: &str) -> String {
    let mut lines = Vec::new();
    for line in source.all("StlStatement") {
        let token = line
            .child("StlToken")
            .and_then(|t| t.attr("Text"))
            .unwrap_or_default();
        let access = line.child("Access");
        let label = line
            .child("LabelDeclaration")
            .and_then(|l| l.child("Label")?.attr("Name"));
        let comment = line
            .all("LineComment")
            .chain(access.into_iter().flat_map(|a| a.all("LineComment")))
            .map(|c| words(c, culture))
            .find(|t| !t.is_empty());
        let mut text = label.map_or(String::new(), |l| format!("{l}:"));
        match token {
            "COMMENT" => {
                lines.push(format!("//{}", comment.unwrap_or_default()));
                continue;
            }
            "EMPTY_LINE" => {
                lines.push(text);
                continue;
            }
            _ => {}
        }
        while text.chars().count() < 7 {
            text.push(' ');
        }
        text.push_str(&mnemonic(token));
        if let Some(access) = access {
            while text.chars().count() < 13 {
                text.push(' ');
            }
            text.push(' ');
            text.push_str(&operand(access));
            let call = access
                .children
                .iter()
                .find(|c| ["Instruction", "CallInfo"].contains(&c.name.as_str()));
            if let Some(call) = call {
                let of = instance(call);
                if !of.is_empty() {
                    text.push_str(&format!(", {of}"));
                }
            }
            if let Some(comment) = &comment {
                text.push_str(&format!("  //{comment}"));
            }
            lines.push(text);
            for p in call.into_iter().flat_map(|c| c.all("Parameter")) {
                let value = p.child("Access").map(operand).unwrap_or_default();
                let name = p.attr("Name").unwrap_or_default();
                lines.push(format!("              {name:<12} := {value}"));
            }
            continue;
        }
        if let Some(comment) = &comment {
            text.push_str(&format!("  //{comment}"));
        }
        lines.push(text);
    }
    lines.join("\n")
}

// ---------------------------------------------------------------------------
// SCL
// ---------------------------------------------------------------------------

pub(super) fn times(node: &Node) -> usize {
    let n = node.attr("Num").and_then(|n| n.parse().ok()).unwrap_or(1);
    std::cmp::min(n, 1000)
}
