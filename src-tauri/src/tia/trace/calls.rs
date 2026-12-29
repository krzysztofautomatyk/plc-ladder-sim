//! Who calls a block, and where values come from.

use super::*;

/// Behind the bracket of every call of this instance in a text.
pub(super) fn item_calls(text: &str, instance: &str) -> Vec<usize> {
    let found = places(text, instance).into_iter();
    found
        .filter_map(|at| {
            let end = at + instance.len();
            let after = text.get(end..)?;
            let gap = after.len() - after.trim_start().len();
            after.trim_start().starts_with('(').then_some(end + gap + 1)
        })
        .collect()
}

/// The networks of a block with their number and language.
pub(super) fn graphs(body: &Body) -> impl Iterator<Item = (usize, &str, Option<&Graph>)> {
    let nets = body.networks.iter().enumerate();
    let own = nets.map(|(n, net)| (n + 1, net.language.as_str(), net.graph.as_ref()));
    let around = body
        .sequence
        .iter()
        .flat_map(|q| q.before.iter().chain(&q.after));
    own.chain(around.map(|net| (0, net.language.as_str(), net.graph.as_ref())))
}

pub(super) fn text_of(body: &Body, network: usize) -> Option<&str> {
    body.networks.get(network.checked_sub(1)?)?.text.as_deref()
}

pub(super) fn body_sites<'a>(item: &'a Item, instance: &str) -> Option<Site<'a>> {
    let all = item.body.iter().flat_map(graphs).filter_map(|(_, _, g)| g);
    all.flat_map(|graph| {
        graph
            .parts
            .iter()
            .map(move |part| Site { item, graph, part })
    })
    .find(|s| !s.part.call.is_empty() && same(&s.part.instance, instance))
}

/// Everything that sets a variable with a name that the whole program knows.
pub fn origins(cpu: &MirrorCpu, name: &str) -> Origin {
    let name = name.trim();
    if !name.starts_with('"') || name.len() > 1_000 {
        return Origin::default();
    }
    let mut tracer = Tracer::new(cpu);
    let blocks = tracer.cpu.items.iter();
    for item in blocks.filter(|i| ["OB", "FB", "FC"].contains(&i.class.as_str())) {
        let bound = tracer.only(item, 0);
        tracer.search(item, name, &bound, 0);
    }
    // A member of an instance is a local variable of its block.
    if let Some((head, rest)) = first_name(name).filter(|(_, rest)| rest.len() > 1) {
        let instance = tracer.names.get(&head.to_lowercase()).copied();
        let of = instance.and_then(|i| i.body.as_ref()?.facts.get("InstanceOfName"));
        let block = of.and_then(|of| tracer.names.get(&of.to_lowercase()).copied());
        if let Some(block) = block {
            let bound = tracer.of_instance(head);
            let inner = format!("#{}", rest.trim_start_matches('.'));
            tracer.closed_if_called(block, &inner);
            tracer.search(block, &inner, &bound, 1);
        }
    }
    if !tracer.out.writers.is_empty() {
        tracer.out.closed.clear();
    }
    tracer.out
}
