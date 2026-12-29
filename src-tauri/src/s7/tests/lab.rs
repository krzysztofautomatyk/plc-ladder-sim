//! Real projects, only on request.

use super::*;

/// A project of one's own, as the application keeps it, unpacked: `S7_PROJECT=<file.json>`.
#[test]
#[ignore = "needs a project of one's own"]
fn s7_lab() {
    let Ok(path) = std::env::var("S7_PROJECT") else {
        return;
    };
    let text = std::fs::read_to_string(path).unwrap();
    let mirror: Mirror = serde_json::from_str(&text).unwrap();
    let begin = Instant::now();
    let program = build(&mirror, &mirror.cpus[0]);
    println!("built in {:?}", begin.elapsed());
    let mut kinds = std::collections::BTreeMap::new();
    for n in &program.notes {
        *kinds.entry((n.kind.clone(), n.text.clone())).or_insert(0) += 1;
    }
    println!("{} notes, {} different", program.notes.len(), kinds.len());
    for ((kind, text), n) in &kinds {
        println!("  {n:4} {kind:12} {text}");
    }
    let mut cpu = Cpu::new(Arc::new(program), 1_700_000_000_000_000_000, 0);
    // Both ways of running, while inputs and members of data blocks change at random.
    let mut dice = 0x2545_F491_4F6C_DD1Du64;
    let mut roll = |n: usize| {
        dice ^= dice << 13;
        dice ^= dice >> 7;
        dice ^= dice << 17;
        dice as usize % n
    };
    let begin = Instant::now();
    let mut compared = 0;
    while begin.elapsed().as_secs() < 25 && cpu.scan() {
        compared += 1;
        for _ in 0..200 {
            let bit = roll(4000 * 8);
            let input = cpu.mem.get_mut(0).unwrap();
            input[bit / 8] ^= 1 << (bit % 8);
        }
        for _ in 0..roll(40) {
            let area = 4 + roll(cpu.mem.len() - 4);
            let block = cpu.mem.get_mut(area).unwrap();
            if !block.is_empty() {
                let bit = roll(block.len() * 8);
                block[bit / 8] ^= 1 << (bit % 8);
            }
        }
    }
    println!("{compared} scans compared, {} events", cpu.events.len());
    cpu.twice = false;
    cpu.fresh(false);
    let begin = Instant::now();
    let mut scans = 0;
    while scans < 200 && cpu.scan() {
        scans += 1;
    }
    println!("{scans} scans in {:?}", begin.elapsed());
    for e in &cpu.events {
        println!("  {e:?}");
    }
    // Blocks in a text language: how often each is called, and how many of its values are there.
    let prog = Arc::clone(&cpu.program);
    for item in mirror.cpus[0]
        .items
        .iter()
        .filter(|i| ["SCL", "STL"].contains(&i.language.as_str()))
    {
        let Some(code) = prog.codes.iter().position(|c| c.item == item.id) else {
            continue;
        };
        cpu.watch = crate::s7::exec::Watch {
            code: Some(code as u32),
            ..Default::default()
        };
        cpu.scan();
        let some = |s: &crate::s7::exec::Seen| {
            s.shown
                .iter()
                .filter(|v| **v != crate::s7::value::V::None)
                .count()
        };
        let most = cpu.watch.ways.values().map(some).max();
        println!(
            "TEXT {} calls {} values {most:?}",
            item.name,
            cpu.watch.ways.len()
        );
    }
}

