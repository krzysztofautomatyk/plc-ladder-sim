//! =============================================================================
//! Modbus TCP Slave with start/stop, configurable port, and address map.
//! =============================================================================

use super::compiler::MemArea;
use super::frame_guard::FrameGuard;
use super::memory::PlcMemory;
use super::modbus_map::{ModbusMap, ModbusTable, ResolvedBit, ResolvedReg, WriteProtectMode};
use super::write_log::{Kind, Outcome, Target, Write, WriteLog, WriteReport};
use crate::audit::AuditTrail;
use parking_lot::Mutex;
use serde::Serialize;
use std::convert::Infallible;
use std::future::Future;
use std::net::SocketAddr;
use std::pin::Pin;
use std::sync::atomic::{AtomicBool, AtomicU16, Ordering};
use std::sync::Arc;
use std::time::Duration;
use tokio::net::TcpListener;
use tokio::sync::oneshot;
use tokio::time::MissedTickBehavior;
use tokio_modbus::prelude::*;
use tokio_modbus::server::tcp::{accept_tcp_connection, Server};
use tokio_modbus::server::Service;
use tracing::{debug, error, info, warn};

pub const DEFAULT_MODBUS_PORT: u16 = 5020;
pub const DEFAULT_MODBUS_BIND: &str = "127.0.0.1";

/// How often a running server looks for a due count, so a count is at most this
/// much later than its period.
const CLOCK_PERIOD: Duration = Duration::from_secs(1);
/// How long the server waits before it tries to accept again after a failure.
const ACCEPT_PAUSE: Duration = Duration::from_secs(1);
/// How long closing the application waits for a change of the lifecycle.
const SHUTDOWN_LOCK_LIMIT: Duration = Duration::from_millis(500);

#[derive(Debug, Clone, Serialize)]
pub struct ModbusStatus {
    pub enabled: bool,
    pub running: bool,
    pub port: u16,
    pub bind: String,
    pub write_enabled: bool,
    pub last_error: String,
}

struct PlcModbusService {
    memory: Arc<PlcMemory>,
    map: Arc<ModbusMap>,
    write_log: Arc<WriteLog>,
}

impl Clone for PlcModbusService {
    fn clone(&self) -> Self {
        Self {
            memory: Arc::clone(&self.memory),
            map: Arc::clone(&self.map),
            write_log: Arc::clone(&self.write_log),
        }
    }
}

impl Service for PlcModbusService {
    type Request = Request<'static>;
    type Response = Response;
    type Exception = ExceptionCode;
    type Future = Pin<Box<dyn Future<Output = Result<Self::Response, Self::Exception>> + Send>>;

    fn call(&self, req: Self::Request) -> Self::Future {
        let memory = Arc::clone(&self.memory);
        let map = Arc::clone(&self.map);
        let write_log = Arc::clone(&self.write_log);
        Box::pin(async move {
            let started = std::time::Instant::now();
            let summary = describe_request(&req);
            // Only writes are counted; a read never waits for that lock.
            let result = if is_write_request(&req) {
                write_log.handle(|| answer_request(&memory, &map, req))
            } else {
                answer_request(&memory, &map, req).0
            };
            let elapsed_us = started.elapsed().as_micros() as u64;
            match &result {
                Ok(_) => {
                    debug!(target: "modbus", request = %summary, elapsed_us, "request served")
                }
                Err(e) => {
                    warn!(target: "modbus", request = %summary, exception = ?e, elapsed_us, "request rejected")
                }
            }
            result
        })
    }
}

// ─── Process-image accessors (area-aware) ────────────────────────────────────

fn get_plc_bit(memory: &PlcMemory, area: MemArea, index: u16) -> Result<bool, ExceptionCode> {
    match area {
        MemArea::Coil => memory
            .get_coil(index)
            .map_err(|_| ExceptionCode::IllegalDataAddress),
        MemArea::Discrete => memory
            .get_discrete(index)
            .map_err(|_| ExceptionCode::IllegalDataAddress),
        MemArea::MemoryBit => memory
            .get_memory_bit(index)
            .map_err(|_| ExceptionCode::IllegalDataAddress),
        MemArea::Holding => memory
            .get_holding(index)
            .map(|v| v != 0)
            .map_err(|_| ExceptionCode::IllegalDataAddress),
        MemArea::InputReg => memory
            .get_input_reg(index)
            .map(|v| v != 0)
            .map_err(|_| ExceptionCode::IllegalDataAddress),
        MemArea::MemoryWord => memory
            .get_memory_word(index)
            .map(|v| v != 0)
            .map_err(|_| ExceptionCode::IllegalDataAddress),
        MemArea::Constant => Err(ExceptionCode::IllegalDataAddress),
    }
}

fn set_plc_bit(
    memory: &PlcMemory,
    area: MemArea,
    index: u16,
    value: bool,
) -> Result<(), ExceptionCode> {
    match area {
        MemArea::Coil => memory
            .set_coil(index, value)
            .map_err(|_| ExceptionCode::IllegalDataAddress),
        MemArea::Discrete => memory
            .set_discrete(index, value)
            .map_err(|_| ExceptionCode::IllegalDataAddress),
        MemArea::MemoryBit => memory
            .set_memory_bit(index, value)
            .map_err(|_| ExceptionCode::IllegalDataAddress),
        MemArea::Holding => memory
            .set_holding(index, if value { 1 } else { 0 })
            .map_err(|_| ExceptionCode::IllegalDataAddress),
        MemArea::InputReg => memory
            .set_input_reg(index, if value { 1 } else { 0 })
            .map_err(|_| ExceptionCode::IllegalDataAddress),
        MemArea::MemoryWord => memory
            .set_memory_word(index, if value { 1 } else { 0 })
            .map_err(|_| ExceptionCode::IllegalDataAddress),
        MemArea::Constant => Err(ExceptionCode::IllegalDataAddress),
    }
}

fn get_plc_word(memory: &PlcMemory, area: MemArea, index: u16) -> Result<u16, ExceptionCode> {
    match area {
        MemArea::Holding => memory
            .get_holding(index)
            .map_err(|_| ExceptionCode::IllegalDataAddress),
        MemArea::InputReg => memory
            .get_input_reg(index)
            .map_err(|_| ExceptionCode::IllegalDataAddress),
        MemArea::MemoryWord => memory
            .get_memory_word(index)
            .map_err(|_| ExceptionCode::IllegalDataAddress),
        MemArea::Coil => memory
            .get_coil(index)
            .map(|b| if b { 1 } else { 0 })
            .map_err(|_| ExceptionCode::IllegalDataAddress),
        MemArea::Discrete => memory
            .get_discrete(index)
            .map(|b| if b { 1 } else { 0 })
            .map_err(|_| ExceptionCode::IllegalDataAddress),
        MemArea::MemoryBit => memory
            .get_memory_bit(index)
            .map(|b| if b { 1 } else { 0 })
            .map_err(|_| ExceptionCode::IllegalDataAddress),
        MemArea::Constant => Err(ExceptionCode::IllegalDataAddress),
    }
}

fn set_plc_word(
    memory: &PlcMemory,
    area: MemArea,
    index: u16,
    value: u16,
) -> Result<(), ExceptionCode> {
    match area {
        MemArea::Holding => memory
            .set_holding(index, value)
            .map_err(|_| ExceptionCode::IllegalDataAddress),
        MemArea::InputReg => memory
            .set_input_reg(index, value)
            .map_err(|_| ExceptionCode::IllegalDataAddress),
        MemArea::MemoryWord => memory
            .set_memory_word(index, value)
            .map_err(|_| ExceptionCode::IllegalDataAddress),
        MemArea::Coil => memory
            .set_coil(index, value != 0)
            .map_err(|_| ExceptionCode::IllegalDataAddress),
        MemArea::Discrete => memory
            .set_discrete(index, value != 0)
            .map_err(|_| ExceptionCode::IllegalDataAddress),
        MemArea::MemoryBit => memory
            .set_memory_bit(index, value != 0)
            .map_err(|_| ExceptionCode::IllegalDataAddress),
        MemArea::Constant => Err(ExceptionCode::IllegalDataAddress),
    }
}

fn get_word_bit(
    memory: &PlcMemory,
    area: MemArea,
    word_index: u16,
    bit: u8,
) -> Result<bool, ExceptionCode> {
    let word = get_plc_word(memory, area, word_index)?;
    Ok(((word >> bit) & 1) != 0)
}

fn set_word_bit(
    memory: &PlcMemory,
    area: MemArea,
    word_index: u16,
    bit: u8,
    value: bool,
) -> Result<(), ExceptionCode> {
    let word = get_plc_word(memory, area, word_index)?;
    let mask = 1u16 << bit;
    let next = if value { word | mask } else { word & !mask };
    set_plc_word(memory, area, word_index, next)
}

fn pack_bits(memory: &PlcMemory, area: MemArea, start: u16) -> Result<u16, ExceptionCode> {
    let mut word = 0u16;
    for i in 0u16..16 {
        let idx = start
            .checked_add(i)
            .ok_or(ExceptionCode::IllegalDataAddress)?;
        if get_plc_bit(memory, area, idx)? {
            word |= 1u16 << i;
        }
    }
    Ok(word)
}

fn unpack_bits(
    memory: &PlcMemory,
    area: MemArea,
    start: u16,
    value: u16,
) -> Result<(), ExceptionCode> {
    for i in 0u16..16 {
        let idx = start
            .checked_add(i)
            .ok_or(ExceptionCode::IllegalDataAddress)?;
        let bit = ((value >> i) & 1) != 0;
        set_plc_bit(memory, area, idx, bit)?;
    }
    Ok(())
}

// ─── Mapped Modbus table access ──────────────────────────────────────────────

fn resolve_bit(
    map: &ModbusMap,
    table: ModbusTable,
    addr: u16,
) -> Result<ResolvedBit, ExceptionCode> {
    map.resolve_bit(table, addr)
        .ok_or(ExceptionCode::IllegalDataAddress)
}

fn read_bit(memory: &PlcMemory, target: ResolvedBit) -> Result<bool, ExceptionCode> {
    match target {
        ResolvedBit::Direct { area, index, .. } => get_plc_bit(memory, area, index),
        ResolvedBit::FromWord {
            area,
            word_index,
            bit,
            ..
        } => get_word_bit(memory, area, word_index, bit),
    }
}

fn write_bit(memory: &PlcMemory, target: ResolvedBit, value: bool) -> Result<(), ExceptionCode> {
    match target {
        ResolvedBit::Direct { area, index, .. } => set_plc_bit(memory, area, index, value),
        ResolvedBit::FromWord {
            area,
            word_index,
            bit,
            ..
        } => set_word_bit(memory, area, word_index, bit, value),
    }
}

fn read_bit_mapped(
    memory: &PlcMemory,
    map: &ModbusMap,
    table: ModbusTable,
    addr: u16,
) -> Result<bool, ExceptionCode> {
    read_bit(memory, resolve_bit(map, table, addr)?)
}

fn resolve_reg(
    map: &ModbusMap,
    table: ModbusTable,
    addr: u16,
) -> Result<ResolvedReg, ExceptionCode> {
    map.resolve_reg(table, addr)
        .ok_or(ExceptionCode::IllegalDataAddress)
}

fn read_reg(memory: &PlcMemory, target: ResolvedReg) -> Result<u16, ExceptionCode> {
    match target {
        ResolvedReg::Direct { area, index, .. } => get_plc_word(memory, area, index),
        ResolvedReg::FromBits { area, start, .. } => pack_bits(memory, area, start),
    }
}

fn write_reg(memory: &PlcMemory, target: ResolvedReg, value: u16) -> Result<(), ExceptionCode> {
    match target {
        ResolvedReg::Direct { area, index, .. } => set_plc_word(memory, area, index, value),
        ResolvedReg::FromBits { area, start, .. } => unpack_bits(memory, area, start, value),
    }
}

fn read_reg_mapped(
    memory: &PlcMemory,
    map: &ModbusMap,
    table: ModbusTable,
    addr: u16,
) -> Result<u16, ExceptionCode> {
    read_reg(memory, resolve_reg(map, table, addr)?)
}

/// What an accepted write request did.
struct Applied {
    written: Vec<Write>,
    /// Write-protected targets that Silent drop left out.
    dropped: Vec<Target>,
}

/// A refused write request: the reason for the audit trail and the exception for
/// the client. Two reasons share `IllegalDataAddress`, so the reason is set
/// where the request is refused.
#[derive(Debug)]
struct Refused {
    reason: Kind,
    exception: ExceptionCode,
}

/// Every other way the planning of a write fails is an address that leads
/// nowhere: past 65535, without a rule, or outside the PLC memory.
impl From<ExceptionCode> for Refused {
    fn from(exception: ExceptionCode) -> Self {
        Self {
            reason: Kind::Unmapped,
            exception,
        }
    }
}

/// Modbus address of the value at `offset` in a write request.
fn write_address(start: u16, offset: usize) -> Result<u16, ExceptionCode> {
    u16::try_from(offset)
        .ok()
        .and_then(|offset| start.checked_add(offset))
        .ok_or(ExceptionCode::IllegalDataAddress)
}

