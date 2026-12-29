//! What a request may do: checks, refusals, writes and their record.

use super::*;

/// Most coils in one FC15 and registers in one FC16 (Modbus specification 1.1b3).
const MOST_COILS: usize = 1968;
const MOST_REGISTERS: usize = 123;

/// What an accepted write request did.
struct Applied {
    pub(super) written: Vec<Write>,
    /// Write-protected targets that Silent drop left out.
    dropped: Vec<Target>,
}

/// A refused write request: the reason for the audit trail and the exception for
/// the client. Two reasons share `IllegalDataAddress`, so the reason is set
/// where the request is refused.
#[derive(Debug)]
struct Refused {
    pub(super) reason: Kind,
    pub(super) exception: ExceptionCode,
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

/// Modbus address of the value at `offset` in a request; the table ends at 65535.
fn address_at(start: u16, offset: usize) -> Result<u16, ExceptionCode> {
    u16::try_from(offset)
        .ok()
        .and_then(|offset| start.checked_add(offset))
        .ok_or(ExceptionCode::IllegalDataAddress)
}

/// Write `values` to consecutive coils from `start` (FC05/15).
///
/// A rejected request changes nothing: every address is resolved and checked
/// before the first write, and no scan runs between two writes (see
/// `answer_request`). In Silent drop mode, write-protected targets are skipped.
/// Returns what was written and skipped.
fn write_coils(
    memory: &PlcMemory,
    map: &ModbusMap,
    start: u16,
    values: &[bool],
) -> Result<Applied, Refused> {
    let mut plan = Vec::with_capacity(values.len());
    let mut dropped = Vec::new();
    for (offset, &value) in values.iter().enumerate() {
        let addr = address_at(start, offset)?;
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
        let addr = address_at(start, offset)?;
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
pub(super) fn describe_request(req: &Request<'static>) -> String {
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
pub(super) fn is_write_request(req: &Request<'static>) -> bool {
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

/// Refuses a write of no value, or of more than the protocol allows in a frame.
fn check_quantity(quantity: usize, most: usize) -> Result<(), Refused> {
    if (1..=most).contains(&quantity) {
        return Ok(());
    }
    Err(Refused {
        reason: Kind::Quantity,
        exception: ExceptionCode::IllegalDataValue,
    })
}

/// Answers one request as a whole: with one map, and between two scans. A value
/// over two registers is therefore never half old and half new, for the client
/// and for the program alike. A real PLC does the same at its cycle control point.
pub(super) fn answer_request(memory: &PlcMemory, map: &ModbusMap, req: Request<'static>) -> Answer {
    let map = &map.frozen();
    let _between_scans = memory.scan_gate.lock();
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
            let result = check_quantity(values.len(), MOST_COILS)
                .and_then(|()| write_coils(memory, map, addr, &values));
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
            let result = check_quantity(values.len(), MOST_REGISTERS)
                .and_then(|()| write_holdings(memory, map, addr, &values));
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
pub(super) fn handle_request(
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
                    address_at(addr, i.into())?,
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
                    address_at(addr, i.into())?,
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
                    address_at(addr, i.into())?,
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
                    address_at(addr, i.into())?,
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
