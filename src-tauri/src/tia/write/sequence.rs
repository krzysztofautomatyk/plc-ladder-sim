//! Sequences of GRAPH, after the schema `SW.PlcBlocks.Graph`.

use super::code::Writer;
use super::*;
use std::collections::BTreeMap;

/// What follows a step or transition, without the branches between them. The window has the
/// same in `src/features/step7/sequence/chain.ts`.
pub(super) fn ways(q: &Sequence) -> BTreeMap<String, Vec<String>> {
    let mut raw: HashMap<&str, Vec<&str>> = HashMap::new();
    for (from, to) in &q.links {
        raw.entry(from).or_default().push(to);
    }
    let steps = q.steps.iter().map(|s| format!("S{}", s.number));
    let keys = steps.chain(q.transitions.iter().map(|t| format!("T{}", t.number)));
    let mut out: BTreeMap<String, Vec<String>> = BTreeMap::new();
    for key in keys {
        let mut found = Vec::new();
        let mut seen: Vec<&str> = Vec::new();
        // The last one first, so that the order from left to right stays.
        let mut wait: Vec<&str> = raw
            .get(key.as_str())
            .into_iter()
            .flatten()
            .rev()
            .copied()
            .collect();
        while let Some(to) = wait.pop() {
            if seen.contains(&to) {
                continue;
            }
            seen.push(to);
            if to.starts_with('B') {
                wait.extend(raw.get(to).into_iter().flatten().rev());
            } else if to.starts_with('S') != key.starts_with('S') {
                found.push(to.to_string());
            }
        }
        out.insert(key, found);
    }
    out
}

fn reference(key: &str) -> Node {
    let (kind, number) = key.split_at(1);
    let kind = match kind {
        "S" => "StepRef",
        _ => "TransitionRef",
    };
    Node::new(kind, &[("Number", number)], Vec::new())
}

fn branch_ref(number: usize, side: &str, place: usize) -> Node {
    let attrs = [("Number", &*number.to_string()), (side, &place.to_string())];
    Node::new("BranchRef", &attrs, Vec::new())
}

/// The ways that go back up or into another part: TIA Portal draws them as jumps.
fn jumps(q: &Sequence, next: &BTreeMap<String, Vec<String>>) -> Vec<(String, String)> {
    let inits = q.steps.iter().filter(|s| s.init);
    let inits: Vec<String> = inits.map(|s| format!("S{}", s.number)).collect();
    let mut roots = inits.clone();
    let followed = |key: &String| next.values().flatten().any(|k| k == key);
    roots.extend(next.keys().filter(|k| !followed(k)).cloned());
    roots.extend(next.keys().cloned());
    let mut out = Vec::new();
    // 1 while its ways are gone through, then the number of the root.
    let mut state: HashMap<String, (bool, usize)> = HashMap::new();
    for (group, root) in roots.iter().enumerate() {
        if state.contains_key(root) {
            continue;
        }
        state.insert(root.clone(), (true, group));
        let mut stack = vec![(root.clone(), 0)];
        while let Some((key, at)) = stack.last_mut() {
            let to = next.get(key).and_then(|all| all.get(*at)).cloned();
            *at += 1;
            let from = key.clone();
            let Some(to) = to else {
                if let Some(entry) = state.get_mut(&from) {
                    entry.0 = false;
                }
                stack.pop();
                continue;
            };
            match state.get(&to) {
                None if !inits.contains(&to) => {
                    state.insert(to.clone(), (true, group));
                    stack.push((to, 0));
                }
                Some((false, g)) if *g == group && !inits.contains(&to) => {}
                _ => out.push((from, to)),
            }
        }
    }
    out
}

