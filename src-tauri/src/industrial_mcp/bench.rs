//! Host of the benchmark `scripts/mcp-bench.mjs`: the real engine, process image
//! and server in a process of their own, with no window. The script makes the
//! load and measures this process from outside.

use super::call_log::CallLog;
use super::config::Config;
use super::http::{Door, Limits};
use super::service::TagServer;
use super::tests::{principal, tag};
use crate::audit::AuditTrail;
use crate::plc::compiler::{compile, demo_program, MemArea};
use crate::plc::engine::{PlcEngine, ScanEvents, ScanTickEvent};
use crate::plc::memory::{MemorySnapshot, PlcMemory};
use crate::plc::symbols::{DataType, SymbolTable};
use parking_lot::Mutex;
use serde_json::json;
use std::io::BufRead;
use std::sync::Arc;
use std::time::Instant;
use tokio::net::TcpListener;

const TAGS: u16 = 4096;

/// Time from one scan event to the next and length of every scan, in microseconds.
#[derive(Default)]
struct Scans(Mutex<(Option<Instant>, Vec<u64>, Vec<u64>)>);

struct Recorder(Arc<Scans>);

impl ScanEvents for Recorder {
    fn scan_tick(&self, tick: &ScanTickEvent) {
        let now = Instant::now();
        let mut scans = self.0 .0.lock();
        if let Some(last) = scans.0.replace(now) {
            scans.1.push((now - last).as_micros() as u64);
        }
        scans.2.push(tick.last_scan_us);
    }
    fn memory(&self, _: &MemorySnapshot) {}
    fn fault(&self, _: &ScanTickEvent) {}
    /// It measures the time between scans, so it needs them all.
    fn every_scan(&self) -> bool {
        true
    }
}

/// Reads commands from standard input: `reset` starts a new measurement, `report`
/// prints the scans since then, the end of the input ends the host.
#[test]
#[ignore = "host process of scripts/mcp-bench.mjs"]
fn bench_host() {
    let token = std::env::var("MCP_BENCH_TOKEN").expect("MCP_BENCH_TOKEN");
    let with_server = std::env::var_os("MCP_BENCH_NO_SERVER").is_none();
    let config = json!({"principals": [principal("bench", &token, "viewer", &["*"])]});
    let config = Config::parse(config.to_string().as_bytes()).unwrap();

    let memory = PlcMemory::new().into_arc();
    memory.set_cycle_ms(10);
    let symbols = SymbolTable::new();
    symbols.replace(
        (0..TAGS)
            .map(|i| tag(&format!("t{i:04}"), MemArea::Holding, i, DataType::Word))
            .collect(),
    );
    let log = Arc::new(CallLog::new(
        config.principals.clone(),
        AuditTrail::new(),
        Arc::clone(&memory),
    ));
    let engine = PlcEngine::new(Arc::clone(&memory));
    engine.load_program(compile(demo_program()).unwrap());
    let scans = Arc::new(Scans::default());
    engine.start(Recorder(Arc::clone(&scans))).unwrap();

    // As in the application: a runtime with several workers next to the scan.
    let runtime = tokio::runtime::Builder::new_multi_thread()
        .enable_all()
        .build()
        .unwrap();
    let mut port = 0;
    if with_server {
        let listener = runtime.block_on(TcpListener::bind("127.0.0.1:0")).unwrap();
        port = listener.local_addr().unwrap().port();
        let server = TagServer {
            workshop: super::project_tests::workshop(&memory, &symbols),
            memory,
            symbols,
            log,
        };
        runtime.spawn(Door::new(config, Limits::default(), server).serve(listener));
    }
    println!("BENCH {}", json!({"port": port, "pid": std::process::id()}));
    for line in std::io::stdin().lock().lines() {
        match line.unwrap().trim() {
            "reset" => *scans.0.lock() = Default::default(),
            "report" => {
                let mut scans = scans.0.lock();
                let (_, periods, lengths) = std::mem::take(&mut *scans);
                println!("BENCH {}", json!({"periods": periods, "lengths": lengths}));
            }
            other => panic!("unknown command {other}"),
        }
    }
    engine.stop();
}
