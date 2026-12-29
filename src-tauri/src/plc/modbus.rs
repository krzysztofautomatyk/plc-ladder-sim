//! =============================================================================
//! Modbus TCP Slave with start/stop, configurable port, and address map.
//! =============================================================================

mod controller;
mod mapping;
mod requests;
mod server;

pub use controller::*;
use mapping::*;
use requests::*;
use server::*;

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
use tokio::sync::{oneshot, Semaphore};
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

/// Clients served at the same time. A real S7-1500 has 32 to 128 connections.
const MOST_CLIENTS: usize = 32;

/// How long a client may send nothing before its connection is closed.
const IDLE_LIMIT: Duration = Duration::from_secs(15 * 60);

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

#[cfg(test)]
pub(crate) mod tests;