/// Branches and connections for the ways: behind a step an alternative, behind a transition
/// steps that run at the same time. `base` is the number of the first place of a branch.
fn chain(q: &Sequence, base: usize) -> (Node, Node) {
    let next = ways(q);
    let jumps = jumps(q, &next);
    let is_jump = |from: &str, to: &str| jumps.iter().any(|(a, b)| a == from && b == to);
    let mut back: BTreeMap<&str, Vec<&str>> = BTreeMap::new();
    for (from, all) in &next {
        for to in all.iter().filter(|to| !is_jump(from, to)) {
            back.entry(to).or_default().push(from);
        }
    }
    let mut branches: Vec<Node> = Vec::new();
    let mut branch = |step: bool, end: bool, size: usize| {
        let kind = match (step, end) {
            (true, false) => "AltBegin",
            (false, false) => "SimBegin",
            (true, true) => "SimEnd",
            (false, true) => "AltEnd",
        };
        let number = branches.len() + 1;
        let attrs = [
            ("Number", &*number.to_string()),
            ("Type", kind),
            ("Cardinality", &size.to_string()),
        ];
        branches.push(Node::new("Branch", &attrs, Vec::new()));
        number
    };
    let mut links = Vec::new();
    let mut link = |from: Node, to: Node, jump: bool| {
        let kind = if jump { "Jump" } else { "Direct" };
        links.push(Node::new(
            "Connection",
            &[],
            vec![
                Node::new("NodeFrom", &[], vec![from]),
                Node::new("NodeTo", &[], vec![to]),
                Node::leaf("LinkType", &[], kind),
            ],
        ));
    };
    // The branches in which several ways end, with the place that is next.
    let mut ends: BTreeMap<&str, (usize, usize)> = BTreeMap::new();
    for (to, from) in back.iter().filter(|(_, from)| from.len() > 1) {
        let number = branch(to.starts_with('T'), true, from.len());
        ends.insert(to, (number, base));
        link(branch_ref(number, "Out", base), reference(to), false);
    }
    for (from, all) in &next {
        let open = (all.len() > 1).then(|| branch(from.starts_with('S'), false, all.len()));
        if let Some(number) = open {
            link(reference(from), branch_ref(number, "In", base), false);
        }
        for (i, to) in all.iter().enumerate() {
            let source = match open {
                Some(number) => branch_ref(number, "Out", base + i),
                None => reference(from),
            };
            let jump = is_jump(from, to);
            let target = match ends.get_mut(to.as_str()).filter(|_| !jump) {
                Some((number, place)) => {
                    *place += 1;
                    branch_ref(*number, "In", *place - 1)
                }
                None => reference(to),
            };
            link(source, target, jump);
        }
        if all.is_empty() && from.starts_with('T') {
            let end = Node::new("EndConnection", &[], Vec::new());
            link(reference(from), end, false);
        }
    }
    (
        Node::new("Branches", &[], branches),
        Node::new("Connections", &[], links),
    )
}

fn by_number(list: Option<&Node>, name: &str, number: u32) -> Option<Node> {
    let mut all = list?.all(name);
    let number = number.to_string();
    all.find(|n| n.attr("Number") == Some(&number)).cloned()
}

fn replace(node: &mut Node, new: Node) {
    match node.child_mut(&new.name) {
        Some(old) => *old = new,
        None => node.children.push(new),
    }
}