/// The plant of the same project: `S7_PLANT=<plan.json>`, `S7_WATCH=<names, one in a line>`
/// and `S7_SECONDS` of simulated time.
#[test]
#[ignore = "needs a project of one's own"]
fn s7_lab_plant() {
    use crate::s7::plant::{Plan, Plant};
    let (Ok(path), Ok(plan)) = (std::env::var("S7_PROJECT"), std::env::var("S7_PLANT")) else {
        return;
    };
    let mirror: Mirror = serde_json::from_str(&std::fs::read_to_string(path).unwrap()).unwrap();
    let plan: Plan = serde_json::from_str(&std::fs::read_to_string(plan).unwrap()).unwrap();
    let program = build(&mirror, &mirror.cpus[0]);
    for m in &program.modules {
        println!("MODULE {m:?}");
    }
    let mut cpu = Cpu::new(Arc::new(program), 1_700_000_000_000_000_000, 0);
    cpu.twice = false;
    cpu.cycle = 20;
    let mut plant = Plant::new(plan, &cpu.program);
    for p in &plant.problems {
        println!("PROBLEM {p:?}");
    }
    // `S7_HMI=<hmi.json>`: the drawing as an AI client would hand it in.
    if let Ok(path) = std::env::var("S7_HMI") {
        let text = std::fs::read_to_string(path).unwrap();
        let hmi = crate::s7::scene::Hmi::read(&serde_json::from_str(&text).unwrap()).unwrap();
        for p in crate::s7::scene::check(&hmi, &plant.plan, &cpu.program) {
            println!("HMI PROBLEM {p:?}");
        }
    }
    plant.begin(&mut cpu);
    plant.launch(&cpu);
    let names = std::env::var("S7_WATCH")
        .map(|p| std::fs::read_to_string(p).unwrap_or_default())
        .unwrap_or_default();
    let names: Vec<&str> = names.lines().filter(|l| !l.trim().is_empty()).collect();
    let seconds: i64 = std::env::var("S7_SECONDS")
        .ok()
        .and_then(|s| s.parse().ok())
        .unwrap_or(60);
    let mut before: Vec<Option<String>> = vec![None; names.len()];
    let begin = Instant::now();
    while cpu.now < seconds * 1000 && cpu.scan() {
        plant.step(&mut cpu);
        for (name, old) in names.iter().zip(&mut before) {
            let now = find::locate(&cpu.program, name).and_then(|at| find::read(&cpu, at));
            if now != *old {
                println!(
                    "{:9.2} {name} = {}",
                    cpu.now as f64 / 1000.0,
                    now.clone().unwrap_or("?".into())
                );
                *old = now;
            }
        }
        if cpu.now % 10_000 < 20 {
            let p = plant.picture(&cpu);
            let drives: Vec<String> = p
                .drives
                .iter()
                .flatten()
                .map(|d| format!("{:?}:{:.0}", d.state, d.speed))
                .collect();
            println!(
                "{:9.2} DRIVES {}",
                cpu.now as f64 / 1000.0,
                drives.join(" ")
            );
            let at: Vec<String> = p
                .carriers
                .iter()
                .flatten()
                .map(|(t, at)| format!("{}@{at:.1}", plant.plan.tracks[*t].name))
                .collect();
            println!("{:9.2} CARRIERS {}", cpu.now as f64 / 1000.0, at.join(" "));
        }
    }
    for r in &plant.plan.ready {
        let when = crate::s7::plant::When::read(&cpu.program, &r.when).unwrap();
        let mut missing = Vec::new();
        when.why(&cpu, true, &mut missing);
        println!("READY {} {} {missing:?}", when.holds(&cpu), r.label);
    }
    println!(
        "{} scans in {:?}; {:?}",
        cpu.scans,
        begin.elapsed(),
        cpu.events
    );
}

/// From every condition for the start that is not fulfilled back to what nobody sets, as the
/// page of the signals does: `S7_PROJECT=<file.json> S7_PLANT=<file.json>`.
#[test]
#[ignore = "needs a project of one's own"]
fn s7_lab_origins() {
    use crate::s7::plant::{Plan, Plant, When};
    use crate::tia::trace::origins;
    use std::time::Duration;
    let (Ok(path), Ok(plan)) = (std::env::var("S7_PROJECT"), std::env::var("S7_PLANT")) else {
        return;
    };
    let mirror: Mirror = serde_json::from_str(&std::fs::read_to_string(path).unwrap()).unwrap();
    let plan: Plan = serde_json::from_str(&std::fs::read_to_string(plan).unwrap()).unwrap();
    let ready = plan.ready.clone();
    let mut cpu = Cpu::new(
        Arc::new(build(&mirror, &mirror.cpus[0])),
        1_700_000_000_000_000_000,
        0,
    );
    cpu.cycle = 20;
    let mut plant = Plant::new(plan, &cpu.program);
    plant.begin(&mut cpu);
    for _ in 0..250 {
        cpu.scan();
        plant.step(&mut cpu);
    }
    let mut seen = std::collections::HashSet::new();
    let (mut asked, mut places, mut worked, mut slowest) = (0, 0, 0, Duration::ZERO);
    for r in ready {
        let when = When::read(&cpu.program, &r.when).unwrap();
        if when.holds(&cpu) {
            continue;
        }
        println!("CONDITION {}", r.label);
        let mut missing = Vec::new();
        when.why(&cpu, true, &mut missing);
        let mut stack: Vec<_> = missing.into_iter().map(|m| (m, 1)).collect();
        while let Some((m, depth)) = stack.pop() {
            let pad = "  ".repeat(depth);
            println!("{pad}{} = {} -> {}", m.name, m.value, m.wanted);
            if depth > 12 || !seen.insert((m.name.clone(), m.wanted.clone())) {
                continue;
            }
            let begin = Instant::now();
            let found = origins(&mirror.cpus[0], &m.name);
            slowest = slowest.max(begin.elapsed());
            asked += 1;
            if found.writers.is_empty() {
                println!("{pad}  ROOT closed={:?}", found.closed);
            }
            for w in found.writers {
                places += 1;
                let same = (m.wanted == "TRUE") != (w.how == "reset");
                let text = if same {
                    w.condition.clone()
                } else {
                    format!("NOT ({})", w.condition)
                };
                let block = &mirror.item(w.item).unwrap().name;
                let read = When::read(&cpu.program, &text)
                    .ok()
                    .filter(|_| !w.condition.is_empty());
                println!(
                    "{pad}  @ {block}/{} {} {} [{}]",
                    w.network,
                    w.how,
                    w.at,
                    if read.is_some() { "ok" } else { &w.condition }
                );
                if let Some(when) = read {
                    worked += 1;
                    let mut missing = Vec::new();
                    when.why(&cpu, true, &mut missing);
                    stack.extend(missing.into_iter().map(|m| (m, depth + 1)));
                }
            }
        }
    }
    println!("{asked} asked, {places} places, {worked} worked out, slowest {slowest:?}");
}