/// Write `values` to consecutive coils from `start` (FC05/15).
///
/// A rejected request changes nothing: every address is resolved and checked
/// before the first write. This is not a snapshot against the scan, which can
/// run between two writes of an accepted request. In Silent drop mode,
/// write-protected targets are skipped. Returns what was written and skipped.
fn write_coils(
    memory: &PlcMemory,
    map: &ModbusMap,
    start: u16,
    values: &[bool],
) -> Result<Applied, Refused> {
    let mut plan = Vec::with_capacity(values.len());
    let mut dropped = Vec::new();
    for (offset, &value) in values.iter().enumerate() {
        let addr = write_address(start, offset)?;
        let target = resolve_bit(map, ModbusTable::Coil, addr)?;
        if target.write_protected() {
            deny_write(map, "bit", addr)?;
            dropped.push(Target::Bit(target));
            continue;
        }
        // Readable means writable: PLC areas have a fixed size.
        read_bit(memory, target)?;
        plan.push((target, value));
    }
    let mut written = Vec::with_capacity(plan.len());
    for (target, value) in plan {
        write_bit(memory, target, value)?;
        written.push(Write::Bit(target, value));
    }
    Ok(Applied { written, dropped })
}

/// Write `values` to consecutive holding registers from `start` (FC06/16).
/// Same guarantee as [`write_coils`].
fn write_holdings(
    memory: &PlcMemory,
    map: &ModbusMap,
    start: u16,
    values: &[u16],
) -> Result<Applied, Refused> {
    let mut plan = Vec::with_capacity(values.len());
    let mut dropped = Vec::new();
    for (offset, &value) in values.iter().enumerate() {
        let addr = write_address(start, offset)?;
        let target = resolve_reg(map, ModbusTable::Holding, addr)?;
        if target.write_protected() {
            deny_write(map, "reg", addr)?;
            dropped.push(Target::Register(target));
            continue;
        }
        // Covers all 16 bits of a packed register.
        read_reg(memory, target)?;
        plan.push((target, value));
    }
    let mut written = Vec::with_capacity(plan.len());
    for (target, value) in plan {
        write_reg(memory, target, value)?;
        written.push(Write::Register(target, value));
    }
    Ok(Applied { written, dropped })
}

/// Per-rule write protect handling. Global write-off is handled separately.
/// `Ok` means: skip this target (Silent drop).
fn deny_write(map: &ModbusMap, kind: &str, addr: u16) -> Result<(), Refused> {
    match map.write_protect_mode() {
        WriteProtectMode::Strict => {
            warn!(target: "modbus", kind, addr, "write blocked (rule write-protected, strict)");
            Err(Refused {
                reason: Kind::Protected,
                exception: ExceptionCode::IllegalDataAddress,
            })
        }
        WriteProtectMode::SilentDrop => {
            warn!(target: "modbus", kind, addr, "write silently dropped (rule write-protected)");
            Ok(())
        }
    }
}

/// Human-readable one-line summary of a Modbus request for logging.
fn describe_request(req: &Request<'static>) -> String {
    match req {
        Request::ReadCoils(a, q) => format!("ReadCoils(FC01) addr={a} qty={q}"),
        Request::ReadDiscreteInputs(a, q) => format!("ReadDiscreteInputs(FC02) addr={a} qty={q}"),
        Request::ReadHoldingRegisters(a, q) => {
            format!("ReadHoldingRegisters(FC03) addr={a} qty={q}")
        }
        Request::ReadInputRegisters(a, q) => format!("ReadInputRegisters(FC04) addr={a} qty={q}"),
        Request::WriteSingleCoil(a, v) => format!("WriteSingleCoil(FC05) addr={a} val={v}"),
        Request::WriteSingleRegister(a, v) => format!("WriteSingleRegister(FC06) addr={a} val={v}"),
        Request::WriteMultipleCoils(a, v) => {
            format!("WriteMultipleCoils(FC15) addr={a} qty={}", v.len())
        }
        Request::WriteMultipleRegisters(a, v) => {
            format!("WriteMultipleRegisters(FC16) addr={a} qty={}", v.len())
        }
        other => format!("{other:?}"),
    }
}

/// Requests that go through the write log.
fn is_write_request(req: &Request<'static>) -> bool {
    matches!(
        req,
        Request::WriteSingleCoil(..)
            | Request::WriteSingleRegister(..)
            | Request::WriteMultipleCoils(..)
            | Request::WriteMultipleRegisters(..)
    ) || unsupported_write(req).is_some()
}

/// FC21, FC22 and FC23 write too, and the server supports none of them. Other
/// unsupported functions, such as diagnostics, are not write requests.
fn unsupported_write(req: &Request<'static>) -> Option<WriteReport> {
    let (function, span) = match req {
        // tokio-modbus has no variant for FC21 (Write File Record).
        Request::Custom(0x15, _) => ("FC21", None),
        Request::MaskWriteRegister(addr, ..) => ("FC22", Some((*addr, 1))),
        Request::ReadWriteMultipleRegisters(_, _, addr, values) => {
            ("FC23", Some((*addr, values.len())))
        }
        _ => return None,
    };
    Some(WriteReport {
        function,
        span,
        outcome: Outcome::Refused(Kind::Unsupported),
    })
}

/// The reply to a request and, for a write request, what it did.
type Answer = (Result<Response, ExceptionCode>, Option<WriteReport>);

/// The answer to a write request whose gate is open.
fn write_answer(
    function: &'static str,
    address: u16,
    quantity: usize,
    result: Result<Applied, Refused>,
    response: Response,
) -> Answer {
    let (reply, outcome) = match result {
        Ok(Applied { written, dropped }) => (Ok(response), Outcome::Done { written, dropped }),
        Err(refused) => (Err(refused.exception), Outcome::Refused(refused.reason)),
    };
    let report = WriteReport {
        function,
        span: Some((address, quantity)),
        outcome,
    };
    (reply, Some(report))
}

/// The answer to a write request while SCADA writes are switched off.
fn write_disabled(function: &'static str, address: u16, quantity: usize) -> Answer {
    let report = WriteReport {
        function,
        span: Some((address, quantity)),
        outcome: Outcome::Refused(Kind::WriteDisabled),
    };
    // 0x04, before any address is looked at.
    (Err(ExceptionCode::ServerDeviceFailure), Some(report))
}

fn answer_request(memory: &PlcMemory, map: &ModbusMap, req: Request<'static>) -> Answer {
    match req {
        Request::WriteSingleCoil(addr, value) => {
            if !memory.allow_modbus_write() {
                return write_disabled("FC05", addr, 1);
            }
            // SilentDrop skips the target; the response still acknowledges.
            let result = write_coils(memory, map, addr, &[value]);
            let response = Response::WriteSingleCoil(addr, value);
            write_answer("FC05", addr, 1, result, response)
        }
        Request::WriteSingleRegister(addr, value) => {
            if !memory.allow_modbus_write() {
                // 0x04 — global gate off (UI: Modbus → Allow SCADA writes)
                warn!(
                    addr,
                    value, "WriteSingleRegister denied: SCADA writes disabled (enable in app)"
                );
                return write_disabled("FC06", addr, 1);
            }
            let result = write_holdings(memory, map, addr, &[value]);
            let response = Response::WriteSingleRegister(addr, value);
            write_answer("FC06", addr, 1, result, response)
        }
        Request::WriteMultipleCoils(addr, values) => {
            if !memory.allow_modbus_write() {
                return write_disabled("FC15", addr, values.len());
            }
            let qty = values.len() as u16;
            let result = write_coils(memory, map, addr, &values);
            let response = Response::WriteMultipleCoils(addr, qty);
            write_answer("FC15", addr, values.len(), result, response)
        }
        Request::WriteMultipleRegisters(addr, values) => {
            if !memory.allow_modbus_write() {
                warn!(
                    addr,
                    qty = values.len(),
                    "WriteMultipleRegisters denied: SCADA writes disabled (enable in app)"
                );
                return write_disabled("FC16", addr, values.len());
            }
            let qty = values.len() as u16;
            let result = write_holdings(memory, map, addr, &values);
            let response = Response::WriteMultipleRegisters(addr, qty);
            write_answer("FC16", addr, values.len(), result, response)
        }
        other => {
            let report = unsupported_write(&other);
            (answer_other(memory, map, other), report)
        }
    }
}

/// `answer_request` without the report, for the tests of the protocol.
#[cfg(test)]
fn handle_request(
    memory: &PlcMemory,
    map: &ModbusMap,
    req: Request<'static>,
) -> Result<Response, ExceptionCode> {
    answer_request(memory, map, req).0
}

/// Reads and the functions that the server does not support.
fn answer_other(
    memory: &PlcMemory,
    map: &ModbusMap,
    req: Request<'static>,
) -> Result<Response, ExceptionCode> {
    match req {
        Request::ReadCoils(addr, qty) => {
            if qty == 0 || qty > 2000 {
                return Err(ExceptionCode::IllegalDataValue);
            }
            let mut bits = Vec::with_capacity(qty as usize);
            for i in 0..qty {
                bits.push(read_bit_mapped(
                    memory,
                    map,
                    ModbusTable::Coil,
                    addr.saturating_add(i),
                )?);
            }
            Ok(Response::ReadCoils(bits))
        }
        Request::ReadDiscreteInputs(addr, qty) => {
            if qty == 0 || qty > 2000 {
                return Err(ExceptionCode::IllegalDataValue);
            }
            let mut bits = Vec::with_capacity(qty as usize);
            for i in 0..qty {
                bits.push(read_bit_mapped(
                    memory,
                    map,
                    ModbusTable::Discrete,
                    addr.saturating_add(i),
                )?);
            }
            Ok(Response::ReadDiscreteInputs(bits))
        }
        Request::ReadHoldingRegisters(addr, qty) => {
            if qty == 0 || qty > 125 {
                return Err(ExceptionCode::IllegalDataValue);
            }
            let mut regs = Vec::with_capacity(qty as usize);
            for i in 0..qty {
                regs.push(read_reg_mapped(
                    memory,
                    map,
                    ModbusTable::Holding,
                    addr.saturating_add(i),
                )?);
            }
            Ok(Response::ReadHoldingRegisters(regs))
        }
        Request::ReadInputRegisters(addr, qty) => {
            if qty == 0 || qty > 125 {
                return Err(ExceptionCode::IllegalDataValue);
            }
            let mut regs = Vec::with_capacity(qty as usize);
            for i in 0..qty {
                regs.push(read_reg_mapped(
                    memory,
                    map,
                    ModbusTable::InputReg,
                    addr.saturating_add(i),
                )?);
            }
            Ok(Response::ReadInputRegisters(regs))
        }
        other => {
            warn!(?other, "unsupported Modbus function");
            Err(ExceptionCode::IllegalFunction)
        }
    }
}

/// Bind the listener, retrying briefly on `AddrInUse` (WSAEADDRINUSE on Windows).
///
/// On Windows a port held by a just-closed listener stays unbindable for ~1–3 s and
/// `SO_REUSEADDR` is intentionally not used (it would allow socket hijacking), so a
/// stop→start / port-change cycle can otherwise fail to rebind. Retrying with a short
/// backoff makes the restart deterministic without weakening socket security.
async fn bind_with_retry(
    addr: SocketAddr,
    port: u16,
    attempts: u32,
) -> std::io::Result<TcpListener> {
    let mut last: Option<std::io::Error> = None;
    for attempt in 1..=attempts {
        match TcpListener::bind(addr).await {
            Ok(listener) => {
                if attempt > 1 {
                    info!(target: "modbus", %port, attempt, "bind succeeded after retry");
                }
                return Ok(listener);
            }
            Err(e) if e.kind() == std::io::ErrorKind::AddrInUse => {
                if attempt < attempts {
                    warn!(target: "modbus", %port, attempt, error = %e,
                        "port busy, retrying in 200ms");
                    tokio::time::sleep(std::time::Duration::from_millis(200)).await;
                }
                last = Some(e);
            }
            Err(e) => return Err(e),
        }
    }
    Err(last.unwrap_or_else(|| std::io::Error::new(std::io::ErrorKind::AddrInUse, "bind failed")))
}

/// Accepts clients for good: each time `serve` ends, it is started again.
///
/// `serve` of tokio-modbus ends at the first failed accept, for example when the
/// process is out of file descriptors. Connected clients do not notice, because
/// they run in tasks of their own. While accepting fails, `problem` says why; it
/// is cleared once accepting has gone on for a whole `pause`.
async fn keep_accepting<F>(
    serve: impl Fn() -> F,
    pause: Duration,
    problem: &Mutex<String>,
) -> Infallible
where
    F: Future<Output = std::io::Result<()>>,
{
    use std::io::ErrorKind::{ConnectionAborted, ConnectionRefused, ConnectionReset};

    loop {
        let serving = serve();
        tokio::pin!(serving);
        let shown = !problem.lock().is_empty();
        let ended = match tokio::time::timeout(pause, &mut serving).await {
            Ok(ended) => ended,
            Err(_) => {
                if shown {
                    problem.lock().clear();
                    info!(target: "modbus", "accepting connections again");
                }
                serving.await
            }
        };
        let reason = match ended {
            // Only that client is gone, before it was accepted.
            Err(e)
                if matches!(
                    e.kind(),
                    ConnectionAborted | ConnectionRefused | ConnectionReset
                ) =>
            {
                continue;
            }
            Err(e) => format!("cannot accept new connections: {e}"),
            Ok(()) => "cannot accept new connections".to_string(),
        };
        // Once per problem, because the next try may fail in the same way.
        if *problem.lock() != reason {
            error!(target: "modbus", "{reason}");
            *problem.lock() = reason;
        }
        tokio::time::sleep(pause).await;
    }
}

