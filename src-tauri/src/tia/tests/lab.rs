//! A real TIA Portal, only on request.

use super::*;

/// Against the TIA Portal of this computer, in a new project of its own:
///
/// `TIA_LAB=<empty folder> cargo test --lib tia_lab -- --ignored --nocapture`
#[test]
#[ignore = "needs TIA Portal with Openness; takes minutes"]
fn tia_lab_new_project() {
    use crate::tia::service::{NewTiaProject, TiaService};
    let folder = std::env::var("TIA_LAB").expect("TIA_LAB");
    let service = TiaService::new();
    service.open(std::path::Path::new(&folder).join("app"));
    let new = NewTiaProject {
        version: 19,
        folder: folder.clone(),
        name: std::env::var("TIA_NAME").unwrap_or_else(|_| "Lab".into()),
        cpu: "PLC_1".into(),
        order: std::env::var("TIA_ORDER").unwrap_or_else(|_| "6ES7 511-1AK02-0AB0/V2.9".into()),
    };
    let project = match std::env::var("TIA_STATION") {
        Ok(kind) if kind == "tree" => with_tree(),
        Ok(kind) if kind == "types" => with_types(),
        Ok(_) => crate::tia::station::station(),
        Err(_) => everything(),
    };
    let result = service.create(&project, &new, &|stage| println!("  {stage}"));
    let result = result.unwrap_or_else(|e| panic!("{e:?}"));
    println!("{}", serde_json::to_string_pretty(&result).unwrap());
    assert_eq!(result["errors"], 0);
}

