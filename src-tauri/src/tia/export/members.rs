//! Members of an existing interface.

use super::*;

pub(super) fn source_type(name: &str) -> String {
    format!("<TemplateValue Name=\"SrcType\" Type=\"Type\">{name}</TemplateValue>")
}

pub(super) fn place(unit: &Unit, network: usize) -> String {
    format!("{}, network {}", unit.name, network + 1)
}

pub(super) fn acts(e: &LadderElement) -> bool {
    use LadderElement as E;
    !matches!(
        e,
        E::ContactNo { .. }
            | E::ContactNc { .. }
            | E::ContactRising { .. }
            | E::ContactFalling { .. }
            | E::Compare { .. }
            | E::Wire { .. }
            | E::ParallelGroup { .. }
    )
}

/// Puts a member into the structures that its path names.
pub(super) fn insert(members: &mut Vec<Node>, path: &[&str], member: Node) {
    let (first, rest) = match path {
        [first, rest @ ..] if !rest.is_empty() => (first, rest),
        _ => return members.push(member),
    };
    let at = members.iter().position(|m| m.attr("Name") == Some(first));
    let at = at.unwrap_or_else(|| {
        members.push(Node {
            name: "Member".into(),
            attrs: vec![
                ("Name".into(), first.to_string()),
                ("Datatype".into(), "Struct".into()),
            ],
            ..Node::default()
        });
        members.len() - 1
    });
    if let Some(parent) = members.get_mut(at) {
        insert(&mut parent.children, rest, member);
    }
}

pub(super) fn leaf(name: &str, text: &str) -> Node {
    Node {
        name: name.into(),
        text: text.into(),
        ..Node::default()
    }
}

/// What differs from the usual: accessible, writable and visible, but no setpoint.
pub(super) fn access_attributes(tag: &SiemensTag) -> Vec<Node> {
    let usual = SiemensTag::default();
    [
        ("ExternalAccessible", tag.accessible, usual.accessible),
        ("ExternalVisible", tag.visible, usual.visible),
        ("ExternalWritable", tag.writable, usual.writable),
        ("SetPoint", tag.setpoint, usual.setpoint),
    ]
    .into_iter()
    .filter(|(_, value, usual)| value != usual)
    .map(|(name, value, _)| {
        let mut node = leaf("BooleanAttribute", if value { "true" } else { "false" });
        node.attrs = vec![
            ("Name".into(), name.into()),
            ("SystemDefined".into(), "true".into()),
        ];
        node
    })
    .collect()
}

fn is_member(node: &Node, name: &str) -> bool {
    let own = node.attr("Name").unwrap_or_default();
    node.name == "Member" && own.eq_ignore_ascii_case(name)
}

pub(super) fn find_member<'a>(members: &'a mut [Node], path: &[&str]) -> Option<&'a mut Node> {
    let (first, rest) = path.split_first()?;
    let found = members.iter_mut().find(|m| is_member(m, first))?;
    match rest {
        [] => Some(found),
        rest => find_member(&mut found.children, rest),
    }
}

/// Takes type, retain, access, comment and start value of `new` over.
pub(super) fn update_member(there: &mut Node, new: Node, comment: &str) {
    const ACCESS: [&str; 4] = [
        "ExternalAccessible",
        "ExternalVisible",
        "ExternalWritable",
        "SetPoint",
    ];
    if there.attr("Datatype") != new.attr("Datatype") {
        // The parts of the old type, for example the elements of an array.
        there
            .children
            .retain(|c| ["AttributeList", "Comment"].contains(&c.name.as_str()));
        there.attrs.retain(|(k, _)| k != "Version");
    }
    there
        .attrs
        .retain(|(k, _)| k != "Datatype" && k != "Remanence");
    there
        .attrs
        .extend(new.attrs.into_iter().filter(|(k, _)| k != "Name"));
    let mut attributes = Vec::new();
    for child in &mut there.children {
        if child.name == "AttributeList" {
            child
                .children
                .retain(|a| !a.attr("Name").is_some_and(|n| ACCESS.contains(&n)));
            attributes.append(&mut child.children);
        }
    }
    there.children.retain(|c| {
        c.name != "AttributeList"
            && c.name != "StartValue"
            && (c.name != "Comment" || comment.trim().is_empty())
    });
    let mut rest = Vec::new();
    for child in new.children {
        match child.name.as_str() {
            "AttributeList" => attributes.extend(child.children),
            _ => rest.push(child),
        }
    }
    if !attributes.is_empty() {
        let list = Node {
            name: "AttributeList".into(),
            children: attributes,
            ..Node::default()
        };
        there.children.insert(0, list);
    }
    there.children.extend(rest);
    there.children.sort_by_key(|c| match c.name.as_str() {
        "AttributeList" => 0,
        "Comment" => 1,
        "StartValue" => 2,
        _ => 3,
    });
}

/// TIA Portal has Retain on a whole structure and not on its members. `known` lists the
/// members that carry their own; a structure without any of them stays as it is.
pub(super) fn retain_whole(members: &mut [Node], known: Option<&BTreeSet<String>>) {
    fn take(node: &mut Node) -> bool {
        let mut any = false;
        for child in node.children.iter_mut().filter(|c| c.name == "Member") {
            any |= child.attr("Remanence") == Some("Retain");
            child.attrs.retain(|(k, _)| k != "Remanence");
            any |= take(child);
        }
        any
    }
    for member in members {
        if member.name != "Member" || member.attr("Datatype") != Some("Struct") {
            continue;
        }
        let start = format!("{}.", member.attr("Name").unwrap_or_default()).to_lowercase();
        let decided = known.is_some_and(|k| k.iter().any(|path| path.starts_with(&start)));
        let was = !decided && member.attr("Remanence") == Some("Retain");
        member.attrs.retain(|(k, _)| k != "Remanence");
        if take(member) || was {
            member.attrs.push(("Remanence".into(), "Retain".into()));
        }
    }
}

/// Removes the members that the user has deleted here. One that the editor never had, as
/// `SKIPPED` tells, or of a type that it does not know, stays.
pub(super) fn drop_members(
    members: &mut Vec<Node>,
    path: &str,
    known: &BTreeSet<String>,
    listed: bool,
) {
    members.retain_mut(|m| {
        if m.name != "Member" {
            return true;
        }
        let name = m.attr("Name").unwrap_or_default().to_lowercase();
        let path = match path {
            "" => name,
            path => format!("{path}.{name}"),
        };
        let skipped = m.attr(SKIPPED).is_some();
        m.attrs.retain(|(k, _)| k != SKIPPED);
        if m.attr("Datatype") == Some("Struct") {
            drop_members(&mut m.children, &path, known, listed);
            return true;
        }
        let kind = m.attr("Datatype").unwrap_or_default();
        skipped
            || known.contains(&path)
            // Projects from before the editor listed them have no mark.
            || !listed && crate::tia::import::data_type(kind).is_none()
    });
}