/// Run the Modbus TCP serve loop until `shutdown` fires. Extracted so it can be
/// driven directly from an integration test over a real loopback socket.
///
/// `shutdown` ends only the accept loop. Each client runs in a task spawned by
/// tokio-modbus, so the clients go when the runtime is dropped.
async fn run_server(
    listener: TcpListener,
    memory: Arc<PlcMemory>,
    map: Arc<ModbusMap>,
    write_log: Arc<WriteLog>,
    problem: Arc<Mutex<String>>,
    shutdown: oneshot::Receiver<()>,
) {
    let server = Server::new(listener);
    let clock_log = Arc::clone(&write_log);
    let on_connected = move |stream, socket_addr| {
        let mem = Arc::clone(&memory);
        let map = Arc::clone(&map);
        let write_log = Arc::clone(&write_log);
        async move {
            info!(target: "modbus", %socket_addr, "client connected");
            let service = PlcModbusService {
                memory: mem,
                map,
                write_log,
            };
            let accepted =
                accept_tcp_connection(stream, socket_addr, move |_addr| Ok(Some(service.clone())))?;
            Ok(accepted.map(|(service, stream)| (service, FrameGuard::new(stream))))
        }
    };
    // Pinned once: a tick of the clock must not cancel the accept loop.
    let serve = || {
        server.serve(&on_connected, |err| {
            warn!(target: "modbus", error = %err, "client processing error / disconnect");
        })
    };
    let accepting = keep_accepting(serve, ACCEPT_PAUSE, &problem);
    tokio::pin!(accepting);
    let mut shutdown = shutdown;
    let mut clock = tokio::time::interval(CLOCK_PERIOD);
    clock.set_missed_tick_behavior(MissedTickBehavior::Delay);
    loop {
        tokio::select! {
            never = &mut accepting => match never {},
            _ = &mut shutdown => {
                info!(target: "modbus", "shutdown signal received");
                break;
            }
            _ = clock.tick() => clock_log.tick(),
        }
    }
}

/// One running server: a named thread with its own current-thread runtime.
///
/// tokio-modbus spawns a task per connection and gives no handle to it, so the
/// way to take the clients down is to drop the runtime they live on.
struct ServerThread {
    shutdown: oneshot::Sender<()>,
    thread: std::thread::JoinHandle<()>,
}

impl ServerThread {
    /// Start a server and wait until it listens on `port`, or report why it does not.
    ///
    /// `on_listening` runs once the port is open and before the first client is
    /// served; clients that connect meanwhile wait.
    fn spawn(
        port: u16,
        attempts: u32,
        service: PlcModbusService,
        running: Arc<AtomicBool>,
        problem: Arc<Mutex<String>>,
        on_listening: impl FnOnce(),
    ) -> Result<Self, String> {
        let (shutdown, shutdown_rx) = oneshot::channel::<()>();
        let (report, reported) = std::sync::mpsc::channel::<Result<(), String>>();
        let (serve, may_serve) = std::sync::mpsc::channel::<()>();
        let thread = std::thread::Builder::new()
            .name("modbus-tcp".into())
            .spawn(move || {
                let runtime = match tokio::runtime::Builder::new_current_thread()
                    .enable_all()
                    .build()
                {
                    Ok(runtime) => runtime,
                    Err(e) => {
                        let _ = report.send(Err(format!("modbus runtime: {e}")));
                        return;
                    }
                };
                let bound = runtime.block_on(async {
                    let addr: SocketAddr = format!("{DEFAULT_MODBUS_BIND}:{port}")
                        .parse()
                        .map_err(|e| format!("bind {port}: {e}"))?;
                    bind_with_retry(addr, port, attempts)
                        .await
                        .map_err(|e| format!("bind {port}: {e}"))
                });
                let listener = match bound {
                    Ok(listener) => listener,
                    Err(e) => {
                        let _ = report.send(Err(e));
                        return;
                    }
                };
                running.store(true, Ordering::SeqCst);
                info!(target: "modbus", %port, "Modbus TCP slave listening");
                let _ = report.send(Ok(()));
                let _ = may_serve.recv();

                let write_log = Arc::clone(&service.write_log);
                runtime.block_on(run_server(
                    listener,
                    service.memory,
                    service.map,
                    service.write_log,
                    problem,
                    shutdown_rx,
                ));

                // Closes every client socket before the server counts as stopped.
                drop(runtime);
                // No client is left to write, and `stop` waits for this thread,
                // so the count is recorded before what ended the server.
                write_log.flush();
                running.store(false, Ordering::SeqCst);
                info!(target: "modbus", %port, "Modbus TCP slave stopped");
            })
            .map_err(|e| format!("modbus thread: {e}"))?;

        let server = Self { shutdown, thread };
        let failure = match reported.recv() {
            Ok(Ok(())) => {
                on_listening();
                let _ = serve.send(());
                return Ok(server);
            }
            Ok(Err(e)) => e,
            Err(e) => format!("modbus thread: {e}"),
        };
        server.stop();
        Err(failure)
    }

    /// Close the port and every connection; returns once both are gone.
    fn stop(self) {
        // Fails only if the server thread has panicked.
        let _ = self.shutdown.send(());
        if self.thread.join().is_err() {
            error!(target: "modbus", "Modbus server thread panicked");
        }
    }
}

/// What `start`, `stop` and `set_port` change together, under one lock.
#[derive(Default)]
struct Lifecycle {
    server: Option<ServerThread>,
    /// The port that was listening last, the only one worth retrying.
    last_port: Option<u16>,
}

/// Controllable Modbus TCP server (enable/disable, port change).
///
/// `start`, `stop` and `set_port` return only when the port is bound or closed,
/// so they block (up to about 4 s) and must not run on the UI thread.
/// `status` never waits for them.
pub struct ModbusController {
    memory: Arc<PlcMemory>,
    map: Arc<ModbusMap>,
    port: AtomicU16,
    enabled: AtomicBool,
    /// Written only by the server thread.
    running: Arc<AtomicBool>,
    /// Why the last start failed or the running server cannot accept clients.
    last_error: Arc<Mutex<String>>,
    lifecycle: Mutex<Lifecycle>,
    write_log: Arc<WriteLog>,
}

impl ModbusController {
    pub fn new(memory: Arc<PlcMemory>, map: Arc<ModbusMap>, audit: Arc<AuditTrail>) -> Arc<Self> {
        let write_log = WriteLog::new(Arc::clone(&memory), audit);
        Self::with_write_log(memory, map, write_log)
    }

    fn with_write_log(
        memory: Arc<PlcMemory>,
        map: Arc<ModbusMap>,
        write_log: Arc<WriteLog>,
    ) -> Arc<Self> {
        Arc::new(Self {
            write_log,
            memory,
            map,
            port: AtomicU16::new(DEFAULT_MODBUS_PORT),
            enabled: AtomicBool::new(false),
            running: Arc::new(AtomicBool::new(false)),
            last_error: Arc::new(Mutex::new(String::new())),
            lifecycle: Mutex::new(Lifecycle::default()),
        })
    }

    /// Switches SCADA writes and calls `record`, which adds the entry of it. A
    /// request in flight ends wholly before or after the switch, and the counts
    /// from before it stand before the entry.
    pub fn set_write_enabled(&self, allow: bool, record: impl FnOnce()) {
        self.write_log
            .end_series(|| self.memory.set_allow_modbus_write(allow), record);
    }

    /// Ends the server because the application closes; the count is recorded.
    ///
    /// A change of the port holds the lifecycle for seconds. This does not wait
    /// that long: it then only records the count.
    pub fn shut_down(&self) {
        match self.lifecycle.try_lock_for(SHUTDOWN_LOCK_LIMIT) {
            Some(mut lifecycle) => self.stop_locked(&mut lifecycle),
            None => self.write_log.flush(),
        }
    }

    pub fn map(&self) -> Arc<ModbusMap> {
        Arc::clone(&self.map)
    }

    pub fn status(&self) -> ModbusStatus {
        ModbusStatus {
            enabled: self.enabled.load(Ordering::SeqCst),
            running: self.running.load(Ordering::SeqCst),
            port: self.port.load(Ordering::SeqCst),
            bind: DEFAULT_MODBUS_BIND.into(),
            write_enabled: self.memory.allow_modbus_write(),
            last_error: self.last_error.lock().clone(),
        }
    }

    /// Changes the port and calls `record`, which adds the entry of it. A client
    /// on the new port is served only after that.
    pub fn set_port_and_record(&self, port: u16, record: impl FnOnce()) -> Result<(), String> {
        if port == 0 {
            return Err("port must be 1–65535".into());
        }

        let mut lifecycle = self.lifecycle.lock();
        let was_running = self.running.load(Ordering::SeqCst);
        self.stop_locked(&mut lifecycle);
        self.port.store(port, Ordering::SeqCst);
        if was_running {
            return self.start_locked(&mut lifecycle, record);
        }
        record();
        Ok(())
    }

    /// Starts the server and calls `record` with the port, which adds the entry
    /// of it. Clients are served only after that.
    pub fn start_and_record(&self, record: impl FnOnce(u16)) -> Result<ModbusStatus, String> {
        let mut lifecycle = self.lifecycle.lock();
        let port = self.port.load(Ordering::SeqCst);
        self.start_locked(&mut lifecycle, || record(port))?;
        Ok(self.status())
    }

    /// `set_port_and_record` for tests that need no entry.
    #[cfg(test)]
    pub fn set_port(&self, port: u16) -> Result<(), String> {
        self.set_port_and_record(port, || ())
    }

    /// `start_and_record` for tests that need no entry.
    #[cfg(test)]
    pub fn start(&self) -> Result<ModbusStatus, String> {
        self.start_and_record(|_| ())
    }

    pub fn stop(&self) -> ModbusStatus {
        let mut lifecycle = self.lifecycle.lock();
        self.stop_locked(&mut lifecycle);
        self.status()
    }

    fn stop_locked(&self, lifecycle: &mut Lifecycle) {
        self.enabled.store(false, Ordering::SeqCst);
        if let Some(server) = lifecycle.server.take() {
            server.stop();
        }
        // Only now, because the server may write to it until it has ended.
        self.last_error.lock().clear();
    }

    /// `record` runs before the server serves its first client, and not at all
    /// when the start fails.
    fn start_locked(&self, lifecycle: &mut Lifecycle, record: impl FnOnce()) -> Result<(), String> {
        if self.running.load(Ordering::SeqCst) {
            record();
            return Ok(());
        }
        // A server thread that panicked still has to be joined.
        if let Some(server) = lifecycle.server.take() {
            server.stop();
        }
        // Before the server runs, because from then on it is the one to write here.
        self.last_error.lock().clear();
        let port = self.port.load(Ordering::SeqCst);
        // Any other busy port belongs to someone else, so fail at once.
        let attempts = if lifecycle.last_port == Some(port) {
            20
        } else {
            1
        };
        match ServerThread::spawn(
            port,
            attempts,
            PlcModbusService {
                memory: Arc::clone(&self.memory),
                map: Arc::clone(&self.map),
                write_log: Arc::clone(&self.write_log),
            },
            Arc::clone(&self.running),
            Arc::clone(&self.last_error),
            record,
        ) {
            Ok(server) => {
                lifecycle.server = Some(server);
                lifecycle.last_port = Some(port);
                self.enabled.store(true, Ordering::SeqCst);
                Ok(())
            }
            Err(e) => {
                error!(target: "modbus", error = %e, %port, "Modbus TCP start failed");
                self.enabled.store(false, Ordering::SeqCst);
                self.last_error.lock().clone_from(&e);
                Err(e)
            }
        }
    }
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;
    use crate::plc::compiler::{compile, Address, LadderElement, LadderProgram, MathOp, Rung};
    use crate::plc::engine::{PlcEngine, ScanEvents, ScanTickEvent};
    use crate::plc::memory::{MemorySnapshot, PlcRunState};
    use std::time::{Duration, Instant};

    #[tokio::test(flavor = "multi_thread", worker_threads = 2)]
    async fn server_answers_read_holding_over_real_socket() {
        use tokio::io::{AsyncReadExt, AsyncWriteExt};
        use tokio::net::TcpStream;

        let memory = PlcMemory::new().into_arc();
        memory.set_holding(41, 0x1234).unwrap();
        let map = ModbusMap::new();

        let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
        let addr = listener.local_addr().unwrap();
        let (tx, rx) = oneshot::channel();
        let write_log = WriteLog::new(Arc::clone(&memory), AuditTrail::new());
        let handle = tokio::spawn(run_server(
            listener,
            memory,
            map,
            write_log,
            Arc::default(),
            rx,
        ));

        let mut stream = TcpStream::connect(addr).await.unwrap();
        // MBAP: txn=1 proto=0 len=6 unit=1 | PDU: FC=0x03 addr=41(0x0029) qty=1
        let req = [
            0x00u8, 0x01, 0x00, 0x00, 0x00, 0x06, 0x01, 0x03, 0x00, 0x29, 0x00, 0x01,
        ];
        stream.write_all(&req).await.unwrap();

        // Response = 7-byte MBAP + FC + byte-count + 2 data bytes = 11 bytes.
        let mut resp = [0u8; 11];
        stream.read_exact(&mut resp).await.unwrap();
        assert_eq!(resp[7], 0x03, "function code echoed");
        assert_eq!(resp[8], 0x02, "byte count = 2");
        assert_eq!(u16::from_be_bytes([resp[9], resp[10]]), 0x1234);

        let _ = tx.send(());
        let _ = handle.await;
    }

    // ─── Malformed frames, over real loopback sockets ───
    //
    // In the test profile a panic ends only the connection task, so a client sees
    // the same closed socket as after a clean refusal. These tests keep the server
    // on their own thread and count the panics raised there.

    thread_local! {
        static PANICS: std::cell::Cell<u32> = const { std::cell::Cell::new(0) };
    }

