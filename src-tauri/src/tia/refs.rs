//! Who calls whom and who uses what in an imported project.

use super::logic::{access_in, logic};
use super::mirror::{Item, Mirror, Part};
use serde::Serialize;
use std::collections::HashMap;

/// More than anyone reads; a clock bit can be used in thousands of networks.
const MAX_USES: usize = 3000;

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Call {
    pub from: usize,
    /// Counted from 1, as TIA Portal shows it.
    pub network: usize,
    /// The box of the call; 0 in STL and SCL.
    pub part: u32,
    pub to: usize,
    #[serde(skip_serializing_if = "String::is_empty")]
    pub instance: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Use {
    pub item: usize,
    pub network: usize,
    /// `R`, `W` or `RW`; empty in a text that does not say it.
    pub access: &'static str,
    /// Where it stands: the step or transition of a sequence, the box and its pin.
    pub at: String,
}

fn names(mirror: &Mirror) -> HashMap<String, &Item> {
    let all = mirror.cpus.iter().flat_map(|c| &c.items);
    let blocks = all.filter(|i| i.kind == "block" || i.kind == "system");
    blocks.map(|i| (i.name.to_lowercase(), i)).collect()
}

/// The block that a name in a text calls: itself, or the one that its instance is of.
fn called<'a>(name: &str, names: &HashMap<String, &'a Item>) -> Option<(&'a Item, bool)> {
    let item = names.get(&name.to_lowercase())?;
    if ["FB", "FC"].contains(&item.class.as_str()) {
        return Some((item, false));
    }
    let of = item.body.as_ref()?.facts.get("InstanceOfName")?;
    Some((names.get(&of.to_lowercase())?, true))
}

/// Names in quotes that a text of SCL or STL calls.
fn calls_in(text: &str) -> Vec<String> {
    let mut found = Vec::new();
    for line in text.lines() {
        let line = line.split("//").next().unwrap_or_default();
        let mut words = line.split_whitespace().skip_while(|w| *w != "CALL");
        if words.next().is_some() {
            let name = words.next().unwrap_or_default();
            found.push(name.trim_matches([',', '"']).to_string());
            continue;
        }
        let parts: Vec<&str> = line.split('"').collect();
        for pair in parts.windows(2).skip(1).step_by(2) {
            if let [name, after] = pair {
                if after.trim_start().starts_with('(') {
                    found.push(name.to_string());
                }
            }
        }
    }
    found
}

pub fn calls(mirror: &Mirror) -> Vec<Call> {
    let names = names(mirror);
    let mut out = Vec::new();
    for item in mirror.cpus.iter().flat_map(|c| &c.items) {
        for net in item.body.iter().flat_map(logic) {
            let parts = net.graph.iter().flat_map(|g| &g.parts);
            for part in parts.filter(|p| !p.call.is_empty()) {
                if let Some(to) = names.get(&part.name.to_lowercase()) {
                    out.push(Call {
                        from: item.id,
                        network: net.network,
                        part: part.id,
                        to: to.id,
                        instance: part.instance.clone(),
                    });
                }
            }
            for name in net.text.iter().flat_map(|t| calls_in(t)) {
                if let Some((to, instance)) = called(&name, &names) {
                    out.push(Call {
                        from: item.id,
                        network: net.network,
                        part: 0,
                        to: to.id,
                        instance: if instance {
                            format!("\"{name}\"")
                        } else {
                            String::new()
                        },
                    });
                }
            }
        }
    }
    out
}

/// Whether an operand is the wanted one, a part of it, or the whole that it is in.
pub fn touches(operand: &str, wanted: &str) -> bool {
    let within = |a: &str, b: &str| {
        a.strip_prefix(b)
            .is_some_and(|rest| rest.is_empty() || rest.starts_with(['.', '[']))
    };
    within(operand, wanted) || within(wanted, operand)
}

/// What a box does with the operand at a pin that it reads.
fn access(part: &Part, pin: &str) -> &'static str {
    let section = part.pins.iter().find(|(name, ..)| name == pin);
    match (section, pin) {
        (Some((_, section, _)), _) if section == "InOut" => "RW",
        (None, "operand") if part.name.ends_with("Coil") => "W",
        (None, "operand" | "bit") if !part.name.ends_with("Contact") => "RW",
        _ => "R",
    }
}

/// Every place of an operand. A local one (`#x`) belongs to the block `inside`.
pub fn uses(mirror: &Mirror, wanted: &str, inside: Option<usize>) -> Vec<Use> {
    let mut out = Vec::new();
    if wanted.trim().is_empty() {
        return out;
    }
    let all = mirror.cpus.iter().flat_map(|c| &c.items);
    let local = wanted.starts_with('#');
    for item in all.filter(|i| !local || Some(i.id) == inside) {
        for net in item.body.iter().flat_map(logic) {
            let mut add = |access, at: String| {
                let at = match net.place.is_empty() || at.is_empty() {
                    true => format!("{}{at}", net.place),
                    false => format!("{}: {at}", net.place),
                };
                let one = Use {
                    item: item.id,
                    network: net.network,
                    access,
                    at,
                };
                if out.len() < MAX_USES && !out.contains(&one) {
                    out.push(one);
                }
            };
            for part in net.graph.iter().flat_map(|g| &g.parts) {
                let place = |pin: &str| match pin {
                    "operand" | "bit" => part.name.clone(),
                    pin => format!("{}.{pin}", part.name),
                };
                if touches(&part.instance, wanted) && !part.instance.is_empty() {
                    add("RW", part.name.clone());
                }
                for (pin, operand) in &part.reads {
                    if touches(operand, wanted) {
                        add(access(part, pin), place(pin));
                    }
                }
                for (pin, operands) in &part.writes {
                    if operands.iter().any(|o| touches(o, wanted)) {
                        add("W", place(pin));
                    }
                }
            }
            if let Some(access) = access_in(&net, wanted) {
                add(access, String::new());
            }
        }
    }
    out
}