/// All signals of a project, their map and what the contacts of its safety circuit do:
/// `S7_PROJECT=<file.json> S7_PLANT=<file.json>`, and `S7_OUT` for the drawing.
#[test]
#[ignore = "needs a project of one's own"]
fn s7_lab_signals() {
    use crate::s7::plant::{Plan, Plant};
    use crate::s7::scene::Texts;
    use crate::s7::{effects, signals};
    use std::collections::BTreeMap;
    let (Ok(path), Ok(plan)) = (std::env::var("S7_PROJECT"), std::env::var("S7_PLANT")) else {
        return;
    };
    let mirror: Mirror = serde_json::from_str(&std::fs::read_to_string(path).unwrap()).unwrap();
    let plan: Plan = serde_json::from_str(&std::fs::read_to_string(plan).unwrap()).unwrap();
    let begun = std::time::Instant::now();
    let all = signals::inventory(&mirror, 0);
    println!("INVENTORY {:?}", begun.elapsed());
    let mut count: BTreeMap<String, usize> = BTreeMap::new();
    for s in &all {
        for key in [
            format!("shape {}", s.shape),
            format!("safety {:?} {}", s.safety, s.what),
            format!("spare {}", s.spare),
        ] {
            *count.entry(key).or_default() += s.count();
        }
    }
    println!("{} signals {count:#?}", all.len());
    let hmi = std::env::var("S7_HMI").map(|p| std::fs::read_to_string(p).unwrap());
    let texts = Texts {
        plant: String::new(),
        hmi: hmi.unwrap_or_default(),
    };
    let begun = std::time::Instant::now();
    let map = signals::map(&mirror, &all, &texts).unwrap();
    let Texts { plant, .. } = texts;
    let again = signals::map(
        &mirror,
        &all,
        &Texts {
            plant,
            hmi: map.hmi.clone(),
        },
    )
    .unwrap();
    assert_eq!(map, again, "the same map comes out again");
    println!(
        "MAP {:?} shown={} listed={} left={} bytes={}",
        begun.elapsed(),
        map.shown,
        map.listed,
        map.left,
        map.hmi.len()
    );
    if let Ok(out) = std::env::var("S7_OUT") {
        std::fs::write(out, &map.hmi).unwrap();
    }
    if let Ok(out) = std::env::var("S7_OUT_SIGNALS") {
        std::fs::write(out, serde_json::to_string(&all).unwrap()).unwrap();
    }
    let program = Arc::new(build(&mirror, &mirror.cpus[0]));
    let cpu = Cpu::new(Arc::clone(&program), 1_700_000_000_000_000_000, 0);
    let twin = crate::s7::sim::Twin {
        clock: cpu.clock,
        zone: cpu.zone,
        cycle_ms: 20,
        saved: cpu.save(),
        forces: BTreeMap::new(),
        plant: Some(Plant::new(plan, &program)),
        program,
    };
    let begun = std::time::Instant::now();
    let found = effects::effects(twin).unwrap();
    println!(
        "EFFECTS {:?} dead={:?} unknown={:?} assumed={} cut={}",
        begun.elapsed(),
        found.dead,
        found.unknown,
        found.assumed,
        found.cut
    );
    for e in &found.sources {
        println!(
            "  {} -> {}: {} drives {:?} changed {}",
            e.name,
            e.value,
            e.drives.len(),
            e.drives,
            e.changed.len()
        );
    }
    if let Ok(out) = std::env::var("S7_OUT_EFFECTS") {
        std::fs::write(out, serde_json::to_string(&found).unwrap()).unwrap();
    }
}