    /// A server on a free port, on the current thread, with its panics counted.
    async fn counted_server(
        writes: bool,
    ) -> (
        SocketAddr,
        Arc<PlcMemory>,
        Arc<WriteLog>,
        Arc<AuditTrail>,
        oneshot::Sender<()>,
    ) {
        static HOOK: std::sync::Once = std::sync::Once::new();
        HOOK.call_once(|| {
            let previous = std::panic::take_hook();
            std::panic::set_hook(Box::new(move |info| {
                let _ = PANICS.try_with(|panics| panics.set(panics.get() + 1));
                previous(info);
            }));
        });
        PANICS.set(0);

        let memory = PlcMemory::new().into_arc();
        memory.set_allow_modbus_write(writes);
        let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
        let addr = listener.local_addr().unwrap();
        let (stop, shutdown) = oneshot::channel();
        let audit = AuditTrail::new();
        let write_log = WriteLog::new(Arc::clone(&memory), Arc::clone(&audit));
        tokio::spawn(run_server(
            listener,
            Arc::clone(&memory),
            ModbusMap::new(),
            Arc::clone(&write_log),
            Arc::default(),
            shutdown,
        ));
        (addr, memory, write_log, audit, stop)
    }

    /// MBAP header with the right length (txn=1, unit=1) and the PDU.
    fn frame(pdu: &[u8]) -> Vec<u8> {
        let [hi, lo] = u16::try_from(pdu.len() + 1).unwrap().to_be_bytes();
        [&[0, 1, 0, 0, hi, lo, 1], pdu].concat()
    }

    async fn open(addr: SocketAddr) -> tokio::net::TcpStream {
        let stream = tokio::net::TcpStream::connect(addr).await.unwrap();
        stream.set_nodelay(true).unwrap();
        stream
    }

    /// Send `bytes` in pieces of `size`, giving the server time to read each one.
    async fn send_in_pieces(
        stream: &mut tokio::net::TcpStream,
        bytes: &[u8],
        size: usize,
    ) -> std::io::Result<()> {
        use tokio::io::AsyncWriteExt;

        for piece in bytes.chunks(size) {
            stream.write_all(piece).await?;
            if size < bytes.len() {
                tokio::time::sleep(Duration::from_millis(1)).await;
            }
        }
        Ok(())
    }

    /// Everything the server sends until it closes the connection, `None` if it
    /// keeps the connection open.
    async fn read_until_closed(stream: &mut tokio::net::TcpStream) -> Option<Vec<u8>> {
        use tokio::io::AsyncReadExt;

        let mut received = Vec::new();
        let closed =
            tokio::time::timeout(Duration::from_secs(1), stream.read_to_end(&mut received)).await;
        // A reset is a close too.
        closed.is_ok().then_some(received)
    }

    /// FC03 of R41 on an open connection must return 0x1234.
    async fn assert_served(stream: &mut tokio::net::TcpStream) {
        use tokio::io::{AsyncReadExt, AsyncWriteExt};

        stream.write_all(&frame(&[3, 0, 41, 0, 1])).await.unwrap();
        let mut reply = [0u8; 11];
        tokio::time::timeout(Duration::from_secs(5), stream.read_exact(&mut reply))
            .await
            .expect("the server must answer")
            .unwrap();
        assert_eq!(reply[..], frame(&[3, 2, 0x12, 0x34]));
    }

    #[tokio::test]
    async fn malformed_frames_close_only_their_own_connection() {
        let malformed = [
            (
                "FC15, 16 coils in 1 byte",
                vec![0, 1, 0, 0, 0, 8, 1, 0x0F, 0, 0, 0, 16, 1, 0xFF],
            ),
            (
                "FC15, 65535 coils in 0 bytes",
                frame(&[0x0F, 0, 0, 0xFF, 0xFF, 0]),
            ),
            (
                "FC15, 1 coil in 2 bytes",
                frame(&[0x0F, 0, 0, 0, 1, 2, 1, 0]),
            ),
            (
                "FC16, 32769 registers in 2 bytes",
                frame(&[0x10, 0, 0, 0x80, 1, 2, 0, 7]),
            ),
            (
                "FC23, 32769 registers in 2 bytes",
                frame(&[0x17, 0, 0, 0, 1, 0, 0, 0x80, 1, 2, 0, 7]),
            ),
            // Refused by the decoder itself.
            ("FC03 too short", frame(&[3, 0, 0])),
            ("FC05 with an extra byte", frame(&[5, 0, 0, 0xFF, 0, 0])),
            ("FC05, coil value 1", frame(&[5, 0, 0, 0, 1])),
            ("function code 0x80", frame(&[0x80])),
            ("protocol 1", vec![0, 1, 0, 1, 0, 6, 1, 5, 0, 0, 0xFF, 0]),
            ("length 0", vec![0, 1, 0, 0, 0, 0, 1]),
            ("length over the limit", vec![0, 1, 0, 0, 0xFF, 0xFF, 1]),
        ];
        let mut failures = Vec::new();
        for writes in [false, true] {
            let (addr, memory, write_log, audit, _stop) = counted_server(writes).await;
            memory.set_holding(41, 0x1234).unwrap();
            let before = serde_json::to_value(memory.snapshot()).unwrap();
            let mut bystander = open(addr).await;
            assert_served(&mut bystander).await;

            for (name, bytes) in &malformed {
                for size in [bytes.len(), 3, 1] {
                    PANICS.set(0);
                    let mut client = open(addr).await;
                    // Fails when the server closes before the last piece.
                    let _ = send_in_pieces(&mut client, bytes, size).await;
                    let reply = read_until_closed(&mut client).await;
                    let panics = PANICS.get();
                    if panics > 0 || reply != Some(vec![]) {
                        failures.push(format!(
                            "{name}, writes={writes}, pieces of {size}: \
                             panics={panics}, reply={reply:?}"
                        ));
                    }

                    assert_served(&mut bystander).await;
                    assert_served(&mut open(addr).await).await;
                }
            }
            assert!(failures.is_empty(), "{failures:#?}");
            assert_eq!(serde_json::to_value(memory.snapshot()).unwrap(), before);
            write_log.flush();
            assert!(audit.entries().is_empty(), "the frames never became writes");
        }
    }

    #[tokio::test]
    async fn frames_ahead_of_a_malformed_one_are_answered() {
        let (addr, memory, write_log, audit, _stop) = counted_server(true).await;
        let write_q0 = frame(&[5, 0, 0, 0xFF, 0]);
        let write_q1 = frame(&[5, 0, 1, 0xFF, 0]);
        let write_q9 = frame(&[5, 0, 9, 0xFF, 0]);
        let malformed = frame(&[0x0F, 0, 0, 0, 16, 1, 0xFF]);
        let bytes = [&write_q0[..], &write_q1, &malformed, &write_q9].concat();

        let mut client = open(addr).await;
        send_in_pieces(&mut client, &bytes, bytes.len())
            .await
            .unwrap();

        assert_eq!(
            read_until_closed(&mut client).await,
            Some([write_q0, write_q1].concat())
        );
        assert_eq!(PANICS.get(), 0, "server panicked");
        assert!(memory.get_coil(0).unwrap());
        assert!(memory.get_coil(1).unwrap());
        assert!(
            !memory.get_coil(9).unwrap(),
            "frame after the malformed one"
        );
        // One more write, Q1: neither the malformed frame nor Q9 is counted.
        write_log.flush();
        assert_eq!(
            entries(&audit),
            [
                from_client("MODBUS_WRITE", "FC05 addr=0 Q0=true"),
                from_client("MODBUS_WRITE_COUNT", "requests=1"),
            ]
        );
    }

    #[tokio::test]
    async fn valid_frames_get_the_same_replies_joined_or_split() {
        use tokio::io::AsyncReadExt;

        // The longest writes the protocol allows: 1968 coils, 123 and 121 registers.
        let coils = [&[0x0F, 0x03, 0xE8, 0x07, 0xB0, 246][..], &[0xFF; 246]].concat();
        let registers = [&[0x10, 0, 0, 0, 123, 246][..], &[1; 246]].concat();
        let read_write = [&[0x17, 0, 0, 0, 1, 0, 0, 0, 121, 242][..], &[1; 242]].concat();
        let custom = [&[0x41][..], &[7; 252]].concat();
        let exchanges: [(&[u8], &[u8], &[u8]); 9] = [
            // request, reply with writes off, reply with writes on
            (&[1, 0, 200, 0, 3], &[1, 1, 0], &[1, 1, 0]),
            (&[3, 0, 200, 0, 1], &[3, 2, 0, 0], &[3, 2, 0, 0]),
            (
                &[0x0F, 0, 0, 0, 9, 2, 0xFF, 1],
                &[0x8F, 4],
                &[0x0F, 0, 0, 0, 9],
            ),
            (&[0x0F, 0, 0, 0, 0, 0], &[0x8F, 4], &[0x0F, 0, 0, 0, 0]),
            (&coils, &[0x8F, 4], &[0x0F, 0x03, 0xE8, 0x07, 0xB0]),
            (&registers, &[0x90, 4], &[0x10, 0, 0, 0, 123]),
            (&read_write, &[0x97, 1], &[0x97, 1]),
            (&custom, &[0xC1, 1], &[0xC1, 1]),
            (&[0x11], &[0x91, 1], &[0x91, 1]),
        ];
        let requests: Vec<u8> = exchanges.iter().flat_map(|e| frame(e.0)).collect();
        let replies = [false, true].map(|writes| {
            let reply = |e: &(_, &[u8], &[u8])| frame(if writes { e.2 } else { e.1 });
            exchanges.iter().flat_map(reply).collect::<Vec<u8>>()
        });
        let check = |writes: bool, size: usize| {
            let (requests, expected) = (&requests, &replies[usize::from(writes)]);
            async move {
                let (addr, _memory, _write_log, _audit, _stop) = counted_server(writes).await;
                let mut client = open(addr).await;
                send_in_pieces(&mut client, requests, size).await.unwrap();
                let mut received = Vec::new();
                let _ = tokio::time::timeout(Duration::from_secs(5), async {
                    while received.len() < expected.len() {
                        if client.read_buf(&mut received).await.unwrap_or(0) == 0 {
                            break;
                        }
                    }
                })
                .await;
                assert_eq!(&received, expected, "writes={writes}, pieces of {size}");
            }
        };
        // At the same time, because sending byte by byte takes seconds.
        let sizes = [requests.len(), 100, 7, 1];
        futures::future::join_all(
            sizes
                .into_iter()
                .flat_map(|size| [check(false, size), check(true, size)]),
        )
        .await;
        assert_eq!(PANICS.get(), 0, "server panicked");
    }

    // ─── Accepting fails ───

    /// Runs `keep_accepting` on a server whose n-th accept loop ends with the
    /// n-th error, and the ones after the last error go on without one.
    struct Accepting {
        problem: Arc<Mutex<String>>,
        starts: Arc<std::sync::atomic::AtomicUsize>,
        task: tokio::task::JoinHandle<Infallible>,
    }

    const PAUSE: Duration = Duration::from_millis(100);

    impl Accepting {
        fn start(failures: Vec<std::io::Error>) -> Self {
            let problem = Arc::new(Mutex::new(String::new()));
            let starts = Arc::new(std::sync::atomic::AtomicUsize::new(0));
            let failures = Mutex::new(failures.into_iter());
            let (shown, count) = (Arc::clone(&problem), Arc::clone(&starts));
            let task = tokio::spawn(async move {
                let serve = || {
                    count.fetch_add(1, Ordering::SeqCst);
                    let failure = failures.lock().next();
                    async move {
                        match failure {
                            Some(e) => Err(e),
                            None => std::future::pending().await,
                        }
                    }
                };
                keep_accepting(serve, PAUSE, &shown).await
            });
            Self {
                problem,
                starts,
                task,
            }
        }

        fn starts(&self) -> usize {
            self.starts.load(Ordering::SeqCst)
        }

        /// Waits until `reached` holds, for at most 5 s.
        async fn until(&self, what: &str, reached: impl Fn(&Self) -> bool) {
            for _ in 0..500 {
                if reached(self) {
                    return;
                }
                tokio::time::sleep(Duration::from_millis(10)).await;
            }
            panic!("{what}: starts={}, {:?}", self.starts(), self.problem);
        }
    }

    #[tokio::test]
    async fn failed_accept_is_shown_and_retried_until_it_works() {
        let full = || std::io::Error::other("too many open files");
        let server = Accepting::start(vec![full(), full()]);

        server
            .until("shown", |s| !s.problem.lock().is_empty())
            .await;
        assert_eq!(
            *server.problem.lock(),
            "cannot accept new connections: too many open files"
        );

        // Shown until accepting has worked for a whole pause.
        server.until("retried", |s| s.starts() == 3).await;
        assert!(!server.problem.lock().is_empty());
        server
            .until("cleared", |s| s.problem.lock().is_empty())
            .await;
        assert_eq!(server.starts(), 3);
        assert!(!server.task.is_finished(), "the server goes on");
        server.task.abort();
    }

    #[tokio::test]
    async fn retries_of_a_failing_accept_are_paused() {
        let failures = (0..1000).map(|_| std::io::Error::other("full")).collect();
        let server = Accepting::start(failures);

        tokio::time::sleep(PAUSE * 5).await;

        assert!((2..=6).contains(&server.starts()), "{}", server.starts());
        server.task.abort();
    }

    #[tokio::test]
    async fn client_gone_before_it_was_accepted_is_no_problem_of_the_server() {
        use std::io::ErrorKind::{ConnectionAborted, ConnectionRefused, ConnectionReset};

        let gone = [ConnectionAborted, ConnectionReset, ConnectionRefused];
        let server = Accepting::start(gone.map(Into::into).into());

        server.until("retried", |s| s.starts() == 4).await;

        assert_eq!(*server.problem.lock(), "");
        assert!(!server.task.is_finished(), "the server goes on");
        server.task.abort();
    }

