//! Sequences of GRAPH.

use super::*;

// ---------------------------------------------------------------------------
// GRAPH
// ---------------------------------------------------------------------------

pub(in crate::tia) fn sequence(source: &Node) -> Sequence {
    let mut out = Sequence::default();
    let number = |n: &Node, key: &str| -> u32 {
        let value = n.attr(key).and_then(|v| v.parse().ok());
        value.unwrap_or_default()
    };
    let name = |n: &Node| n.attr("Name").unwrap_or_default().to_string();
    let net = |n: &Node| n.child("FlgNet").map(graph);
    let permanent = |kind: &str| -> Vec<Net> {
        let all = source.all(kind).flat_map(|p| p.all("PermanentOperation"));
        all.map(|p| Net {
            language: p.attr("ProgrammingLanguage").unwrap_or_default().into(),
            graph: net(p),
            ..Net::default()
        })
        .collect()
    };
    out.before = permanent("PreOperations");
    out.after = permanent("PostOperations");
    for sequence in source.all("Sequence") {
        for step in sequence.all("Steps").flat_map(|s| s.all("Step")) {
            let actions = step.all("Actions").flat_map(|a| a.all("Action"));
            let actions = actions.map(|a| {
                let mut text = String::new();
                a.children.iter().for_each(|n| scl(n, &mut text));
                let mark = |key: &str| a.attr(key).unwrap_or_default();
                let lock = if mark("Interlock") == "true" {
                    "-(C)-"
                } else {
                    ""
                };
                let head = format!("{lock} {} {}", mark("Event"), mark("Qualifier"));
                (head.trim().to_string(), text.trim().to_string())
            });
            let mut conditions = Vec::new();
            for kind in ["Supervisions", "Interlocks"] {
                let all = step.all(kind).flat_map(|k| &k.children);
                conditions.extend(all.filter_map(|c| Some((c.name.clone(), net(c)?))));
            }
            out.steps.push(Step {
                number: number(step, "Number"),
                name: name(step),
                init: step.attr("Init") == Some("true"),
                actions: actions.collect(),
                conditions,
            });
        }
        let transitions = sequence
            .all("Transitions")
            .flat_map(|t| t.all("Transition"));
        for t in transitions {
            out.transitions.push(Transition {
                number: number(t, "Number"),
                name: name(t),
                language: t.attr("ProgrammingLanguage").unwrap_or_default().into(),
                graph: net(t),
            });
        }
        let end = |n: &Node| {
            let node = n.children.first()?;
            let number = node.attr("Number").unwrap_or_default();
            Some(match node.name.as_str() {
                "StepRef" => format!("S{number}"),
                "TransitionRef" => format!("T{number}"),
                "BranchRef" => format!("B{number}"),
                _ => return None,
            })
        };
        for link in sequence.all("Connections").flat_map(|c| &c.children) {
            let from = link.child("NodeFrom").and_then(end);
            let to = link.child("NodeTo").and_then(end);
            if let (Some(from), Some(to)) = (from, to) {
                out.links.push((from, to));
            }
        }
    }
    out
}
