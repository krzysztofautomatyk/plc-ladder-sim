//! A real project, only on request.

use super::*;

/// The tools on a real project: `PLC_LAB_PROJECT=<copy of a .plcproj>`. It prints counts
/// and times, never names.
#[tokio::test]
#[ignore = "needs a project of one's own"]
async fn lab_project() {
    use base64::prelude::{Engine, BASE64_STANDARD};
    let Ok(path) = std::env::var("PLC_LAB_PROJECT") else {
        return;
    };
    let file: Value = serde_json::from_str(&std::fs::read_to_string(path).unwrap()).unwrap();
    let bench = Bench::empty().await;
    let id = file["tiaImport"]["id"].as_str().unwrap();
    let data = BASE64_STANDARD
        .decode(file["tiaImport"]["data"].as_str().unwrap())
        .unwrap();
    let tia = &bench.lab.workshop.tia;
    tia.adopt(id, &data).unwrap();
    let open: Project = serde_json::from_value(file.clone()).unwrap();
    tia.set_project(Some(open.clone()));
    assert_eq!(tia.current().as_deref(), Some(id));
    let clock = std::time::Instant::now;

    // Every item can be read to its end.
    let (mut offset, mut items, begun) = (0, Vec::new(), clock());
    loop {
        let page = bench
            .call(ENGINEER, "s7_list_items", json!({"offset": offset}))
            .await;
        items.extend(page["items"].as_array().unwrap().clone());
        match page["nextOffset"].as_u64() {
            Some(next) => offset = next,
            None => break,
        }
    }
    println!("ITEMS {} in {:?}", items.len(), begun.elapsed());
    let (mut longest, mut empty, shop) = (0, 0, &bench.lab.workshop);
    for item in &items {
        let args = json!({"assetId": "plc-sim", "id": item["id"]});
        let text = shop.read_item(&serde_json::from_value(args).unwrap());
        assert_conforms("s7_read_item", &text);
        assert_eq!(text["error"], json!(null));
        longest = longest.max(text["total"].as_u64().unwrap());
        empty += usize::from(text["text"].as_str().unwrap().starts_with("// Brak"));
    }
    println!(
        "LONGEST {longest} WITHOUT CONTENTS {empty}, {:?}",
        begun.elapsed()
    );
    for part in ["hardware", "messages"] {
        let text = bench
            .call(ENGINEER, "s7_read_item", json!({"part": part}))
            .await;
        println!("PART {part} {}", text["total"]);
    }
    let found = bench
        .call(ENGINEER, "s7_find", json!({"what": "problems"}))
        .await;
    println!("PROBLEMS {}", found["total"]);

    let begun = clock();
    let loaded = bench.done("s7_control", json!({"action": "load"})).await;
    let status = bench.call(ENGINEER, "s7_get_status", json!({})).await;
    println!(
        "LOAD {:?} blocks {} notes {} cycle {} plant {}",
        begun.elapsed(),
        shop.s7.status().blocks,
        status["notesTotal"],
        loaded["status"]["cycleMs"],
        !status["plant"].is_null()
    );

    // An integer or a number in a data block, wherever it lies.
    let mut goal = None;
    let mut refused = std::collections::BTreeMap::<String, usize>::new();
    let begun = clock();
    for item in items
        .iter()
        .filter(|i| i["label"].as_str().unwrap().starts_with("DB"))
    {
        let name = format!("\"{}\"", item["name"].as_str().unwrap());
        let read = bench
            .call(ENGINEER, "s7_read_values", json!({"names": [name]}))
            .await;
        let values = read["values"].as_array().unwrap().clone();
        let fits = |v: &&Value| v["type"] == "Int" || v["type"] == "Real";
        // One of a block is enough: the others fare no better.
        let Some(value) = values.iter().find(fits) else {
            continue;
        };
        let name = value["name"].as_str().unwrap();
        let arguments = json!({"values": {name: 17}});
        let set = bench.call(OPERATOR, "s7_set_start_values", arguments).await;
        if set["error"].is_null() {
            assert_eq!(
                bench.value(name).await,
                if value["type"] == "Int" { "17" } else { "17.0" }
            );
            goal = Some(name.to_string());
            break;
        }
        if std::env::var("PLC_LAB_NAMES").is_ok() {
            println!("  {} {}", value["type"], set["error"]);
        }
        let class = item["label"].as_str().unwrap().split('"').next().unwrap();
        let code = set["error"].as_str().unwrap().split(':').next().unwrap();
        let class = class.trim_end_matches(|c: char| c.is_ascii_digit() || c == ' ');
        *refused.entry(format!("{class} {code}")).or_default() += 1;
    }
    let goal = goal.expect("a start value that can be changed");
    let next = tia.successor().unwrap();
    assert_ne!(next.to, id);
    println!("REFUSED {refused:?} in {:?}", begun.elapsed());
    println!(
        "START VALUE set and read back, {} imports replaced",
        next.from.len()
    );

    let begun = clock();
    let arguments = json!({"watch": [goal], "steps": [{"runMs": 5_000}]});
    let run = bench.call(ENGINEER, "s7_test_program", arguments).await;
    println!(
        "TEST 5 s of the CPU in {:?}, error {}",
        begun.elapsed(),
        run["error"].is_string()
    );
    if let Some(kind) = run["events"].get(0).map(|e| &e["kind"]) {
        println!("EVENT {kind}");
    }
    assert_eq!(shop.s7.status().scans, 0);
    bench.done("s7_control", json!({"action": "run"})).await;
    tokio::time::sleep(Duration::from_secs(2)).await;
    let status = bench.call(ENGINEER, "s7_get_status", json!({})).await;
    println!(
        "RUN state {} scans {} us {}",
        status["status"]["state"], status["status"]["scans"], status["scanUs"]
    );
    bench.done("s7_control", json!({"action": "stop"})).await;

    let mirror = tia.mirrored(&tia.current().unwrap()).unwrap();
    let map = crate::plc::modbus_map::ModbusMap::new().snapshot();
    let wanted = crate::tia::document::Wanted {
        panels: true,
        ..Default::default()
    };
    let doc = crate::tia::document::write(&open, true, &map, Some(&mirror), &wanted).unwrap();
    println!(
        "EXPORT {} bytes blocks {} missing {}",
        doc.text.len(),
        doc.blocks,
        doc.missing
    );
    if let Ok(goal) = std::env::var("PLC_LAB_EXPORT") {
        std::fs::write(goal, doc.text).unwrap();
    }
}