    #[tokio::test(flavor = "multi_thread", worker_threads = 2)]
    async fn rebind_same_port_succeeds_after_stop() {
        // Bind an ephemeral port, learn its number, drop it, then rebind via the helper.
        let probe = TcpListener::bind("127.0.0.1:0").await.unwrap();
        let addr = probe.local_addr().unwrap();
        drop(probe);
        let listener = bind_with_retry(addr, addr.port(), 20).await.unwrap();
        assert_eq!(listener.local_addr().unwrap().port(), addr.port());
    }

    #[test]
    fn internal_memory_reachable_only_via_explicit_map() {
        use crate::plc::modbus_map::{
            MappingType, ModbusMapEntry, ModbusMapSnapshot, WriteProtectMode,
        };

        let memory = PlcMemory::new().into_arc();
        memory.set_memory_bit(3, true).unwrap();
        memory.set_memory_word(2, 9).unwrap();

        // Explicit Direct rules expose M/MR (enterprise matrix).
        let map = ModbusMap::new();
        map.set_all(ModbusMapSnapshot {
            identity_fallback: false,
            write_protect_mode: WriteProtectMode::Strict,
            entries: vec![
                ModbusMapEntry {
                    id: "m".into(),
                    enabled: true,
                    mapping_type: MappingType::Direct,
                    symbol_name: String::new(),
                    plc_area: MemArea::MemoryBit,
                    plc_start: 3,
                    plc_bit_offset: 0,
                    modbus_table: ModbusTable::Coil,
                    modbus_start: 0,
                    length: 1,
                    is_write_protected: false,
                    comment: String::new(),
                },
                ModbusMapEntry {
                    id: "r".into(),
                    enabled: true,
                    mapping_type: MappingType::Direct,
                    symbol_name: String::new(),
                    plc_area: MemArea::MemoryWord,
                    plc_start: 2,
                    plc_bit_offset: 0,
                    modbus_table: ModbusTable::Holding,
                    modbus_start: 0,
                    length: 1,
                    is_write_protected: false,
                    comment: String::new(),
                },
            ],
        })
        .unwrap();

        assert!(read_bit_mapped(&memory, &map, ModbusTable::Coil, 0).unwrap());
        assert_eq!(
            read_reg_mapped(&memory, &map, ModbusTable::Holding, 0).unwrap(),
            9
        );
        memory.set_allow_modbus_write(true);
        handle_request(&memory, &map, Request::WriteSingleCoil(0, false)).unwrap();
        assert!(!memory.get_memory_bit(3).unwrap());
        handle_request(&memory, &map, Request::WriteSingleRegister(0, 5)).unwrap();
        assert_eq!(memory.get_memory_word(2).unwrap(), 5);

        // Identity fallback never invents M/MR exposure.
        map.set_all(ModbusMapSnapshot {
            identity_fallback: true,
            write_protect_mode: WriteProtectMode::Strict,
            entries: vec![],
        })
        .unwrap();
        // Coil 0 → Q0 identity, not M0.
        memory.set_coil(0, true).unwrap();
        memory.set_memory_bit(0, false).unwrap();
        assert!(read_bit_mapped(&memory, &map, ModbusTable::Coil, 0).unwrap());
        assert!(!memory.get_memory_bit(0).unwrap());
    }

    #[test]
    fn bit_to_register_packs_and_unpacks_memory_bits() {
        use crate::plc::modbus_map::{
            MappingType, ModbusMapEntry, ModbusMapSnapshot, WriteProtectMode,
        };

        let memory = PlcMemory::new().into_arc();
        for i in 0..16u16 {
            memory.set_memory_bit(i, i % 2 == 0).unwrap();
        }
        let map = ModbusMap::new();
        map.set_all(ModbusMapSnapshot {
            identity_fallback: false,
            write_protect_mode: WriteProtectMode::Strict,
            entries: vec![ModbusMapEntry {
                id: "b2r".into(),
                enabled: true,
                mapping_type: MappingType::BitToRegister,
                symbol_name: String::new(),
                plc_area: MemArea::MemoryBit,
                plc_start: 0,
                plc_bit_offset: 0,
                modbus_table: ModbusTable::Holding,
                modbus_start: 100,
                length: 1,
                is_write_protected: false,
                comment: String::new(),
            }],
        })
        .unwrap();

        // Even indices set → bits 0,2,4,...,14 → 0x5555
        assert_eq!(
            read_reg_mapped(&memory, &map, ModbusTable::Holding, 100).unwrap(),
            0x5555
        );

        memory.set_allow_modbus_write(true);
        handle_request(&memory, &map, Request::WriteSingleRegister(100, 0x00FF)).unwrap();
        for i in 0..16u16 {
            assert_eq!(
                memory.get_memory_bit(i).unwrap(),
                i < 8,
                "bit M{i} after unpack"
            );
        }
    }

    #[test]
    fn register_to_bit_extracts_status_bits() {
        use crate::plc::modbus_map::{
            MappingType, ModbusMapEntry, ModbusMapSnapshot, WriteProtectMode,
        };

        let memory = PlcMemory::new().into_arc();
        memory.set_holding(10, 0b1000_0000_0000_0001).unwrap(); // bits 0 and 15
        let map = ModbusMap::new();
        map.set_all(ModbusMapSnapshot {
            identity_fallback: false,
            write_protect_mode: WriteProtectMode::Strict,
            entries: vec![ModbusMapEntry {
                id: "r2b".into(),
                enabled: true,
                mapping_type: MappingType::RegisterToBit,
                symbol_name: String::new(),
                plc_area: MemArea::Holding,
                plc_start: 10,
                plc_bit_offset: 0,
                modbus_table: ModbusTable::Coil,
                modbus_start: 101,
                length: 16,
                is_write_protected: true,
                comment: String::new(),
            }],
        })
        .unwrap();

        assert!(read_bit_mapped(&memory, &map, ModbusTable::Coil, 101).unwrap());
        assert!(!read_bit_mapped(&memory, &map, ModbusTable::Coil, 102).unwrap());
        assert!(read_bit_mapped(&memory, &map, ModbusTable::Coil, 116).unwrap());

        // Write protected + Strict → exception, R10 unchanged.
        memory.set_allow_modbus_write(true);
        assert_eq!(
            handle_request(&memory, &map, Request::WriteSingleCoil(101, false)).unwrap_err(),
            ExceptionCode::IllegalDataAddress
        );
        assert_eq!(memory.get_holding(10).unwrap(), 0b1000_0000_0000_0001);
    }

    #[test]
    fn write_protect_silent_drop_acks_without_mutation() {
        use crate::plc::modbus_map::{
            MappingType, ModbusMapEntry, ModbusMapSnapshot, WriteProtectMode,
        };

        let memory = PlcMemory::new().into_arc();
        memory.set_holding(500, 42).unwrap();
        let map = ModbusMap::new();
        map.set_all(ModbusMapSnapshot {
            identity_fallback: false,
            write_protect_mode: WriteProtectMode::SilentDrop,
            entries: vec![ModbusMapEntry {
                id: "wp".into(),
                enabled: true,
                mapping_type: MappingType::Direct,
                symbol_name: String::new(),
                plc_area: MemArea::Holding,
                plc_start: 500,
                plc_bit_offset: 0,
                modbus_table: ModbusTable::Holding,
                modbus_start: 500,
                length: 1,
                is_write_protected: true,
                comment: String::new(),
            }],
        })
        .unwrap();

        memory.set_allow_modbus_write(true);
        // Handler returns success but value stays 42.
        handle_request(&memory, &map, Request::WriteSingleRegister(500, 99)).unwrap();
        assert_eq!(memory.get_holding(500).unwrap(), 42);
    }

    #[test]
    fn write_protect_strict_returns_illegal_data_address() {
        use crate::plc::modbus_map::{
            MappingType, ModbusMapEntry, ModbusMapSnapshot, WriteProtectMode,
        };

        let memory = PlcMemory::new().into_arc();
        memory.set_holding(500, 42).unwrap();
        let map = ModbusMap::new();
        map.set_all(ModbusMapSnapshot {
            identity_fallback: false,
            write_protect_mode: WriteProtectMode::Strict,
            entries: vec![ModbusMapEntry {
                id: "wp".into(),
                enabled: true,
                mapping_type: MappingType::Direct,
                symbol_name: String::new(),
                plc_area: MemArea::Holding,
                plc_start: 500,
                plc_bit_offset: 0,
                modbus_table: ModbusTable::Holding,
                modbus_start: 500,
                length: 1,
                is_write_protected: true,
                comment: String::new(),
            }],
        })
        .unwrap();

        memory.set_allow_modbus_write(true);
        let err = handle_request(&memory, &map, Request::WriteSingleRegister(500, 99)).unwrap_err();
        assert_eq!(err, ExceptionCode::IllegalDataAddress);
        assert_eq!(memory.get_holding(500).unwrap(), 42);
    }

    #[test]
    fn write_requests_require_explicit_enable() {
        let memory = PlcMemory::new().into_arc();
        let map = ModbusMap::new();

        let err = handle_request(&memory, &map, Request::WriteSingleCoil(0, true)).unwrap_err();
        assert_eq!(err, ExceptionCode::ServerDeviceFailure);
        assert!(!memory.get_coil(0).unwrap());

        memory.set_allow_modbus_write(true);
        handle_request(&memory, &map, Request::WriteSingleCoil(0, true)).unwrap();
        assert!(memory.get_coil(0).unwrap());
    }

    #[test]
    fn reads_resolve_all_tables_via_identity_map() {
        let memory = PlcMemory::new().into_arc();
        let map = ModbusMap::new();
        memory.set_coil(5, true).unwrap();
        memory.set_discrete(6, true).unwrap();
        memory.set_holding(7, 0xABCD).unwrap();
        memory.set_input_reg(2, 0x0042).unwrap();

        match handle_request(&memory, &map, Request::ReadCoils(5, 1)).unwrap() {
            Response::ReadCoils(bits) => assert_eq!(bits, vec![true]),
            other => panic!("unexpected {other:?}"),
        }
        match handle_request(&memory, &map, Request::ReadDiscreteInputs(6, 1)).unwrap() {
            Response::ReadDiscreteInputs(bits) => assert_eq!(bits, vec![true]),
            other => panic!("unexpected {other:?}"),
        }
        match handle_request(&memory, &map, Request::ReadHoldingRegisters(7, 1)).unwrap() {
            Response::ReadHoldingRegisters(regs) => assert_eq!(regs, vec![0xABCD]),
            other => panic!("unexpected {other:?}"),
        }
        match handle_request(&memory, &map, Request::ReadInputRegisters(2, 1)).unwrap() {
            Response::ReadInputRegisters(regs) => assert_eq!(regs, vec![0x0042]),
            other => panic!("unexpected {other:?}"),
        }
    }

    #[test]
    fn quantity_limits_are_enforced() {
        let memory = PlcMemory::new().into_arc();
        let map = ModbusMap::new();

        // Zero quantity is illegal for every read.
        for req in [
            Request::ReadCoils(0, 0),
            Request::ReadDiscreteInputs(0, 0),
            Request::ReadHoldingRegisters(0, 0),
            Request::ReadInputRegisters(0, 0),
        ] {
            assert_eq!(
                handle_request(&memory, &map, req).unwrap_err(),
                ExceptionCode::IllegalDataValue
            );
        }

        // Over-limit quantities per Modbus spec (2000 bits / 125 regs).
        assert_eq!(
            handle_request(&memory, &map, Request::ReadCoils(0, 2001)).unwrap_err(),
            ExceptionCode::IllegalDataValue
        );
        assert_eq!(
            handle_request(&memory, &map, Request::ReadHoldingRegisters(0, 126)).unwrap_err(),
            ExceptionCode::IllegalDataValue
        );
    }

    #[test]
    fn unsupported_function_yields_illegal_function() {
        let memory = PlcMemory::new().into_arc();
        let map = ModbusMap::new();
        let err = handle_request(
            &memory,
            &map,
            Request::ReadWriteMultipleRegisters(0, 1, 0, std::borrow::Cow::Owned(vec![1])),
        )
        .unwrap_err();
        assert_eq!(err, ExceptionCode::IllegalFunction);
    }

    #[test]
    fn multiple_writes_require_enable_and_then_apply() {
        let memory = PlcMemory::new().into_arc();
        let map = ModbusMap::new();

        // Disabled: rejected, memory untouched.
        let err = handle_request(
            &memory,
            &map,
            Request::WriteMultipleRegisters(40, std::borrow::Cow::Owned(vec![11, 22, 33])),
        )
        .unwrap_err();
        assert_eq!(err, ExceptionCode::ServerDeviceFailure);
        assert_eq!(memory.get_holding(40).unwrap(), 0);

        // Enabled: applied.
        memory.set_allow_modbus_write(true);
        handle_request(
            &memory,
            &map,
            Request::WriteMultipleRegisters(40, std::borrow::Cow::Owned(vec![11, 22, 33])),
        )
        .unwrap();
        assert_eq!(memory.get_holding(40).unwrap(), 11);
        assert_eq!(memory.get_holding(41).unwrap(), 22);
        assert_eq!(memory.get_holding(42).unwrap(), 33);
    }

