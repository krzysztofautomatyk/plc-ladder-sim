//! The thread of the server: listening, accepting and serving.

use super::*;

/// Bind the listener, retrying briefly on `AddrInUse` (WSAEADDRINUSE on Windows).
///
/// On Windows a port held by a just-closed listener stays unbindable for ~1–3 s and
/// `SO_REUSEADDR` is intentionally not used (it would allow socket hijacking), so a
/// stop→start / port-change cycle can otherwise fail to rebind. Retrying with a short
/// backoff makes the restart deterministic without weakening socket security.
pub(super) async fn bind_with_retry(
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
pub(super) async fn keep_accepting<F>(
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
pub(super) async fn run_server(
    listener: TcpListener,
    memory: Arc<PlcMemory>,
    map: Arc<ModbusMap>,
    write_log: Arc<WriteLog>,
    problem: Arc<Mutex<String>>,
    shutdown: oneshot::Receiver<()>,
) {
    let server = Server::new(listener);
    let clock_log = Arc::clone(&write_log);
    let seats = Arc::new(Semaphore::new(MOST_CLIENTS));
    let on_connected = move |stream, socket_addr| {
        let seat = Arc::clone(&seats).try_acquire_owned();
        let mem = Arc::clone(&memory);
        let map = Arc::clone(&map);
        let write_log = Arc::clone(&write_log);
        async move {
            // Dropping the stream closes it; the clients that are in go on.
            let Ok(seat) = seat else {
                warn!(target: "modbus", %socket_addr, MOST_CLIENTS, "too many clients, refused");
                return Ok(None);
            };
            debug!(target: "modbus", %socket_addr, "client connected");
            let service = PlcModbusService {
                memory: mem,
                map,
                write_log,
            };
            let accepted =
                accept_tcp_connection(stream, socket_addr, move |_addr| Ok(Some(service.clone())))?;
            Ok(accepted
                .map(|(service, stream)| (service, FrameGuard::seated(stream, seat, IDLE_LIMIT))))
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
pub(super) struct ServerThread {
    pub(super) shutdown: oneshot::Sender<()>,
    pub(super) thread: std::thread::JoinHandle<()>,
}
impl ServerThread {
    /// Start a server and wait until it listens on `port`, or report why it does not.
    ///
    /// `on_listening` runs once the port is open and before the first client is
    /// served; clients that connect meanwhile wait.
    pub(super) fn spawn(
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
    pub(super) fn stop(self) {
        // Fails only if the server thread has panicked.
        let _ = self.shutdown.send(());
        if self.thread.join().is_err() {
            error!(target: "modbus", "Modbus server thread panicked");
        }
    }
}
