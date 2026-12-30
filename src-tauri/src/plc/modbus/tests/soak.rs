//! Hours of work in one run: the scan with its clock, the server and clients that come and go.
//! What must not happen: a fault, a late clock, a client without an answer, memory that grows.

use super::connections::frame;
use super::*;
use tokio::io::{AsyncReadExt, AsyncWriteExt};

struct Silent;
impl ScanEvents for Silent {
    fn scan_tick(&self, _tick: &ScanTickEvent) {}
    fn memory(&self, _snapshot: &MemorySnapshot) {}
    fn fault(&self, tick: &ScanTickEvent) {
        panic!("fault: {:?}", tick.fault_message);
    }
}

/// Memory of this process in KiB, as the system tells it.
fn resident() -> Option<u64> {
    let id = std::process::id();
    let output = if cfg!(windows) {
        // Private memory: Windows makes the working set smaller whenever it likes.
        let ask = format!("[long]((Get-Process -Id {id}).PrivateMemorySize64 / 1KB)");
        std::process::Command::new("powershell")
            .args(["-NoProfile", "-NonInteractive", "-Command", &ask])
            .output()
    } else {
        std::process::Command::new("ps")
            .args(["-o", "rss=", "-p", &id.to_string()])
            .output()
    }
    .ok()?;
    String::from_utf8_lossy(&output.stdout).trim().parse().ok()
}

#[test]
fn the_memory_of_this_process_can_be_asked_for() {
    assert!(resident().is_some_and(|kib| kib > 1024));
}

/// `PLC_SOAK_SECONDS=28800 cargo test --release soak -- --ignored --nocapture`
#[test]
#[ignore = "runs for a minute, or for PLC_SOAK_SECONDS"]
fn soak() {
    let seconds = std::env::var("PLC_SOAK_SECONDS").ok();
    let length = Duration::from_secs(seconds.and_then(|s| s.parse().ok()).unwrap_or(60));
    const CYCLE_MS: u32 = 10;

    let memory = PlcMemory::new().into_arc();
    memory.set_cycle_ms(CYCLE_MS);
    memory.set_allow_modbus_write(true);
    let engine = PlcEngine::new(Arc::clone(&memory));
    engine.load_program(compile(crate::plc::compiler::demo_program()).unwrap());
    let map = ModbusMap::new();
    map.set_all(ModbusMapSnapshot {
        entries: vec![hr(0, 0, false), hr(1, 1, false), coil(0, 60, false)],
        ..map.snapshot()
    })
    .unwrap();
    engine.start(Silent).unwrap();

    let runtime = tokio::runtime::Runtime::new().unwrap();
    let (answers, visits) = runtime.block_on(async {
        let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
        let addr = listener.local_addr().unwrap();
        let (stop, shutdown) = oneshot::channel();
        let log = WriteLog::new(Arc::clone(&memory), AuditTrail::new());
        let image = Arc::clone(&memory);
        let server = tokio::spawn(run_server(
            listener,
            image,
            map,
            log,
            Arc::default(),
            shutdown,
        ));
        let end = Instant::now() + length;
        let mut clients = Vec::new();
        for client in 0..8_u8 {
            clients.push(tokio::spawn(async move {
                let (mut answers, mut visits) = (0_u64, 0_u64);
                while Instant::now() < end {
                    let mut stream = open(addr).await;
                    visits += 1;
                    for n in 0..200_u32 {
                        let value = (n % 200) as u8;
                        let request = match n % 3 {
                            0 => frame(&[3, 0, 0, 0, 2]),
                            1 => frame(&[6, 0, client % 2, 0, value]),
                            // An address that does not exist gets an answer too.
                            _ => frame(&[3, 0xff, 0xff, 0, 9]),
                        };
                        stream.write_all(&request).await.unwrap();
                        let mut head = [0; 6];
                        stream.read_exact(&mut head).await.unwrap();
                        let mut rest = vec![0; usize::from(head[5])];
                        stream.read_exact(&mut rest).await.unwrap();
                        answers += 1;
                        tokio::time::sleep(Duration::from_millis(1)).await;
                    }
                }
                (answers, visits)
            }));
        }

        // The start of the program needs memory; from the first fifth on it must stay as it is.
        tokio::time::sleep(length / 5).await;
        let (scans, since, before) = (memory.scan_count(), Instant::now(), resident());
        tokio::time::sleep((length * 3) / 5).await;
        let made = memory.scan_count() - scans;
        let due = since.elapsed().as_millis() as u64 / u64::from(CYCLE_MS);
        let after = resident();
        println!("scans {made} of {due}, memory {before:?} -> {after:?} KiB");
        assert!(made * 100 >= due * 95, "{made} scans instead of {due}");
        assert!(made * 100 <= due * 105, "{made} scans instead of {due}");
        if let (Some(before), Some(after)) = (before, after) {
            assert!(after < before + 8 * 1024, "{before} -> {after} KiB");
        }

        let mut sum = (0, 0);
        for client in clients {
            let (answers, visits) = client.await.unwrap();
            sum = (sum.0 + answers, sum.1 + visits);
        }
        let _ = stop.send(());
        server.await.unwrap();
        sum
    });
    println!("{answers} answers in {visits} connections");
    assert!(answers > 0);
    assert_eq!(memory.run_state(), PlcRunState::Run);
    engine.stop();
}