    /// Full network round-trip: real tokio-modbus client ↔ our TCP slave.
    #[tokio::test]
    async fn modbus_tcp_end_to_end_read_and_write_gate() {
        use tokio_modbus::client::tcp::connect;
        use tokio_modbus::client::{Reader, Writer};

        let memory = PlcMemory::new().into_arc();
        memory.set_holding(7, 4321).unwrap();
        memory.set_discrete(3, true).unwrap();
        let map = ModbusMap::new();

        // Ephemeral port avoids conflicts with the real service / other tests.
        let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
        let addr = listener.local_addr().unwrap();

        let service = PlcModbusService {
            memory: Arc::clone(&memory),
            map: Arc::clone(&map),
            write_log: WriteLog::new(Arc::clone(&memory), AuditTrail::new()),
        };
        let server = tokio::spawn(async move {
            let server = Server::new(listener);
            let on_connected = move |stream, socket_addr| {
                let service = service.clone();
                async move {
                    accept_tcp_connection(stream, socket_addr, move |_addr| {
                        Ok(Some(service.clone()))
                    })
                }
            };
            let _ = server.serve(&on_connected, |_err| {}).await;
        });

        let mut ctx = connect(addr).await.expect("client connect");

        // Reads resolve through the identity map.
        let regs = ctx
            .read_holding_registers(7, 1)
            .await
            .expect("io")
            .expect("modbus");
        assert_eq!(regs, vec![4321]);
        let bits = ctx
            .read_discrete_inputs(3, 1)
            .await
            .expect("io")
            .expect("modbus");
        assert_eq!(bits, vec![true]);

        // Write disabled by default → Modbus exception, memory unchanged.
        let rejected = ctx.write_single_register(7, 999).await.expect("io");
        assert!(rejected.is_err(), "write must be rejected while disabled");
        assert_eq!(memory.get_holding(7).unwrap(), 4321);

        // Enable → write now applies over the wire.
        memory.set_allow_modbus_write(true);
        ctx.write_single_register(7, 999)
            .await
            .expect("io")
            .expect("modbus");
        assert_eq!(memory.get_holding(7).unwrap(), 999);

        ctx.write_single_coil(2, true)
            .await
            .expect("io")
            .expect("modbus");
        assert!(memory.get_coil(2).unwrap());

        let _ = ctx.disconnect().await;
        server.abort();
    }

    // ─── All-or-nothing writes ───────────────────────────────────────────────

    use crate::plc::modbus_map::{
        MappingType, ModbusMapEntry, ModbusMapSnapshot, WriteProtectMode,
    };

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

