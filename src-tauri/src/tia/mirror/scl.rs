//! Text of SCL, word by word.

use super::*;

/// The file has every token of the text in its order, also the blanks.
pub(in crate::tia) fn scl(node: &Node, out: &mut String) {
    let all = |out: &mut String| node.children.iter().for_each(|n| scl(n, out));
    match node.name.as_str() {
        "Token" => out.push_str(node.attr("Text").unwrap_or_default()),
        "Blank" => out.push_str(&" ".repeat(times(node))),
        "NewLine" => out.push_str(&"\n".repeat(times(node))),
        "LineComment" => {
            let words: String = node.all("Text").map(|t| t.text.as_str()).collect();
            if node.attr("Inserted") == Some("true") {
                out.push_str(&format!("(*{words}*)"));
            } else {
                out.push_str(&format!("//{words}"));
            }
        }
        "Comment" => {
            let words: String = node.all("Text").map(|t| t.text.as_str()).collect();
            out.push_str(&format!("(*{words}*)"));
        }
        "Text" => out.push_str(&node.text),
        "Access" => {
            let scope = node.attr("Scope").unwrap_or_default();
            for child in &node.children {
                match child.name.as_str() {
                    "Symbol" => scl_symbol(child, scope, out),
                    "Constant" => match child.attr("Name") {
                        Some(_) => out.push_str(&constant(child, scope)),
                        None => child.children.iter().for_each(|n| scl(n, out)),
                    },
                    "Address" => out.push_str(&absolute(child)),
                    "CallInfo" | "Instruction" => scl_call(child, out),
                    _ => scl(child, out),
                }
            }
        }
        "ConstantValue" => out.push_str(&node.text),
        "ConstantType" | "IntegerAttribute" | "StringAttribute" | "BooleanAttribute"
        | "TemplateValue" => {}
        "Parameter" => {
            out.push_str(node.attr("Name").unwrap_or_default());
            all(out);
        }
        _ => all(out),
    }
}

fn scl_symbol(node: &Node, scope: &str, out: &mut String) {
    let local = matches!(scope, "LocalVariable" | "LocalConstant");
    let mut first = true;
    // Actions of GRAPH have the names alone, without the signs between them.
    let signs = |n: &Node| n.child("Token").is_some();
    let bare = !signs(node);
    for child in &node.children {
        if child.name != "Component" {
            scl(child, out);
            continue;
        }
        if !first && bare {
            out.push('.');
        }
        let name = child.attr("Name").unwrap_or_default();
        let quoted = !plain(name) || (first && !local);
        if first && local {
            out.push('#');
        }
        match quoted && !(first && ["TRUE", "FALSE"].contains(&name)) {
            true => out.push_str(&format!("\"{name}\"")),
            false => out.push_str(name),
        }
        // The brackets of an array, with everything between them.
        if !signs(child) && child.child("Access").is_some() {
            let index: Vec<String> = child.all("Access").map(operand).collect();
            out.push_str(&format!("[{}]", index.join(", ")));
        } else {
            child.children.iter().for_each(|n| scl(n, out));
        }
        if let Some(modifier) = child.attr("SliceAccessModifier") {
            out.push_str(&slice(modifier));
        }
        first = false;
    }
}

fn scl_call(node: &Node, out: &mut String) {
    let of = instance(node);
    match node.attr("Name") {
        _ if !of.is_empty() => out.push_str(&of),
        Some(name) if node.name == "CallInfo" => out.push_str(&format!("\"{name}\"")),
        Some(name) => out.push_str(name),
        None => {}
    }
    let rest = node.children.iter().filter(|c| c.name != "Instance");
    rest.for_each(|n| scl(n, out));
}
