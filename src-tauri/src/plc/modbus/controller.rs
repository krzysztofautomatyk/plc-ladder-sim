//! Starting, stopping and moving the server from the window.

use super::*;

/// What `start`, `stop` and `set_port` change together, under one lock.
#[derive(Default)]
pub(super) struct Lifecycle {
    pub(super) server: Option<ServerThread>,
    /// The port that was listening last, the only one worth retrying.
    last_port: Option<u16>,
}

/// Controllable Modbus TCP server (enable/disable, port change).
///
/// `start`, `stop` and `set_port` return only when the port is bound or closed,
/// so they block (up to about 4 s) and must not run on the UI thread.
/// `status` never waits for them.
pub struct ModbusController {
    pub(super) memory: Arc<PlcMemory>,
    pub(super) map: Arc<ModbusMap>,
    pub(super) port: AtomicU16,
    pub(super) enabled: AtomicBool,
    /// Written only by the server thread.
    pub(super) running: Arc<AtomicBool>,
    /// Why the last start failed or the running server cannot accept clients.
    pub(super) last_error: Arc<Mutex<String>>,
    pub(super) lifecycle: Mutex<Lifecycle>,
    pub(super) write_log: Arc<WriteLog>,
}
impl ModbusController {
    pub fn new(memory: Arc<PlcMemory>, map: Arc<ModbusMap>, audit: Arc<AuditTrail>) -> Arc<Self> {
        let write_log = WriteLog::new(Arc::clone(&memory), audit);
        Self::with_write_log(memory, map, write_log)
    }

    pub(super) fn with_write_log(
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
    pub fn set_write_enabled(&self, allow: bool, record: impl FnOnce()) -> Result<(), String> {
        if allow {
            crate::policy::allow(|p| p.modbus_writes)?;
        }
        self.write_log
            .end_series(|| self.memory.set_allow_modbus_write(allow), record);
        Ok(())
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
        crate::policy::allow(|p| p.modbus)?;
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
