//! Tests of `modbus`.

mod connections;
mod lifecycle;
mod mapping;
mod order;
mod outputs;
mod recorded;
mod soak;
mod water_tank;
mod writes;

use super::*;
use crate::plc::compiler::{compile, Address, LadderElement, LadderProgram, MathOp, Rung};
use crate::plc::engine::{PlcEngine, ScanEvents, ScanTickEvent};
use crate::plc::memory::{MemorySnapshot, PlcRunState};
use std::time::{Duration, Instant};

async fn open(addr: SocketAddr) -> tokio::net::TcpStream {
    let stream = tokio::net::TcpStream::connect(addr).await.unwrap();
    stream.set_nodelay(true).unwrap();
    stream
}
// ─── All-or-nothing writes ───────────────────────────────────────────────

use crate::plc::modbus_map::{MappingType, ModbusMapEntry, ModbusMapSnapshot, WriteProtectMode};

fn rule(
    mapping_type: MappingType,
    plc_area: MemArea,
    plc_start: u16,
    modbus_table: ModbusTable,
    modbus_start: u16,
    is_write_protected: bool,
) -> ModbusMapEntry {
    ModbusMapEntry {
        id: format!("{modbus_table:?}{modbus_start}"),
        enabled: true,
        mapping_type,
        symbol_name: String::new(),
        plc_area,
        plc_start,
        plc_bit_offset: 0,
        modbus_table,
        modbus_start,
        length: 1,
        is_write_protected,
        comment: String::new(),
    }
}

/// Direct HR `addr` → R `index`.
fn hr(addr: u16, index: u16, protected: bool) -> ModbusMapEntry {
    rule(
        MappingType::Direct,
        MemArea::Holding,
        index,
        ModbusTable::Holding,
        addr,
        protected,
    )
}

/// Direct coil `addr` → Q `index`.
fn coil(addr: u16, index: u16, protected: bool) -> ModbusMapEntry {
    rule(
        MappingType::Direct,
        MemArea::Coil,
        index,
        ModbusTable::Coil,
        addr,
        protected,
    )
}

/// Image with SCADA writes enabled and a map without identity fallback.
fn writable(
    mode: WriteProtectMode,
    entries: Vec<ModbusMapEntry>,
) -> (Arc<PlcMemory>, Arc<ModbusMap>) {
    let memory = PlcMemory::new().into_arc();
    memory.set_allow_modbus_write(true);
    let map = ModbusMap::new();
    map.set_all(ModbusMapSnapshot {
        entries,
        identity_fallback: false,
        write_protect_mode: mode,
    })
    .unwrap();
    (memory, map)
}

fn fc16(
    memory: &PlcMemory,
    map: &ModbusMap,
    addr: u16,
    values: &[u16],
) -> Result<Response, ExceptionCode> {
    let values = std::borrow::Cow::Owned(values.to_vec());
    handle_request(memory, map, Request::WriteMultipleRegisters(addr, values))
}

fn seed_holdings(memory: &PlcMemory, seeds: &[(u16, u16)]) {
    for &(index, value) in seeds {
        memory.set_holding(index, value).unwrap();
    }
}

fn assert_holdings(memory: &PlcMemory, expected: &[(u16, u16)]) {
    for &(index, value) in expected {
        assert_eq!(memory.get_holding(index).unwrap(), value, "R{index}");
    }
}

const THREE: [(u16, u16); 3] = [(0, 10), (1, 11), (2, 12)];

fn water_tank() -> (Arc<PlcMemory>, Arc<ModbusMap>) {
    let snap: ModbusMapSnapshot = serde_json::from_str(include_str!(
        "../../../../programs/water_tank_modbus_map.json"
    ))
    .unwrap();
    let memory = PlcMemory::new().into_arc();
    memory.set_allow_modbus_write(true);
    let map = ModbusMap::new();
    map.set_all(snap).unwrap();
    (memory, map)
}

// ─── Server lifecycle, over real loopback sockets ───

/// A port the OS picked, free again once the probe listener is dropped.
pub(crate) fn free_port() -> u16 {
    std::net::TcpListener::bind("127.0.0.1:0")
        .unwrap()
        .local_addr()
        .unwrap()
        .port()
}

/// `running_server` together with the audit trail of the server.
fn running_server_with_audit() -> (Arc<ModbusController>, Arc<PlcMemory>, u16, Arc<AuditTrail>) {
    let memory = PlcMemory::new().into_arc();
    memory.set_allow_modbus_write(true);
    let audit = AuditTrail::new();
    let controller =
        ModbusController::new(Arc::clone(&memory), ModbusMap::new(), Arc::clone(&audit));
    let port = free_port();
    controller.set_port(port).unwrap();
    controller.start().unwrap();
    (controller, memory, port, audit)
}

pub(crate) fn connect(port: u16) -> std::io::Result<std::net::TcpStream> {
    let stream = std::net::TcpStream::connect((DEFAULT_MODBUS_BIND, port))?;
    stream.set_read_timeout(Some(std::time::Duration::from_secs(2)))?;
    Ok(stream)
}

