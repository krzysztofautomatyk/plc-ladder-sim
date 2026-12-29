//! Frames, connections and accepting on a real socket.

use super::*;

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
pub(super) fn frame(pdu: &[u8]) -> Vec<u8> {
    let [hi, lo] = u16::try_from(pdu.len() + 1).unwrap().to_be_bytes();
    [&[0, 1, 0, 0, hi, lo, 1], pdu].concat()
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
        (&[0x0F, 0, 0, 0, 0, 0], &[0x8F, 4], &[0x8F, 3]),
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
    pub(super) fn start(failures: Vec<std::io::Error>) -> Self {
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

#[tokio::test]
async fn one_client_too_many_is_refused_until_another_leaves() {
    use tokio::io::{AsyncReadExt, AsyncWriteExt};

    let (addr, _memory, _log, _audit, _stop) = counted_server(false).await;
    let request = frame(&[3, 0, 0, 0, 1]);
    let mut clients = Vec::new();
    for _ in 0..MOST_CLIENTS {
        let mut client = open(addr).await;
        client.write_all(&request).await.unwrap();
        let mut reply = [0; 11];
        client.read_exact(&mut reply).await.unwrap();
        clients.push(client);
    }
    let answered = |mut client: tokio::net::TcpStream| {
        let request = request.clone();
        async move {
            let _ = client.write_all(&request).await;
            client.read_exact(&mut [0; 11]).await.is_ok()
        }
    };
    assert!(!answered(open(addr).await).await, "no place is left");
    clients.pop();
    for _ in 0..100 {
        if answered(open(addr).await).await {
            return;
        }
        tokio::time::sleep(Duration::from_millis(10)).await;
    }
    panic!("the place of the client that left was not free again");
}