#[cfg(test)]
#[allow(clippy::unwrap_used, clippy::indexing_slicing)]
mod tests {
    use super::super::mirror::{Body, Graph, MirrorCpu, Net, Sequence, Step, Transition};
    use super::*;

    fn item(id: usize, name: &str, class: &str, nets: Vec<Net>) -> Item {
        Item {
            id,
            kind: "block".into(),
            name: name.into(),
            class: class.into(),
            body: Some(Body {
                networks: nets,
                ..Body::default()
            }),
            ..Item::default()
        }
    }

    fn mirror() -> Mirror {
        let coil = Part {
            id: 1,
            name: "Coil".into(),
            reads: [("operand".to_string(), "\"DB\".A.x".to_string())].into(),
            ..Part::default()
        };
        let call = Part {
            id: 2,
            name: "Silnik".into(),
            call: "FB".into(),
            instance: "\"Silnik_DB\"".into(),
            pins: vec![("Dane".into(), "InOut".into(), "T".into())],
            reads: [("Dane".to_string(), "\"DB\".A".to_string())].into(),
            ..Part::default()
        };
        let graph = |parts| Net {
            graph: Some(Graph {
                parts,
                ..Graph::default()
            }),
            ..Net::default()
        };
        let text = |t: &str| Net {
            text: Some(t.into()),
            ..Net::default()
        };
        let mut instance = item(4, "Silnik_DB", "InstanceDB", vec![]);
        let facts = &mut instance.body.as_mut().unwrap().facts;
        facts.insert("InstanceOfName".into(), "Silnik".into());
        let scl = "\"Silnik_DB\"(On := #a);\n// \"Fc\"(1)\n#b := \"DB\".A.x + \"DB\".AB;";
        Mirror {
            cpus: vec![MirrorCpu {
                items: vec![
                    item(1, "Main", "OB", vec![graph(vec![coil]), graph(vec![call])]),
                    item(2, "Silnik", "FB", vec![text("       CALL   \"Fc\"")]),
                    item(3, "Fc", "FC", vec![text(scl)]),
                    instance,
                ],
                ..MirrorCpu::default()
            }],
            ..Mirror::default()
        }
    }

    #[test]
    fn calls_are_found_in_every_language() {
        let found = calls(&mirror());
        let short: Vec<_> = found
            .iter()
            .map(|c| (c.from, c.network, c.to, c.instance.as_str()))
            .collect();
        // The one in the comment is none.
        assert_eq!(
            short,
            [
                (1, 2, 2, "\"Silnik_DB\""),
                (2, 1, 3, ""),
                (3, 1, 2, "\"Silnik_DB\"")
            ]
        );
    }

    #[test]
    fn uses_tell_reading_from_writing() {
        let mirror = mirror();
        let of = |wanted: &str| -> Vec<_> {
            let all = uses(&mirror, wanted, Some(3)).into_iter();
            all.map(|u| (u.item, u.network, u.access, u.at)).collect()
        };
        assert_eq!(
            of("\"DB\".A.x"),
            [
                (1, 1, "W", "Coil".to_string()),
                (1, 2, "RW", "Silnik.Dane".into()),
                (3, 1, "R", String::new())
            ]
        );
        assert_eq!(of("\"DB\".AB").len(), 1);
        // A local one only in its own block.
        assert_eq!(of("#b"), [(3, 1, "W", String::new())]);
        assert!(of("").is_empty());
        assert!(touches("#a[1].b", "#a") && !touches("#ab", "#a"));
    }

    #[test]
    fn a_sequence_is_a_part_of_the_program() {
        let contact = Part {
            name: "Contact".into(),
            reads: [("operand".to_string(), "\"Start\"".to_string())].into(),
            ..Part::default()
        };
        let mut graph = item(9, "Kroki", "FB", vec![]);
        graph.body.as_mut().unwrap().sequence = Some(Sequence {
            steps: vec![Step {
                number: 2,
                name: "Praca".into(),
                actions: vec![
                    ("N".into(), "\"Motor\"".into()),
                    ("S".into(), "CALL \"Fc\"".into()),
                ],
                ..Step::default()
            }],
            transitions: vec![Transition {
                number: 1,
                name: "Gotowe".into(),
                graph: Some(Graph {
                    parts: vec![contact],
                    ..Graph::default()
                }),
                ..Transition::default()
            }],
            ..Sequence::default()
        });
        let mut mirror = mirror();
        mirror.cpus[0].items.push(graph);
        let of = |wanted: &str| -> Vec<_> {
            let all = uses(&mirror, wanted, None).into_iter();
            all.map(|u| (u.item, u.network, u.access, u.at)).collect()
        };
        assert_eq!(of("\"Motor\""), [(9, 0, "W", "S2 Praca".to_string())]);
        assert_eq!(
            of("\"Start\""),
            [(9, 0, "R", "T1 Gotowe: Contact".to_string())]
        );
        assert!(calls(&mirror).iter().any(|c| (c.from, c.to) == (9, 3)));
    }
}