/// The files of the test project, to look at or to import by hand.
#[test]
#[ignore = "writes files to TIA_LAB"]
fn tia_files() {
    let folder = std::path::PathBuf::from(std::env::var("TIA_LAB").expect("TIA_LAB"));
    let package = export(&everything(), &Target::default());
    for (i, block) in package.blocks.iter().enumerate() {
        std::fs::write(
            folder.join(format!("b{i:02}_{}.xml", block.name)),
            &block.xml,
        )
        .unwrap();
    }
    let line = |t: &crate::tia::export::TagOut| format!("{}|{}|{}\n", t.name, t.r#type, t.address);
    let tags: String = package.tags.iter().map(line).collect();
    std::fs::write(folder.join("a.tags"), tags).unwrap();
}

/// The whole way through a running TIA Portal whose project is in `TIA_LAB`.
#[test]
#[ignore = "needs a running TIA Portal with a project in TIA_LAB"]
fn tia_lab_transfer() {
    use crate::tia::service::{Action, CpuRef, Session, TiaService};
    let folder = std::env::var("TIA_LAB").expect("TIA_LAB");
    let service = TiaService::new();
    service.open(std::path::Path::new(&folder).join("app"));
    let stage = |text: &str| println!("  {text}");
    let status = service.status().unwrap();
    println!("{status}");
    let sessions: Vec<Session> = serde_json::from_value(status["sessions"].clone()).unwrap();
    let ours = |s: &&Session| s.project.replace('\\', "/").starts_with(&folder);
    let session = sessions.iter().find(ours).expect("no project in TIA_LAB");
    let found = service
        .inspect(session.process_id, session.version, &stage)
        .unwrap();
    println!("{found}");
    let target = CpuRef {
        process_id: session.process_id,
        version: session.version,
        cpu: "PLC_1".into(),
    };
    let project = everything();
    let preview = service.preview(&project, &target, &stage).unwrap();
    println!("{:#?}", preview.findings);
    assert!(preview.ready);
    // A plan that the user has not seen is refused.
    assert_eq!(
        service
            .apply(&project, &target, "x", false, true, &stage)
            .unwrap_err()
            .code,
        "STALE_PLAN"
    );
    let result = service
        .apply(&project, &target, &preview.hash, false, true, &stage)
        .unwrap();
    println!("{}", serde_json::to_string_pretty(&result).unwrap());
    assert_eq!(result["errors"], 0);
    assert_eq!(result["verified"]["different"], serde_json::json!([]));
    // Tags and instances that are there already stay as they are.
    let again = service.preview(&project, &target, &stage).unwrap();
    let kept = |kind: &str| {
        again
            .steps
            .iter()
            .filter(|s| s.kind == kind)
            .all(|s| s.action == Action::Keep)
    };
    assert!(kept("tag") && kept("IDB"));

    let back = service.pull(&target, false, &stage).unwrap();
    println!(
        "{:#?} networks {} kept {}",
        back.findings.0, back.networks, back.kept
    );
    let foreign = std::env::var("TIA_KEPT").map_or(0, |n| n.parse().unwrap());
    assert_eq!(back.kept, foreign);
    // What came from TIA Portal can go there again and is still the same.
    let preview = service.preview(&back.project, &target, &stage).unwrap();
    assert!(preview.ready, "{:#?}", preview.findings);
    let result = service
        .apply(&back.project, &target, &preview.hash, false, true, &stage)
        .unwrap();
    assert_eq!(result["errors"], 0, "{result:#}");
    assert_eq!(result["verified"]["different"], serde_json::json!([]));
}

/// Both ways with a running TIA Portal whose project is in `TIA_LAB`: each side changes
/// something, and in the end both have everything.
#[test]
#[ignore = "needs a running TIA Portal with a project in TIA_LAB"]
fn tia_lab_sync() {
    use crate::tia::service::{Action, CpuRef, Session, TiaService};
    use crate::tia::station::station;
    use crate::tia::sync::{Side, State};
    let folder = std::env::var("TIA_LAB").expect("TIA_LAB");
    let service = TiaService::new();
    service.open(std::path::Path::new(&folder).join("app"));
    let stage = |text: &str| println!("  {text}");
    let status = service.status().unwrap();
    let sessions: Vec<Session> = serde_json::from_value(status["sessions"].clone()).unwrap();
    let ours = |s: &&Session| s.project.replace('\\', "/").starts_with(&folder);
    let session = sessions.iter().find(ours).expect("no project in TIA_LAB");
    let target = CpuRef {
        process_id: session.process_id,
        version: session.version,
        cpu: "PLC_1".into(),
    };
    let send = |project: &Project| {
        let preview = service.preview(project, &target, &stage).unwrap();
        assert!(preview.ready, "{:#?}", preview.findings);
        let result = service
            .apply(project, &target, &preview.hash, false, true, &stage)
            .unwrap();
        assert_eq!(result["errors"], 0, "{result:#}");
        assert_eq!(result["verified"]["different"], serde_json::json!([]));
        preview
    };
    let different = |project: &Project| -> Vec<(String, State)> {
        let found = service
            .differences(project, &target, false, &stage)
            .unwrap();
        let rows = found.rows.into_iter().filter(|r| r.state != State::Same);
        rows.map(|r| (r.key, r.state)).collect()
    };

    let here = station();
    send(&here);
    assert_eq!(different(&here), []);
    // The same program again: every block stays as it is.
    let again = service.preview(&here, &target, &stage).unwrap();
    let busy: Vec<_> = again
        .steps
        .iter()
        .filter(|s| s.action != Action::Keep)
        .collect();
    assert!(busy.is_empty(), "{busy:#?}");

    // Somebody works in TIA Portal,
    let mut there = here.clone();
    there.programs[4].program.rungs[0].comment = "Zmiana w TIA".into();
    there.programs.push(unit(
        "n1",
        "Nowy_w_TIA",
        &[],
        &["%I2.0 & TON(T9, 4s) -> %Q2.0"],
    ));
    there.programs[0].calls.push("n1".into());
    there
        .seeds
        .iter_mut()
        .find(|s| s.value == 200)
        .unwrap()
        .value = 210;
    send(&there);
    // and somebody else here.
    let mut here = here;
    here.programs[3].program.rungs[0].comment = "Zmiana w aplikacji".into();
    here.programs.push(unit(
        "n2",
        "Nowy_w_aplikacji",
        &[],
        &["%I2.1 & TON(T9, 7s) -> %Q2.1"],
    ));
    here.programs[0].calls.push("n2".into());
    println!("{:#?}", different(&here));

    let found = service.differences(&here, &target, false, &stage).unwrap();
    let choices = found.rows.iter().filter(|r| r.state == State::Changed);
    let choices: BTreeMap<String, Side> = choices
        .map(|r| {
            let here = r.key.starts_with("unit:sterowanie") || r.key == "unit:";
            (r.key.clone(), if here { Side::Here } else { Side::Tia })
        })
        .collect();
    let mut both = service
        .merge(&here, &target, &found.tia, &choices, &stage)
        .unwrap();
    // `Main` came from here, so the new block of the other side needs its call.
    let new = both
        .programs
        .iter()
        .find(|u| u.name == "Nowy_w_TIA")
        .unwrap();
    let id = new.id.clone();
    both.programs[0].calls.push(id);
    send(&both);
    assert_eq!(different(&both), []);
    let start = both.tags.iter().find(|t| t.name == "Prog_start").unwrap();
    let seed = both
        .seeds
        .iter()
        .find(|s| s.index == start.index && s.area == start.area);
    assert_eq!(seed.unwrap().value, 210);
}

/// What `tia_lab_new_project` has made with `TIA_STATION=tree`, once it is open.
#[test]
#[ignore = "needs a running TIA Portal with the project in TIA_LAB"]
fn tia_lab_tree() {
    use crate::tia::service::{CpuRef, Session, TiaService};
    use crate::tia::sync::State;
    let folder = std::env::var("TIA_LAB").expect("TIA_LAB");
    let service = TiaService::new();
    service.open(std::path::Path::new(&folder).join("app"));
    let status = service.status().unwrap();
    let sessions: Vec<Session> = serde_json::from_value(status["sessions"].clone()).unwrap();
    let ours = |s: &&Session| s.project.replace('\\', "/").starts_with(&folder);
    let session = sessions.iter().find(ours).expect("no project in TIA_LAB");
    let target = CpuRef {
        process_id: session.process_id,
        version: session.version,
        cpu: "PLC_1".into(),
    };
    let stage = |text: &str| println!("  {text}");
    let project = with_types();
    let mut preview = service.preview(&project, &target, &stage).unwrap();
    if preview
        .steps
        .iter()
        .any(|s| s.name == "Receptura" && s.action == crate::tia::service::Action::Create)
    {
        let result = service
            .apply(&project, &target, &preview.hash, false, true, &stage)
            .unwrap();
        println!("{result:#}");
        assert_eq!(result["errors"], 0);
        preview = service.preview(&project, &target, &stage).unwrap();
    }
    println!(
        "{:#?}",
        preview
            .steps
            .iter()
            .filter(|s| s.action != crate::tia::service::Action::Keep)
            .collect::<Vec<_>>()
    );
    let found = service
        .differences(&project, &target, false, &stage)
        .unwrap();
    let other: Vec<_> = found
        .rows
        .iter()
        .filter(|r| r.state != State::Same)
        .collect();
    assert!(other.is_empty(), "{other:#?}");
    let back = service.pull(&target, false, &stage).unwrap().project;
    let main = &back.programs[0].program.metadata;
    let notes: Vec<_> = main
        .iter()
        .filter(|(k, _)| !k.starts_with("tia:db:"))
        .collect();
    println!("{notes:#?}");
    // An element gets a value there, and a later transfer from here leaves it alone.
    let mut other = back.clone();
    let source = "tia:db:Receptura";
    let raw = main.get(source).unwrap();
    std::fs::write(std::path::Path::new(&folder).join("receptura.xml"), raw).unwrap();
    let notes = &mut other.programs[0].program.metadata;
    notes.insert(source.into(), with_element(raw));
    notes.insert("tia:var:Receptura.Inna".into(), r#"{"type":"Real"}"#.into());
    let mut more = project.clone();
    let notes = &mut more.programs[0].program.metadata;
    notes.insert("tia:var:Receptura.Nowa".into(), r#"{"type":"Real"}"#.into());
    for next in [&other, &more] {
        let preview = service.preview(next, &target, &stage).unwrap();
        let result = service
            .apply(next, &target, &preview.hash, false, true, &stage)
            .unwrap();
        assert_eq!(result["errors"], 0, "{result:#}");
        let now = service.pull(&target, false, &stage).unwrap().project;
        let raw = &now.programs[0].program.metadata[source];
        assert_eq!(raw.matches("7.5").count(), 1, "{raw}");
    }
    let motor = back.programs.iter().find(|u| u.name == "Motor").unwrap();
    println!(
        "{:?} {:?}",
        motor.program.metadata.get("tia:group"),
        motor.program.metadata.get("tia:number")
    );
}

/// Turns an answer of the worker in `TIA_MIRROR` (`data.json` and the folder `xml`)
/// into `mirror.json`, and tells what the parser did not know.
#[test]
#[ignore = "needs the files of a project in TIA_MIRROR"]
fn tia_lab_mirror() {
    let folder = std::path::PathBuf::from(std::env::var("TIA_MIRROR").expect("TIA_MIRROR"));
    let answer = std::fs::read_to_string(folder.join("data.json")).unwrap();
    let answer: serde_json::Value = serde_json::from_str(&answer).unwrap();
    let read =
        |f: &str| std::fs::read_to_string(folder.join("xml").join(f)).map_err(|e| e.to_string());
    let mirror = crate::tia::mirror::build(&answer, None, &read, &|_| {});
    let text = serde_json::to_string(&mirror).unwrap();
    std::fs::write(folder.join("mirror.json"), &text).unwrap();
    let (mut nets, mut empty) = (0, 0);
    for item in mirror.cpus.iter().flat_map(|c| &c.items) {
        if !item.error.is_empty() {
            println!("ERROR {} {}: {:.90}", item.kind, item.name, item.error);
        }
        for net in item.body.iter().flat_map(|b| &b.networks) {
            nets += 1;
            empty += usize::from(net.graph.is_none() && net.text.is_none());
        }
    }
    println!("{} bytes, {nets} networks, {empty} empty", text.len());
}

/// A whole project file in `TIA_FILE`, through the service, as the window does it.
#[test]
#[ignore = "opens the project of TIA_FILE in TIA Portal; takes many minutes"]
fn tia_lab_whole_project() {
    use crate::tia::service::{Origin, Scope, TiaService};
    let folder = std::path::PathBuf::from(std::env::var("TIA_MIRROR").expect("TIA_MIRROR"));
    let service = TiaService::new();
    service.open(folder.join("app"));
    let origin = Origin {
        process_id: 0,
        version: 0,
        path: std::env::var("TIA_FILE").expect("TIA_FILE"),
    };
    let has = |key: &str| std::env::var("TIA_SCOPE").is_ok_and(|s| s.contains(key));
    let scope = Scope {
        compile: true,
        hardware: has("hardware"),
        drives: has("drives"),
        panels: has("panels"),
        before: std::env::var("TIA_BEFORE").unwrap_or_default(),
    };
    let found = service
        .mirror(&origin, &scope, &|s| println!("  {s}"))
        .unwrap();
    let mut kinds = std::collections::BTreeMap::new();
    for item in found.mirror.cpus.iter().flat_map(|c| &c.items) {
        let refused = !item.error.is_empty();
        *kinds.entry((item.kind.clone(), refused)).or_insert(0) += 1;
        if refused {
            println!("REFUSED {} {}: {}", item.class, item.name, item.error);
        }
    }
    println!("RESULT {} {kinds:?}", found.id);
}

/// Drawings and GSD files for the imports in `TIA_DATA`, a data folder of the application.
#[test]
#[ignore = "needs an import in TIA_DATA and an installed TIA Portal"]
fn tia_lab_pictures() {
    let folder = std::path::PathBuf::from(std::env::var("TIA_DATA").expect("TIA_DATA"));
    let service = crate::tia::service::TiaService::new();
    service.open(folder.clone());
    let models = std::env::var("TIA_MODELS").expect("TIA_MODELS");
    let models: Vec<String> = models.split(';').map(String::from).collect();
    for entry in std::fs::read_dir(folder.join("tia-mirror"))
        .unwrap()
        .flatten()
    {
        let name = entry.file_name().to_string_lossy().into_owned();
        let Some(id) = name.strip_suffix(".json.gz") else {
            continue;
        };
        for gsd in service.gsd_facts(id).unwrap() {
            println!("GSD {gsd:?}");
        }
        let start = std::time::Instant::now();
        let found = service.pictures(id, &models).unwrap();
        println!("{} ms", start.elapsed().as_millis());
        for model in &models {
            let picture = found.get(model);
            let size = picture.map(|p| (p.width, p.height, p.shapes.len(), p.pixels.len()));
            println!("PICTURE {model}: {size:?}");
        }
        let start = std::time::Instant::now();
        let calls = service.mirror_calls(id).unwrap();
        println!(
            "CALLS {} in {} ms",
            calls.len(),
            start.elapsed().as_millis()
        );
        let start = std::time::Instant::now();
        let uses = service
            .mirror_uses(id, &std::env::var("TIA_OPERAND").unwrap(), None)
            .unwrap();
        println!("USES {} in {} ms", uses.len(), start.elapsed().as_millis());
        let out = serde_json::json!({"calls": calls, "pictures": found, "index": service.mirror_index(id).unwrap(), "gsd": service.gsd_facts(id).unwrap()});
        std::fs::write(std::env::var("TIA_OUT").unwrap(), out.to_string()).unwrap();
    }
}

/// The tools on a project file in `TIA_FILE`, whose results come to `TIA_OUT`:
/// `TIA_WHAT=sums,safety,archive`.
#[test]
#[ignore = "opens the project of TIA_FILE in TIA Portal; takes minutes"]
fn tia_lab_tools() {
    use crate::tia::service::{Origin, TiaService};
    let out = std::path::PathBuf::from(std::env::var("TIA_OUT").expect("TIA_OUT"));
    let service = TiaService::new();
    service.open(out.join("app"));
    let id = service.keep(crate::tia::mirror::Mirror {
        format: crate::tia::mirror::FORMAT,
        name: "Lab".into(),
        ..Default::default()
    });
    let id = id.unwrap().id;
    let origin = Origin {
        process_id: 0,
        version: 0,
        path: std::env::var("TIA_FILE").expect("TIA_FILE"),
    };
    let what = std::env::var("TIA_WHAT").expect("TIA_WHAT");
    let what: Vec<String> = what.split(',').map(String::from).collect();
    let done = service
        .tools(&origin, &id, &what, "", Some(&out), &|s| println!("  {s}"))
        .unwrap();
    println!("FILES {:?}\nNOTES {:?}", done.files, done.notes);
    for table in &done.kept.mirror.tables {
        let full = service.table(&done.kept.id, &table.key).unwrap();
        println!("TABLE {} {} {:?}", full.key, full.rows.len(), full.head);
        for row in full.rows.iter().take(12) {
            println!("    {row:?}");
        }
    }
}

/// One changed block of each language goes back to the running project in `TIA_LAB`: a new
/// title, and its last network a second time, which is written without a pattern.
#[test]
#[ignore = "needs a running TIA Portal with a copy of a project in TIA_LAB"]
fn tia_lab_blocks() {
    use crate::tia::mirror::Draft;
    use crate::tia::service::{CpuRef, Origin, Scope, Session, TiaService};
    let folder = std::env::var("TIA_LAB").expect("TIA_LAB");
    let service = TiaService::new();
    service.open(std::path::Path::new(&folder).join("app"));
    let stage = |text: &str| println!("  {text}");
    let status = service.status().unwrap();
    let sessions: Vec<Session> = serde_json::from_value(status["sessions"].clone()).unwrap();
    let ours = |s: &&Session| s.project.replace('\\', "/").starts_with(&folder);
    let session = sessions.iter().find(ours).expect("no project in TIA_LAB");
    let origin = Origin {
        process_id: session.process_id,
        version: session.version,
        path: String::new(),
    };
    let scope = Scope {
        compile: true,
        hardware: false,
        drives: false,
        panels: false,
        before: String::new(),
    };
    let mut id = service.mirror(&origin, &scope, &stage).unwrap().id;
    let here = service.mirrored(&id).unwrap();
    let cpu = &here.cpus[0];
    let mut chosen = Vec::new();
    for language in ["LAD", "FBD", "STL", "SCL", "GRAPH"] {
        let one = cpu.items.iter().find(|i| {
            i.kind == "block" && i.language == language && !i.protected && i.body.is_some()
        });
        let Some(item) = one else {
            println!("NO BLOCK IN {language}");
            continue;
        };
        println!("{language}: {}", item.name);
        let mut body = item.body.clone().unwrap();
        body.title = "Lab".into();
        if !["SCL", "GRAPH"].contains(&language) {
            body.networks.extend(body.networks.last().cloned());
        }
        let draft = Draft {
            id: Some(item.id),
            cpu: 0,
            kind: item.kind.clone(),
            name: item.name.clone(),
            group: item.group.clone(),
            class: item.class.clone(),
            number: item.number,
            language: item.language.clone(),
            body,
        };
        id = service.edit(&id, draft).unwrap().0.id;
        chosen.push(item.id);
    }
    let target = CpuRef {
        process_id: session.process_id,
        version: session.version,
        cpu: cpu.name.clone(),
    };
    let plan = service.plan_blocks(&id, &chosen, &target, &stage).unwrap();
    println!("{:#?} {:#?}", plan.steps, plan.findings);
    assert!(plan.ready);
    let done = service
        .send_blocks(&id, &chosen, &target, &plan.hash, false, true, &stage)
        .unwrap();
    println!("{:#}", done.result);
    assert_eq!(done.result["errors"], 0);
    assert_eq!(done.result["verified"]["different"], serde_json::json!([]));
}

/// Asks TIA Portal for nothing and opens no project: `cargo test --lib tia_lab_worker -- --ignored`.
#[cfg(windows)]
#[test]
#[ignore = "needs TIA Portal with Openness"]
fn tia_lab_worker_is_made_once_and_again_after_a_foreign_file() {
    let folder = std::env::temp_dir().join(format!("plc-worker-{}", uuid::Uuid::new_v4()));
    let tia = crate::tia::service::TiaService::default();
    tia.open(folder.clone());
    let status = tia.status().unwrap();
    println!("{status}");
    assert!(status["problem"].is_null(), "{status}");
    let worker = std::fs::read_dir(folder.join("tia-bridge")).unwrap();
    let worker = worker
        .map(|e| e.unwrap().path())
        .find(|p| p.join("TiaBridge.exe").is_file());
    let worker = worker.unwrap();
    let made = || {
        std::fs::metadata(worker.join("TiaBridge.exe"))
            .unwrap()
            .modified()
            .unwrap()
    };
    let first = made();
    tia.status().unwrap();
    assert_eq!(made(), first);

    let foreign = worker.join("TiaBridge.exe.config");
    std::fs::write(&foreign, "<configuration/>").unwrap();
    tia.status().unwrap();
    assert!(!foreign.exists() && made() != first);
    // Another program under the same name.
    std::fs::copy(
        crate::windows::program(r"System32\where.exe"),
        worker.join("TiaBridge.exe"),
    )
    .unwrap();
    assert!(tia.status().unwrap()["problem"].is_null());
    std::fs::remove_dir_all(folder).unwrap();
}