impl Pen<'_> {
    fn condition(&self, graph: &Graph, old: Option<&Node>, coil: &str) -> Result<Node, String> {
        // Without anything only the coil is there.
        let bare = Graph {
            parts: vec![Part {
                id: 21,
                name: coil.into(),
                open: vec!["in".into()],
                ..Part::default()
            }],
            ..Graph::default()
        };
        let graph = if graph.parts.is_empty() { &bare } else { graph };
        let made = self.flgnet(graph, old)?;
        made.ok_or_else(|| "a condition is empty".into())
    }

    fn action(
        &self,
        head: &str,
        text: &str,
        samples: &[(String, String, Node)],
    ) -> Result<Node, String> {
        let same = |s: &&(String, String, Node)| s.0 == head && s.1 == text;
        if let Some((_, _, node)) = samples.iter().find(same) {
            return Ok(node.clone());
        }
        let lock = head.contains("(C)");
        let words: Vec<&str> = head
            .split_whitespace()
            .filter(|w| !w.contains("(C)"))
            .collect();
        let is_event = |w: &str| {
            let w = w.to_ascii_uppercase();
            ["S1", "S0", "V1", "V0", "L1", "L0", "A1", "R1"].contains(&w.as_str())
        };
        let (event, kind) = match words.as_slice() {
            [] => ("", "N"),
            [one] if is_event(one) => (*one, "N"),
            [one] => ("", *one),
            [event, kind] if is_event(event) => (*event, *kind),
            _ => return Err(format!("„{head}” is no event with a qualifier")),
        };
        let kind = kind.to_ascii_uppercase();
        let known = "CD CR CS CU D L N ON OFF R S TD TF TL TR";
        if !known.split(' ').any(|k| k == kind) {
            return Err(format!("the qualifier {kind} does not exist"));
        }
        let mut node = Node::new("Action", &[], Vec::new());
        if !event.is_empty() {
            node.set("Event", &event.to_ascii_uppercase());
        }
        if lock {
            node.set("Interlock", "true");
        }
        node.set("Qualifier", &kind);
        let switches = |head: &str| {
            let last = head.split_whitespace().last().unwrap_or_default();
            ["ON", "OFF"].contains(&last.to_ascii_uppercase().as_str())
        };
        if switches(&kind) && !text.starts_with(['#', '"']) {
            // How a step is named there is taken from another action of this kind.
            let sample = samples.iter().find(|s| switches(&s.0));
            let mut made = sample
                .map(|(_, _, n)| n.clone())
                .ok_or("the first action that switches a step has to be made in TIA Portal")?;
            let name = made
                .child_mut("Access")
                .and_then(|a| a.child_mut("Symbol"))
                .and_then(|s| s.child_mut("Component"))
                .ok_or("the actions that switch steps have a form that is not known")?;
            name.set("Name", text);
            node.children = made.children;
            return Ok(node);
        }
        let writer = Writer {
            pen: self,
            action: true,
        };
        node.children = writer.nodes(text)?;
        Ok(node)
    }

    fn step(
        &self,
        new: &Step,
        old: Option<Node>,
        samples: &[(String, String, Node)],
    ) -> Result<Node, String> {
        let number = new.number.to_string();
        let mut node = old.unwrap_or_else(|| Node::new("Step", &[("Number", &number)], Vec::new()));
        if new.init || node.attr("Init").is_some() {
            node.set("Init", if new.init { "true" } else { "false" });
        }
        node.set("Name", &new.name);
        let mut actions = Node::new("Actions", &[], Vec::new());
        let before = node.child("Actions");
        actions
            .children
            .extend(before.into_iter().flat_map(|a| a.all("Title")).cloned());
        for (head, text) in &new.actions {
            let made = self.action(head, text, samples);
            let made = made.map_err(|e| format!("step {}, „{head} {text}”: {e}", new.name))?;
            actions.children.push(made);
        }
        replace(&mut node, actions);
        for (list, one, coil) in [
            ("Supervisions", "Supervision", "SvCoil"),
            ("Interlocks", "Interlock", "IlCoil"),
        ] {
            let graph = new.conditions.iter().find(|(kind, _)| kind == one);
            let old = node.child(list).and_then(|l| l.child(one)).cloned();
            let net = old.as_ref().and_then(|o| o.child("FlgNet"));
            let empty = Graph::default();
            let graph = graph.map_or(&empty, |(_, g)| g);
            let made = self.condition(graph, net, coil);
            let made = made.map_err(|e| format!("step {}, {one}: {e}", new.name))?;
            let language = [("ProgrammingLanguage", "LAD")];
            let mut inner = old.unwrap_or_else(|| Node::new(one, &language, Vec::new()));
            replace(&mut inner, made);
            replace(&mut node, Node::new(list, &[], vec![inner]));
        }
        Ok(node)
    }

    fn transition(&self, new: &Transition, old: Option<Node>) -> Result<Node, String> {
        let number = new.number.to_string();
        let mut node = old.unwrap_or_else(|| {
            Node::new(
                "Transition",
                &[("IsMissing", "false"), ("Number", &number)],
                Vec::new(),
            )
        });
        node.set("Name", &new.name);
        node.set("ProgrammingLanguage", &new.language);
        let empty = Graph::default();
        let graph = new.graph.as_ref().unwrap_or(&empty);
        let made = self.condition(graph, node.child("FlgNet"), "TrCoil");
        let made = made.map_err(|e| format!("transition {}: {e}", new.name))?;
        replace(&mut node, made);
        Ok(node)
    }

    fn permanent(&self, new: &[Net], old: &mut Node) -> Result<(), String> {
        let before: Vec<Node> = old.all("PermanentOperation").cloned().collect();
        old.children.retain(|c| c.name != "PermanentOperation");
        for (i, net) in new.iter().enumerate() {
            let place = |e| format!("permanent instruction {}: {e}", i + 1);
            let mut node = before
                .get(i)
                .cloned()
                .unwrap_or_else(|| Node::new("PermanentOperation", &[], Vec::new()));
            node.set("ProgrammingLanguage", &net.language);
            let was = node.child("FlgNet").cloned();
            node.children.retain(|c| c.name != "FlgNet");
            if let Some(graph) = &net.graph {
                let made = self.flgnet(graph, was.as_ref()).map_err(place)?;
                node.children.extend(made);
            }
            old.children.push(node);
        }
        Ok(())
    }

    /// The sequence in the frame of the old one, which knows the settings of the alarms.
    pub(super) fn graph(&self, new: &Sequence, old: &Node) -> Result<Node, String> {
        let before = mirror::sequence(old);
        let mut out = old.clone();
        if let Some(node) = out.child_mut("PreOperations") {
            self.permanent(&new.before, node)?;
        }
        if let Some(node) = out.child_mut("PostOperations") {
            self.permanent(&new.after, node)?;
        }
        if old.all("Sequence").count() != 1 {
            return Err("a block with several sequences can only be changed in TIA Portal".into());
        }
        let sequence = out.child_mut("Sequence").ok_or("there is no sequence")?;
        let steps = sequence.child("Steps").cloned();
        let mut samples = Vec::new();
        for (step, node) in before
            .steps
            .iter()
            .zip(steps.iter().flat_map(|s| s.all("Step")))
        {
            let nodes = node
                .child("Actions")
                .into_iter()
                .flat_map(|a| a.all("Action"));
            for ((head, text), node) in step.actions.iter().zip(nodes) {
                samples.push((head.clone(), text.clone(), node.clone()));
            }
        }
        let made = new.steps.iter().map(|s| {
            let old = by_number(steps.as_ref(), "Step", s.number);
            self.step(s, old, &samples)
        });
        let made = made.collect::<Result<Vec<_>, _>>()?;
        replace(sequence, Node::new("Steps", &[], made));
        let old_ways = sequence.child("Transitions").cloned();
        let made = new.transitions.iter().map(|t| {
            let old = by_number(old_ways.as_ref(), "Transition", t.number);
            self.transition(t, old)
        });
        let made = made.collect::<Result<Vec<_>, _>>()?;
        replace(sequence, Node::new("Transitions", &[], made));
        if ways(&before) != ways(new) {
            let links = sequence.child("Connections");
            let ends = links
                .into_iter()
                .flat_map(|c| &c.children)
                .flat_map(|c| &c.children);
            let refs = ends.flat_map(|n| n.all("BranchRef"));
            let places = refs.filter_map(|r| r.attr("In").or(r.attr("Out"))?.parse().ok());
            let (branches, connections) = chain(new, places.min().unwrap_or(0));
            replace(sequence, branches);
            replace(sequence, connections);
        }
        Ok(out)
    }
}