/// FC06 write to R0; succeeds only if the server echoes the request.
pub(crate) fn write_r0(stream: &mut std::net::TcpStream, value: u16) -> std::io::Result<()> {
    use std::io::{Read, Write};

    let [hi, lo] = value.to_be_bytes();
    // MBAP: txn=1 proto=0 len=6 unit=1 | PDU: FC=0x06 addr=0
    let req = [0, 1, 0, 0, 0, 6, 1, 0x06, 0, 0, hi, lo];
    stream.write_all(&req)?;
    let mut reply = [0u8; 12];
    stream.read_exact(&mut reply)?;
    assert_eq!(reply, req, "FC06 echoes the request");
    Ok(())
}

/// A read must end with end of stream or an error other than a timeout.
fn assert_disconnected(stream: &mut std::net::TcpStream) {
    use std::io::{ErrorKind, Read};

    match stream.read(&mut [0u8; 1]) {
        Ok(0) => {}
        Ok(_) => panic!("unexpected data from the server"),
        Err(e) if matches!(e.kind(), ErrorKind::WouldBlock | ErrorKind::TimedOut) => {
            panic!("client is still connected: {e}")
        }
        Err(_) => {}
    }
}

// ─── Audit trail of write requests ───

/// Actor, action and detail of every audit entry.
fn entries(audit: &AuditTrail) -> Vec<(String, String, String)> {
    audit
        .entries()
        .into_iter()
        .map(|e| (e.actor, e.action, e.detail))
        .collect()
}

/// An entry that `entries` gives for something a client did.
fn from_client(action: &str, detail: &str) -> (String, String, String) {
    ("modbus".into(), action.into(), detail.into())
}

/// Sends one request and returns the PDU of the reply.
pub(crate) fn transact(stream: &mut std::net::TcpStream, pdu: &[u8]) -> std::io::Result<Vec<u8>> {
    use std::io::{Read, Write};

    let length = u8::try_from(pdu.len() + 1).unwrap();
    // MBAP: txn=1 proto=0 len unit=1
    let mut request = vec![0, 1, 0, 0, 0, length, 1];
    request.extend_from_slice(pdu);
    stream.write_all(&request)?;
    let mut header = [0u8; 7];
    stream.read_exact(&mut header)?;
    let rest = usize::from(u16::from_be_bytes([header[4], header[5]])) - 1;
    let mut reply = vec![0u8; rest];
    stream.read_exact(&mut reply)?;
    Ok(reply)
}

fn refusal(detail: &str) -> (String, String, String) {
    from_client("MODBUS_WRITE_REFUSED", detail)
}

/// Requests that an entry stands for: one, or the number that a count names.
fn requests_of(action: &str, detail: &str) -> u64 {
    match detail.rsplit_once("requests=") {
        Some((_, number)) if action.ends_with("_COUNT") => number.parse().unwrap(),
        _ => 1,
    }
}

/// Four clients write without a pause while `switch` changes the write gate,
/// which is open at first. Every entry must stand on the right side of the
/// entry `gate_action` of the change, and no request may be missing.
pub(crate) fn assert_gate_order(
    port: u16,
    audit: &AuditTrail,
    gate_action: &str,
    switch: impl Fn(bool),
    stop: impl FnOnce(),
) {
    const CLIENTS: usize = 4;
    const CHANGES: usize = 10_000;
    let done = Arc::new(AtomicBool::new(false));
    let clients: Vec<_> = (0..CLIENTS)
        .map(|_| {
            let done = Arc::clone(&done);
            let mut client = connect(port).unwrap();
            std::thread::spawn(move || {
                let (mut confirmed, mut refused) = (0u64, 0u64);
                while !done.load(Ordering::SeqCst) {
                    let reply = transact(&mut client, &[0x06, 0, 0, 0, 1]).unwrap();
                    match reply.as_slice() {
                        [0x06, ..] => confirmed += 1,
                        [0x86, 4] => refused += 1,
                        other => panic!("unexpected reply {other:?}"),
                    }
                }
                (confirmed, refused)
            })
        })
        .collect();

    for change in 0..CHANGES {
        switch(change % 2 == 1);
        std::thread::sleep(Duration::from_micros(100));
    }
    done.store(true, Ordering::SeqCst);
    let (mut confirmed, mut refused) = (0, 0);
    for client in clients {
        let (ok, denied) = client.join().unwrap();
        confirmed += ok;
        refused += denied;
    }
    stop();

    let mut open = true;
    let (mut changes, mut written, mut denied) = (0, 0, 0);
    for (position, (_, action, detail)) in entries(audit).iter().enumerate() {
        match action.as_str() {
            gate if gate == gate_action => {
                open = detail == "true";
                changes += 1;
            }
            "MODBUS_WRITE" | "MODBUS_WRITE_COUNT" => {
                assert!(open, "{position}: {action} {detail} while writes are off");
                written += requests_of(action, detail);
            }
            _ => {
                assert!(!open, "{position}: {action} {detail} while writes are on");
                assert!(detail.starts_with("reason=write_disabled "), "{detail}");
                denied += requests_of(action, detail);
            }
        }
    }
    assert_eq!(changes, CHANGES);
    assert!(confirmed > 0 && refused > 0, "{confirmed} {refused}");
    assert_eq!((written, denied), (confirmed, refused));
}