    fn fc15(
        memory: &PlcMemory,
        map: &ModbusMap,
        addr: u16,
        values: &[bool],
    ) -> Result<Response, ExceptionCode> {
        let values = std::borrow::Cow::Owned(values.to_vec());
        handle_request(memory, map, Request::WriteMultipleCoils(addr, values))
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

    #[test]
    fn fc16_protected_register_rejects_whole_request() {
        let (memory, map) = writable(
            WriteProtectMode::Strict,
            vec![hr(0, 0, false), hr(1, 1, true), hr(2, 2, false)],
        );
        seed_holdings(&memory, &THREE);
        assert_eq!(
            fc16(&memory, &map, 0, &[1, 2, 3]).unwrap_err(),
            ExceptionCode::IllegalDataAddress
        );
        assert_holdings(&memory, &THREE);
    }

    #[test]
    fn fc16_unmapped_address_rejects_whole_request() {
        let (memory, map) = writable(
            WriteProtectMode::Strict,
            vec![hr(0, 0, false), hr(2, 2, false)],
        );
        seed_holdings(&memory, &THREE);
        assert_eq!(
            fc16(&memory, &map, 0, &[1, 2, 3]).unwrap_err(),
            ExceptionCode::IllegalDataAddress
        );
        assert_holdings(&memory, &THREE);
    }

    #[test]
    fn fc16_out_of_range_plc_index_rejects_whole_request() {
        let (memory, map) = writable(
            WriteProtectMode::Strict,
            vec![hr(0, 0, false), hr(1, 4096, false), hr(2, 2, false)],
        );
        seed_holdings(&memory, &THREE);
        assert_eq!(
            fc16(&memory, &map, 0, &[1, 2, 3]).unwrap_err(),
            ExceptionCode::IllegalDataAddress
        );
        assert_holdings(&memory, &THREE);
    }

    #[test]
    fn packed_register_past_end_of_memory_changes_no_bit() {
        let (memory, map) = writable(
            WriteProtectMode::Strict,
            vec![
                hr(0, 0, false),
                rule(
                    MappingType::BitToRegister,
                    MemArea::MemoryBit,
                    4090,
                    ModbusTable::Holding,
                    1,
                    false,
                ),
            ],
        );
        seed_holdings(&memory, &[(0, 10)]);
        let seeded = |i: u16| i.is_multiple_of(2);
        for i in 4090..4096u16 {
            memory.set_memory_bit(i, seeded(i)).unwrap();
        }
        let unchanged = || {
            assert_holdings(&memory, &[(0, 10)]);
            for i in 4090..4096u16 {
                assert_eq!(memory.get_memory_bit(i).unwrap(), seeded(i), "M{i}");
            }
        };

        assert_eq!(
            fc16(&memory, &map, 0, &[1, 0xFFFF]).unwrap_err(),
            ExceptionCode::IllegalDataAddress
        );
        unchanged();
        assert_eq!(
            handle_request(&memory, &map, Request::WriteSingleRegister(1, 0xFFFF)).unwrap_err(),
            ExceptionCode::IllegalDataAddress
        );
        unchanged();
    }

    #[test]
    fn fc16_address_overflow_rejects_whole_request() {
        let (memory, map) = writable(WriteProtectMode::Strict, vec![hr(65535, 0, false)]);
        seed_holdings(&memory, &[(0, 10)]);
        assert_eq!(
            fc16(&memory, &map, 65535, &[1, 2]).unwrap_err(),
            ExceptionCode::IllegalDataAddress
        );
        assert_holdings(&memory, &[(0, 10)]);
    }

    #[test]
    fn fc16_silent_drop_skips_only_the_protected_register() {
        let (memory, map) = writable(
            WriteProtectMode::SilentDrop,
            vec![hr(0, 0, false), hr(1, 1, true), hr(2, 2, false)],
        );
        seed_holdings(&memory, &THREE);
        fc16(&memory, &map, 0, &[1, 2, 3]).unwrap();
        assert_holdings(&memory, &[(0, 1), (1, 11), (2, 3)]);
    }

    #[test]
    fn fc16_silent_drop_still_rejects_unmapped_address() {
        let (memory, map) = writable(
            WriteProtectMode::SilentDrop,
            vec![hr(0, 0, false), hr(2, 2, false)],
        );
        seed_holdings(&memory, &THREE);
        assert_eq!(
            fc16(&memory, &map, 0, &[1, 2, 3]).unwrap_err(),
            ExceptionCode::IllegalDataAddress
        );
        assert_holdings(&memory, &THREE);
    }

    #[test]
    fn fc15_requires_enable_and_then_applies() {
        let memory = PlcMemory::new().into_arc();
        let map = ModbusMap::new();
        assert_eq!(
            fc15(&memory, &map, 0, &[true, true]).unwrap_err(),
            ExceptionCode::ServerDeviceFailure
        );
        assert!(!memory.get_coil(0).unwrap());
        assert!(!memory.get_coil(1).unwrap());

        memory.set_allow_modbus_write(true);
        fc15(&memory, &map, 0, &[true, true]).unwrap();
        assert!(memory.get_coil(0).unwrap());
        assert!(memory.get_coil(1).unwrap());
    }

    /// FC15 with all-true values must fail and leave every listed coil false.
    fn assert_fc15_rejected(entries: Vec<ModbusMapEntry>, start: u16, qty: usize, coils: &[u16]) {
        let (memory, map) = writable(WriteProtectMode::Strict, entries);
        assert_eq!(
            fc15(&memory, &map, start, &vec![true; qty]).unwrap_err(),
            ExceptionCode::IllegalDataAddress
        );
        for &q in coils {
            assert!(!memory.get_coil(q).unwrap(), "Q{q}");
        }
    }

    #[test]
    fn fc15_protected_coil_rejects_whole_request() {
        assert_fc15_rejected(
            vec![coil(0, 0, false), coil(1, 1, true), coil(2, 2, false)],
            0,
            3,
            &[0, 1, 2],
        );
    }

    #[test]
    fn fc15_unmapped_coil_rejects_whole_request() {
        assert_fc15_rejected(vec![coil(0, 0, false), coil(2, 2, false)], 0, 3, &[0, 2]);
    }

    #[test]
    fn fc15_out_of_range_plc_index_rejects_whole_request() {
        assert_fc15_rejected(
            vec![coil(0, 0, false), coil(1, 4096, false), coil(2, 2, false)],
            0,
            3,
            &[0, 2],
        );
    }

    #[test]
    fn fc15_address_overflow_rejects_whole_request() {
        assert_fc15_rejected(vec![coil(65535, 0, false)], 65535, 2, &[0]);
    }

    #[test]
    fn fc15_applies_across_direct_and_register_to_bit_rules() {
        let (memory, map) = writable(
            WriteProtectMode::Strict,
            vec![
                coil(0, 0, false),
                rule(
                    MappingType::RegisterToBit,
                    MemArea::Holding,
                    10,
                    ModbusTable::Coil,
                    1,
                    false,
                ),
            ],
        );
        seed_holdings(&memory, &[(10, 0b1000)]);
        fc15(&memory, &map, 0, &[true, true, false, true]).unwrap();
        assert!(memory.get_coil(0).unwrap());
        assert_holdings(&memory, &[(10, 0b1101)]);
    }

    // ─── Outputs across STOP and FAULT, with the real engine ───

    /// Engine events that nobody listens to.
    struct Silent;

    impl ScanEvents for Silent {
        fn scan_tick(&self, _tick: &ScanTickEvent) {}
        fn memory(&self, _snapshot: &MemorySnapshot) {}
        fn fault(&self, _tick: &ScanTickEvent) {}
    }

    fn wait_until(ready: impl Fn() -> bool) {
        let end = Instant::now() + Duration::from_secs(5);
        while !ready() {
            assert!(Instant::now() < end, "condition not reached");
            std::thread::yield_now();
        }
    }

    /// Engine in RUN on `memory`: Q0 is always powered, and setting I0 divides
    /// R0 by R1 = 0.
    fn running_engine(memory: &Arc<PlcMemory>) -> Arc<PlcEngine> {
        let rung = |id: &str, elements| Rung {
            id: id.into(),
            comment: String::new(),
            enabled: true,
            or_branches: vec![],
            elements,
        };
        let program = LadderProgram {
            name: "outputs".into(),
            version: "1".into(),
            description: String::new(),
            metadata: Default::default(),
            rungs: vec![
                rung(
                    "coil",
                    vec![LadderElement::Coil {
                        id: "q0".into(),
                        address: Address::coil(0),
                    }],
                ),
                rung(
                    "division",
                    vec![
                        LadderElement::ContactNo {
                            id: "gate".into(),
                            address: Address::discrete(0),
                        },
                        LadderElement::Math {
                            id: "div".into(),
                            op: MathOp::Div,
                            a: Address::holding(0),
                            b: Address::holding(1),
                            dest: Address::holding(2),
                        },
                    ],
                ),
            ],
        };
        let engine = PlcEngine::new(Arc::clone(memory));
        engine.load_program(compile(program).unwrap());
        engine.start(Silent).unwrap();
        wait_until(|| memory.scan_count() > 0);
        engine
    }

    fn read_q0(memory: &PlcMemory, map: &ModbusMap) -> Vec<bool> {
        match handle_request(memory, map, Request::ReadCoils(0, 1)).unwrap() {
            Response::ReadCoils(bits) => bits,
            other => panic!("unexpected {other:?}"),
        }
    }

    fn force_q5(memory: &PlcMemory, map: &ModbusMap) -> Result<Response, ExceptionCode> {
        handle_request(memory, map, Request::WriteSingleCoil(5, true))
    }

    #[test]
    fn outputs_read_zero_after_stop_and_fault() {
        let memory = PlcMemory::new().into_arc();
        let map = ModbusMap::new();
        let engine = running_engine(&memory);
        assert_eq!(read_q0(&memory, &map), vec![true]);

        engine.stop();
        assert_eq!(read_q0(&memory, &map), vec![false]);
        wait_until(|| !engine.is_running());

        engine.start(Silent).unwrap();
        wait_until(|| memory.get_coil(0).unwrap());
        assert_eq!(read_q0(&memory, &map), vec![true]);
        memory.set_discrete(0, true).unwrap();
        wait_until(|| memory.run_state() == PlcRunState::Fault);
        assert_eq!(read_q0(&memory, &map), vec![false]);
        wait_until(|| !engine.is_running());
    }

    #[test]
    fn client_forces_output_after_stop_with_writable_map() {
        let memory = PlcMemory::new().into_arc();
        memory.set_allow_modbus_write(true);
        let map = ModbusMap::new();
        let engine = running_engine(&memory);
        engine.stop();

        force_q5(&memory, &map).unwrap();
        engine.stop();

        assert!(memory.get_coil(5).unwrap());
        wait_until(|| !engine.is_running());
        assert!(memory.get_coil(5).unwrap());
    }

    #[test]
    fn client_cannot_force_output_after_stop_without_permission() {
        let disabled = (PlcMemory::new().into_arc(), ModbusMap::new());
        for ((memory, map), refusal) in [
            (disabled, ExceptionCode::ServerDeviceFailure),
            (water_tank(), ExceptionCode::IllegalDataAddress),
        ] {
            let engine = running_engine(&memory);
            engine.stop();

            assert_eq!(force_q5(&memory, &map).unwrap_err(), refusal);
            assert!(!memory.get_coil(5).unwrap());
            wait_until(|| !engine.is_running());
        }
    }

    // ─── Water Tank contract: the shipped map, through the request handler ───

    const WATER_TANK_RW: [(u16, u16); 6] = [
        (104, 100),
        (105, 101),
        (106, 102),
        (108, 105),
        (109, 106),
        (110, 107),
    ];

    fn water_tank() -> (Arc<PlcMemory>, Arc<ModbusMap>) {
        let snap: ModbusMapSnapshot =
            serde_json::from_str(include_str!("../../../programs/water_tank_modbus_map.json"))
                .unwrap();
        let memory = PlcMemory::new().into_arc();
        memory.set_allow_modbus_write(true);
        let map = ModbusMap::new();
        map.set_all(snap).unwrap();
        (memory, map)
    }

    #[test]
    fn water_tank_fc06_reaches_only_the_six_rw_registers() {
        let (memory, map) = water_tank();
        let mut accepted = Vec::new();
        for addr in 0..=u16::MAX {
            match handle_request(&memory, &map, Request::WriteSingleRegister(addr, addr)) {
                Ok(_) => accepted.push(addr),
                Err(e) => assert_eq!(e, ExceptionCode::IllegalDataAddress, "HR{addr}"),
            }
        }
        assert_eq!(accepted, WATER_TANK_RW.map(|(addr, _)| addr));

        let image = memory.snapshot();
        for (index, value) in image.holding_registers.iter().enumerate() {
            let expected = WATER_TANK_RW
                .iter()
                .find(|(_, r)| usize::from(*r) == index)
                .map_or(0, |(addr, _)| *addr);
            assert_eq!(*value, expected, "R{index}");
        }
    }

    #[test]
    fn water_tank_fc05_writes_no_coil() {
        let (memory, map) = water_tank();
        let seeded = |q: u16| q.is_multiple_of(2);
        for q in 0..16u16 {
            memory.set_coil(q, seeded(q)).unwrap();
        }
        for addr in 0..=u16::MAX {
            assert_eq!(
                handle_request(&memory, &map, Request::WriteSingleCoil(addr, !seeded(addr)))
                    .unwrap_err(),
                ExceptionCode::IllegalDataAddress,
                "coil {addr}"
            );
        }
        for q in 0..16u16 {
            assert_eq!(memory.get_coil(q).unwrap(), seeded(q), "Q{q}");
        }
    }

    #[test]
    fn water_tank_fc16_cannot_span_a_read_only_register() {
        let (memory, map) = water_tank();
        seed_holdings(&memory, &[(100, 500)]);
        assert_eq!(
            fc16(&memory, &map, 104, &[1, 2, 3, 4, 5, 6, 7]).unwrap_err(),
            ExceptionCode::IllegalDataAddress
        );
        assert_holdings(&memory, &[(100, 500)]);

        fc16(&memory, &map, 104, &[1, 2, 3]).unwrap();
        fc16(&memory, &map, 108, &[5, 6, 7]).unwrap();
        assert_holdings(
            &memory,
            &[(100, 1), (101, 2), (102, 3), (105, 5), (106, 6), (107, 7)],
        );
    }

    #[test]
    fn water_tank_documented_reads_return_the_image() {
        let (memory, map) = water_tank();
        for bit in 0..16u16 {
            memory.set_discrete(bit, bit % 2 == 0).unwrap();
            memory.set_coil(bit, bit % 3 == 0).unwrap();
            memory.set_memory_bit(bit, bit < 4).unwrap();
            memory.set_memory_bit(16 + bit, bit >= 12).unwrap();
        }
        // HR104…121 in order.
        let process: [u16; 18] = [
            100, 101, 102, 103, 105, 106, 107, 112, 113, 114, 120, 121, 122, 123, 124, 125, 126,
            127,
        ];
        for r in process {
            memory.set_holding(r, 1000 + r).unwrap();
        }
        for i in 0..8u16 {
            memory.set_input_reg(i, 200 + i).unwrap();
        }

        let mut holdings = vec![0x5555, 0x9249, 0x000F, 0xF000];
        holdings.extend(process.map(|r| 1000 + r));
        match handle_request(&memory, &map, Request::ReadHoldingRegisters(100, 22)).unwrap() {
            Response::ReadHoldingRegisters(regs) => assert_eq!(regs, holdings),
            other => panic!("unexpected {other:?}"),
        }
        match handle_request(&memory, &map, Request::ReadCoils(0, 16)).unwrap() {
            Response::ReadCoils(bits) => {
                assert_eq!(bits, (0..16).map(|b| b % 3 == 0).collect::<Vec<_>>())
            }
            other => panic!("unexpected {other:?}"),
        }
        match handle_request(&memory, &map, Request::ReadDiscreteInputs(0, 16)).unwrap() {
            Response::ReadDiscreteInputs(bits) => {
                assert_eq!(bits, (0..16).map(|b| b % 2 == 0).collect::<Vec<_>>())
            }
            other => panic!("unexpected {other:?}"),
        }
        match handle_request(&memory, &map, Request::ReadInputRegisters(0, 8)).unwrap() {
            Response::ReadInputRegisters(regs) => {
                assert_eq!(regs, (200..208).collect::<Vec<u16>>())
            }
            other => panic!("unexpected {other:?}"),
        }
    }

    #[test]
    fn water_tank_reads_outside_the_map_are_rejected() {
        let (memory, map) = water_tank();
        for req in [
            Request::ReadHoldingRegisters(122, 1),
            Request::ReadHoldingRegisters(2048, 1),
            Request::ReadHoldingRegisters(100, 23),
            Request::ReadCoils(16, 1),
            Request::ReadDiscreteInputs(16, 1),
            Request::ReadInputRegisters(8, 1),
        ] {
            let summary = describe_request(&req);
            assert_eq!(
                handle_request(&memory, &map, req).unwrap_err(),
                ExceptionCode::IllegalDataAddress,
                "{summary}"
            );
        }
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

    /// A controller listening on a free port, with SCADA writes enabled.
    fn running_server() -> (Arc<ModbusController>, Arc<PlcMemory>, u16) {
        let (controller, memory, port, _audit) = running_server_with_audit();
        (controller, memory, port)
    }

    /// `running_server` together with the audit trail of the server.
    fn running_server_with_audit() -> (Arc<ModbusController>, Arc<PlcMemory>, u16, Arc<AuditTrail>)
    {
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

    #[test]
    fn stop_disconnects_every_client() {
        let (controller, memory, port) = running_server();
        let mut clients = [connect(port).unwrap(), connect(port).unwrap()];
        for (client, value) in clients.iter_mut().zip([1, 2]) {
            write_r0(client, value).unwrap();
        }

        let status = controller.stop();

        assert!(!status.running);
        assert!(!status.enabled);
        for client in &mut clients {
            assert_disconnected(client);
            assert!(write_r0(client, 9).is_err());
        }
        assert_eq!(memory.get_holding(0).unwrap(), 2);
        assert!(connect(port).is_err(), "port still open");
    }

    #[test]
    fn port_change_disconnects_clients_and_serves_the_new_port() {
        let (controller, memory, port) = running_server();
        let mut old = connect(port).unwrap();
        write_r0(&mut old, 1).unwrap();

        let new_port = free_port();
        controller.set_port(new_port).unwrap();

        assert_disconnected(&mut old);
        assert!(write_r0(&mut old, 9).is_err());
        assert_eq!(memory.get_holding(0).unwrap(), 1);
        assert!(connect(port).is_err(), "old port still open");
        let mut new = connect(new_port).unwrap();
        write_r0(&mut new, 3).unwrap();
        assert_eq!(memory.get_holding(0).unwrap(), 3);
        controller.stop();
    }

    #[test]
    fn running_server_reports_its_problem_in_the_status() {
        let (controller, _memory, _port) = running_server();
        // A real accept failure needs a process without free descriptors, so this
        // only checks that the server writes to what `status` reads.
        assert_eq!(Arc::strong_count(&controller.last_error), 2);

        *controller.last_error.lock() = "cannot accept new connections".into();
        let status = controller.status();
        assert!(status.running);
        assert_eq!(status.last_error, "cannot accept new connections");

        assert_eq!(controller.stop().last_error, "");
        assert_eq!(Arc::strong_count(&controller.last_error), 1);
    }

    #[test]
    fn start_on_a_busy_port_returns_the_error() {
        let holder = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
        let port = holder.local_addr().unwrap().port();
        let controller = ModbusController::new(
            PlcMemory::new().into_arc(),
            ModbusMap::new(),
            AuditTrail::new(),
        );
        controller.set_port(port).unwrap();

        let begun = std::time::Instant::now();
        let err = controller.start().unwrap_err();

        assert!(begun.elapsed() < std::time::Duration::from_secs(1));
        assert!(err.contains(&port.to_string()), "{err}");
        let status = controller.status();
        assert!(!status.running);
        assert!(!status.enabled);
        assert_eq!(status.last_error, err);

        drop(holder);
        controller.set_port(port).unwrap();
        let status = controller.status();
        assert!(!status.running, "set_port must not start the server");
        assert_eq!(status.last_error, "");
        controller.start().unwrap();
        assert!(controller.status().running);
        controller.stop();
    }

    #[test]
    fn port_change_to_a_busy_port_returns_the_error_and_stays_stopped() {
        let (controller, _memory, port) = running_server();
        let mut client = connect(port).unwrap();
        write_r0(&mut client, 1).unwrap();
        let holder = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
        let busy = holder.local_addr().unwrap().port();

        let err = controller.set_port(busy).unwrap_err();

        assert!(err.contains(&busy.to_string()), "{err}");
        let status = controller.status();
        assert!(!status.running);
        assert!(!status.enabled);
        assert_eq!(status.port, busy);
        assert_eq!(status.last_error, err);
        assert_disconnected(&mut client);
        assert!(connect(port).is_err(), "old port still open");
    }

    #[test]
    fn restart_waits_until_its_own_port_is_released() {
        let (controller, _memory, port) = running_server();
        controller.stop();
        // Stands in for Windows, which can keep a closed listener's port busy.
        let holder = std::net::TcpListener::bind((DEFAULT_MODBUS_BIND, port)).unwrap();
        let release = std::thread::spawn(move || {
            std::thread::sleep(std::time::Duration::from_millis(500));
            drop(holder);
        });

        controller.start().unwrap();

        assert!(controller.status().running);
        release.join().unwrap();
        controller.stop();
    }

    // Inside a runtime, because the Tauri commands call the controller from one.
    #[tokio::test]
    async fn restart_on_the_same_port_serves_again() {
        let (controller, memory, port) = running_server();
        for round in 1..=5 {
            let mut client = connect(port).unwrap();
            write_r0(&mut client, round).unwrap();
            controller.stop();
            controller.start().unwrap();
        }

        controller.set_port(port).unwrap();

        let mut client = connect(port).unwrap();
        write_r0(&mut client, 6).unwrap();
        assert_eq!(memory.get_holding(0).unwrap(), 6);
        controller.stop();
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
    pub(crate) fn transact(
        stream: &mut std::net::TcpStream,
        pdu: &[u8],
    ) -> std::io::Result<Vec<u8>> {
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

    #[test]
    fn first_write_is_recorded_with_its_target() {
        let (controller, _memory, port, audit) = running_server_with_audit();

        write_r0(&mut connect(port).unwrap(), 7).unwrap();

        assert_eq!(
            entries(&audit),
            [from_client("MODBUS_WRITE", "FC06 addr=0 R0=7")]
        );
        controller.stop();
    }

    #[test]
    fn writes_over_new_connections_share_one_series() {
        let (controller, _memory, port, audit) = running_server_with_audit();

        for value in 1..=5 {
            write_r0(&mut connect(port).unwrap(), value).unwrap();
        }
        controller.stop();

        assert_eq!(
            entries(&audit),
            [
                from_client("MODBUS_WRITE", "FC06 addr=0 R0=1"),
                from_client("MODBUS_WRITE_COUNT", "requests=4"),
            ]
        );
    }

    #[test]
    fn reads_leave_no_entry() {
        let (controller, _memory, port, audit) = running_server_with_audit();
        let mut client = connect(port).unwrap();

        // FC01 to FC04, one value from address 0.
        for function in 1..=4 {
            let reply = transact(&mut client, &[function, 0, 0, 0, 1]).unwrap();
            assert_eq!(reply[0], function, "{reply:?}");
        }
        controller.stop();

        assert_eq!(entries(&audit), []);
    }

    #[test]
    fn empty_accepted_write_leaves_no_entry() {
        let (controller, _memory, port, audit) = running_server_with_audit();
        let mut client = connect(port).unwrap();

        // FC15 and FC16 from address 0 with quantity 0 and no data bytes.
        for function in [0x0F, 0x10] {
            let reply = transact(&mut client, &[function, 0, 0, 0, 0, 0]).unwrap();
            assert_eq!(reply, [function, 0, 0, 0, 0]);
        }
        assert_eq!(entries(&audit), []);

        // They started no series either.
        write_r0(&mut client, 5).unwrap();
        controller.stop();
        assert_eq!(
            entries(&audit),
            [from_client("MODBUS_WRITE", "FC06 addr=0 R0=5")]
        );
    }

    fn refusal(detail: &str) -> (String, String, String) {
        from_client("MODBUS_WRITE_REFUSED", detail)
    }

    fn refusal_count(detail: &str) -> (String, String, String) {
        from_client("MODBUS_WRITE_REFUSED_COUNT", detail)
    }

    /// The write path of the service without a socket: `answer_request` behind
    /// a write log of its own.
    struct Audited {
        memory: Arc<PlcMemory>,
        map: Arc<ModbusMap>,
        audit: Arc<AuditTrail>,
        log: Arc<WriteLog>,
    }

    impl Audited {
        fn new((memory, map): (Arc<PlcMemory>, Arc<ModbusMap>)) -> Self {
            let audit = AuditTrail::new();
            let log = WriteLog::new(Arc::clone(&memory), Arc::clone(&audit));
            Self {
                memory,
                map,
                audit,
                log,
            }
        }

        fn send(&self, request: Request<'static>) -> Result<Response, ExceptionCode> {
            self.log
                .handle(|| answer_request(&self.memory, &self.map, request))
        }

        fn fc16(&self, addr: u16, values: &[u16]) -> Result<Response, ExceptionCode> {
            let values = std::borrow::Cow::Owned(values.to_vec());
            self.send(Request::WriteMultipleRegisters(addr, values))
        }
    }

    #[test]
    fn each_refusal_is_recorded_once_over_new_connections() {
        let (controller, memory, port, audit) = running_server_with_audit();
        controller
            .map()
            .set_all(ModbusMapSnapshot {
                entries: vec![hr(0, 0, false), hr(1, 1, true)],
                identity_fallback: false,
                write_protect_mode: WriteProtectMode::Strict,
            })
            .unwrap();
        seed_holdings(&memory, &THREE);

        // (writes enabled, PDU, exception code)
        let attempts: [(bool, &[u8], u8); 4] = [
            (false, &[0x06, 0, 0, 0, 99], 4),
            (true, &[0x06, 0, 1, 0, 99], 2),
            (true, &[0x06, 0, 2, 0, 99], 2),
            (true, &[0x16, 0, 0, 0xFF, 0xFF, 0, 0], 1),
        ];
        for (enabled, pdu, code) in attempts {
            memory.set_allow_modbus_write(enabled);
            for _ in 0..3 {
                let reply = transact(&mut connect(port).unwrap(), pdu).unwrap();
                assert_eq!(reply, [pdu[0] | 0x80, code], "{pdu:?}");
            }
        }
        controller.stop();

        assert_holdings(&memory, &THREE);
        assert_eq!(
            entries(&audit),
            [
                refusal("reason=write_disabled FC06 addr=0 qty=1"),
                refusal("reason=protected FC06 addr=1 qty=1"),
                refusal("reason=unmapped FC06 addr=2 qty=1"),
                refusal("reason=unsupported FC22 addr=0 qty=1"),
                refusal_count("reason=write_disabled requests=2"),
                refusal_count("reason=protected requests=2"),
                refusal_count("reason=unmapped requests=2"),
                refusal_count("reason=unsupported requests=2"),
            ]
        );
    }

    /// One request to a server of its own: it must get exception `code`, change
    /// nothing and leave the one entry with `detail`.
    fn assert_refusal(write_enabled: bool, pdu: &[u8], code: u8, detail: &str) {
        let (controller, memory, port, audit) = running_server_with_audit();
        memory.set_allow_modbus_write(write_enabled);
        let image = serde_json::to_value(memory.snapshot()).unwrap();

        let reply = transact(&mut connect(port).unwrap(), pdu).unwrap();
        controller.stop();

        assert_eq!(reply, [pdu[0] | 0x80, code], "{detail}");
        assert_eq!(serde_json::to_value(memory.snapshot()).unwrap(), image);
        assert_eq!(entries(&audit), [refusal(detail)]);
    }

    #[test]
    fn all_write_functions_are_counted_as_refusals() {
        // FC05, FC06, FC15 and FC16, the last two also with quantity 0.
        let gated: [(&[u8], &str); 6] = [
            (&[0x05, 0, 0, 0xFF, 0], "FC05 addr=0 qty=1"),
            (&[0x06, 0, 0, 0, 7], "FC06 addr=0 qty=1"),
            (&[0x0F, 0, 0, 0, 2, 1, 0b11], "FC15 addr=0 qty=2"),
            (&[0x10, 0, 0, 0, 2, 4, 0, 1, 0, 2], "FC16 addr=0 qty=2"),
            (&[0x0F, 0, 0, 0, 0, 0], "FC15 addr=0 qty=0"),
            (&[0x10, 0, 0, 0, 0, 0], "FC16 addr=0 qty=0"),
        ];
        for (pdu, request) in gated {
            let detail = format!("reason=write_disabled {request}");
            assert_refusal(false, pdu, 4, &detail);
        }

        let unsupported: [(&[u8], &str); 3] = [
            // FC21: one record of one register, 9 bytes after the count.
            (&[0x15, 9, 6, 0, 4, 0, 7, 0, 1, 0x06, 0xAF], "FC21"),
            // FC22: mask write of register 4.
            (&[0x16, 0, 4, 0, 0xF2, 0, 0x25], "FC22 addr=4 qty=1"),
            // FC23: read 2 registers from 3, write 2 from 14.
            (
                &[0x17, 0, 3, 0, 2, 0, 14, 0, 2, 4, 0, 1, 0, 2],
                "FC23 addr=14 qty=2",
            ),
        ];
        for (pdu, request) in unsupported {
            let detail = format!("reason=unsupported {request}");
            assert_refusal(false, pdu, 1, &detail);
            assert_refusal(true, pdu, 1, &detail);
        }
    }

    #[test]
    fn address_outside_memory_or_past_the_end_is_unmapped() {
        // A rule that leads outside the PLC memory, and one at the last address.
        let audited = Audited::new(writable(
            WriteProtectMode::Strict,
            vec![hr(0, 4096, false), hr(65535, 0, false)],
        ));

        assert_eq!(
            audited
                .send(Request::WriteSingleRegister(0, 1))
                .unwrap_err(),
            ExceptionCode::IllegalDataAddress
        );
        assert_eq!(
            audited.fc16(65535, &[1, 2]).unwrap_err(),
            ExceptionCode::IllegalDataAddress
        );
        audited.log.flush();

        assert_eq!(
            entries(&audited.audit),
            [
                refusal("reason=unmapped FC06 addr=0 qty=1"),
                refusal_count("reason=unmapped requests=1"),
            ]
        );
    }

    #[test]
    fn silent_drop_counts_dropped_values() {
        let audited = Audited::new(writable(
            WriteProtectMode::SilentDrop,
            vec![hr(104, 103, true), hr(105, 104, true)],
        ));

        // Acknowledged, although nothing is written.
        audited.fc16(104, &[1, 2]).unwrap();
        audited.fc16(104, &[3, 4]).unwrap();
        audited.send(Request::WriteSingleRegister(104, 5)).unwrap();
        audited.log.flush();

        assert_holdings(&audited.memory, &[(103, 0), (104, 0)]);
        assert_eq!(
            entries(&audited.audit),
            [
                refusal("reason=silent_drop FC16 addr=104 qty=2 values=2 R103 R104"),
                refusal_count("reason=silent_drop values=3"),
            ]
        );
    }

    #[test]
    fn partly_dropped_write_leaves_a_trace_in_both_counts() {
        let audited = Audited::new(writable(
            WriteProtectMode::SilentDrop,
            vec![hr(0, 0, false), hr(1, 1, true), hr(2, 2, false)],
        ));
        seed_holdings(&audited.memory, &THREE);

        audited.fc16(0, &[1, 2, 3]).unwrap();
        audited.log.flush();

        assert_holdings(&audited.memory, &[(0, 1), (1, 11), (2, 3)]);
        assert_eq!(
            entries(&audited.audit),
            [
                from_client("MODBUS_WRITE", "FC16 addr=0 qty=3 written=2 R0=1 R2=3"),
                refusal("reason=silent_drop FC16 addr=0 qty=3 values=1 R1"),
            ]
        );
    }

    #[test]
    fn partly_dropped_write_that_is_refused_counts_once() {
        // Address 1 is protected and dropped, address 2 has no rule.
        let audited = Audited::new(writable(
            WriteProtectMode::SilentDrop,
            vec![hr(0, 0, false), hr(1, 1, true)],
        ));
        seed_holdings(&audited.memory, &THREE);

        assert_eq!(
            audited.fc16(0, &[1, 2, 3]).unwrap_err(),
            ExceptionCode::IllegalDataAddress
        );
        audited.log.flush();

        assert_holdings(&audited.memory, &THREE);
        assert_eq!(
            entries(&audited.audit),
            [refusal("reason=unmapped FC16 addr=0 qty=3")]
        );
    }

    #[test]
    fn diagnostics_leave_no_entry() {
        let (controller, _memory, port, audit) = running_server_with_audit();
        let mut client = connect(port).unwrap();

        // FC08 diagnostics, FC17 report server id and a function nobody knows.
        for pdu in [&[0x08, 0, 0, 0x12, 0x34][..], &[0x11], &[0x41, 0]] {
            let reply = transact(&mut client, pdu).unwrap();
            assert_eq!(reply, [pdu[0] | 0x80, 1], "{pdu:?}");
        }
        controller.stop();

        assert_eq!(entries(&audit), []);
    }

    #[test]
    fn count_is_recorded_while_the_server_runs() {
        let memory = PlcMemory::new().into_arc();
        memory.set_allow_modbus_write(true);
        let audit = AuditTrail::new();
        let log = WriteLog::with_period(
            Arc::clone(&memory),
            Arc::clone(&audit),
            Duration::from_millis(500),
        );
        let controller = ModbusController::with_write_log(memory, ModbusMap::new(), log);
        let port = free_port();
        controller.set_port(port).unwrap();
        controller.start().unwrap();
        let mut client = connect(port).unwrap();
        write_r0(&mut client, 1).unwrap();
        write_r0(&mut client, 2).unwrap();

        // No further write and no stop: only the clock of the server is left.
        let limit = Instant::now() + Duration::from_secs(5);
        while entries(&audit).len() < 2 && Instant::now() < limit {
            std::thread::sleep(Duration::from_millis(20));
        }

        assert_eq!(
            entries(&audit),
            [
                from_client("MODBUS_WRITE", "FC06 addr=0 R0=1"),
                from_client("MODBUS_WRITE_COUNT", "requests=1"),
            ]
        );
        assert!(controller.status().running);
        controller.stop();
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

    #[test]
    fn gate_change_and_writes_keep_their_order() {
        let (controller, _memory, port, audit) = running_server_with_audit();
        assert_gate_order(
            port,
            &audit,
            "GATE",
            |allow| {
                controller.set_write_enabled(allow, || {
                    audit.record("operator", "GATE", allow.to_string(), "hash");
                });
            },
            || {
                controller.stop();
            },
        );
    }

    /// Connects and sends a write of R0 while the entry of a start is still being
    /// made. The port is open, but nobody answers yet.
    fn write_too_early(port: u16, audit: &AuditTrail) -> std::net::TcpStream {
        use std::io::{ErrorKind, Read, Write};

        let entries_before = entries(audit).len();
        let mut client = connect(port).unwrap();
        client
            .write_all(&[0, 1, 0, 0, 0, 6, 1, 6, 0, 0, 0, 7])
            .unwrap();
        client
            .set_read_timeout(Some(Duration::from_millis(200)))
            .unwrap();
        let refused = client.read(&mut [0u8; 12]).expect_err("served too early");
        assert!(
            matches!(refused.kind(), ErrorKind::WouldBlock | ErrorKind::TimedOut),
            "{refused:?}"
        );
        assert_eq!(entries(audit).len(), entries_before);
        client
            .set_read_timeout(Some(Duration::from_secs(2)))
            .unwrap();
        client
    }

    #[test]
    fn no_client_is_served_before_the_start_or_port_change_is_recorded() {
        use std::io::Read;

        let (controller, _memory, port, audit) = running_server_with_audit();
        controller.stop();
        let mut early = None;
        let mut reply = [0u8; 12];

        controller
            .start_and_record(|started| {
                assert_eq!(started, port);
                early = Some(write_too_early(port, &audit));
                audit.record("operator", "START", "", "hash");
            })
            .unwrap();
        early.take().unwrap().read_exact(&mut reply).unwrap();

        let new_port = free_port();
        controller
            .set_port_and_record(new_port, || {
                early = Some(write_too_early(new_port, &audit));
                audit.record("operator", "PORT", "", "hash");
            })
            .unwrap();
        early.take().unwrap().read_exact(&mut reply).unwrap();
        controller.stop();

        let actions: Vec<_> = entries(&audit).into_iter().map(|e| e.1).collect();
        assert_eq!(actions, ["START", "MODBUS_WRITE", "PORT", "MODBUS_WRITE"]);
    }

    #[test]
    fn shut_down_records_the_count() {
        let (controller, _memory, port, audit) = running_server_with_audit();
        let mut client = connect(port).unwrap();
        for value in 1..=3 {
            write_r0(&mut client, value).unwrap();
        }

        controller.shut_down();

        assert_eq!(
            entries(&audit),
            [
                from_client("MODBUS_WRITE", "FC06 addr=0 R0=1"),
                from_client("MODBUS_WRITE_COUNT", "requests=2"),
            ]
        );
        assert!(!controller.status().running);
        assert_disconnected(&mut client);
        assert!(connect(port).is_err(), "port still open");
    }

    #[test]
    fn shut_down_does_not_wait_for_a_port_change() {
        let (controller, _memory, port, audit) = running_server_with_audit();
        let mut client = connect(port).unwrap();
        for value in 1..=3 {
            write_r0(&mut client, value).unwrap();
        }
        // Stands in for `set_port`, which holds the lifecycle while it waits
        // for a port.
        let (locked, is_locked) = std::sync::mpsc::channel();
        let (release, released) = std::sync::mpsc::channel::<()>();
        let holder = {
            let controller = Arc::clone(&controller);
            std::thread::spawn(move || {
                let _lifecycle = controller.lifecycle.lock();
                locked.send(()).unwrap();
                let _ = released.recv_timeout(Duration::from_secs(5));
            })
        };
        is_locked.recv().unwrap();

        let begun = Instant::now();
        controller.shut_down();

        assert!(begun.elapsed() < Duration::from_secs(2));
        assert_eq!(
            entries(&audit),
            [
                from_client("MODBUS_WRITE", "FC06 addr=0 R0=1"),
                from_client("MODBUS_WRITE_COUNT", "requests=2"),
            ]
        );
        release.send(()).unwrap();
        holder.join().unwrap();
        controller.stop();
    }
}
