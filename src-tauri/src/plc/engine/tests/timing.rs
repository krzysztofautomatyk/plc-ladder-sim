//! Time of the timers and the period of the scan.

use super::*;

#[test]
fn timers_count_one_cycle_in_the_first_scan_and_then_the_clock() {
    let start = Instant::now();
    let mut clock = ScanClock::new(start);
    assert_eq!(clock.begin_scan(start, 10), 10);
    assert_eq!(clock.begin_scan(start + ms(16), 10), 16);
    assert_eq!(clock.begin_scan(start + ms(16), 10), 0);
    assert_eq!(clock.begin_scan(start + ms(21), 10), 5);
}

#[test]
fn timers_do_not_lose_fractions_of_a_millisecond() {
    let start = Instant::now();
    let mut clock = ScanClock::new(start);
    clock.begin_scan(start, 5);
    let counted: u32 = (1..=1000)
        .map(|scan| clock.begin_scan(start + Duration::from_micros(5_900) * scan, 5))
        .sum();
    assert_eq!(counted, 5_900);
}

#[test]
fn computer_sleep_does_not_finish_the_timers() {
    let start = Instant::now();
    let mut clock = ScanClock::new(start);
    clock.begin_scan(start, 10);
    let woken = start + Duration::from_secs(8 * 3600);
    assert_eq!(clock.begin_scan(woken, 10), 1000);
    assert_eq!(clock.begin_scan(woken + ms(10), 10), 10);
}

#[test]
fn late_wake_up_does_not_move_the_following_scans() {
    let start = Instant::now();
    let mut clock = ScanClock::new(start);
    assert_eq!(clock.until_next(start + ms(1), ms(10)), Some(ms(9)));
    // Woken up 3 ms late.
    assert_eq!(clock.until_next(start + ms(14), ms(10)), Some(ms(6)));
}

#[test]
fn missed_scans_are_not_made_up_for() {
    let start = Instant::now();
    let mut clock = ScanClock::new(start);
    assert_eq!(clock.until_next(start + ms(55), ms(10)), None);
    assert_eq!(clock.until_next(start + ms(56), ms(10)), Some(ms(9)));
}

/// Times of the scans of a run that starts from STOP, `count` of them.
fn scan_times(cycle_ms: u32, count: usize) -> Vec<Instant> {
    struct Times(Sender<Instant>);
    impl ScanEvents for Times {
        fn every_scan(&self) -> bool {
            true
        }
        fn scan_tick(&self, _tick: &ScanTickEvent) {
            let _ = self.0.send(Instant::now());
        }
        fn memory(&self, _snapshot: &MemorySnapshot) {}
        fn fault(&self, _tick: &ScanTickEvent) {}
    }

    let (_mem, eng) = coil_q0_engine();
    eng.memory.set_cycle_ms(cycle_ms);
    let (tx, rx) = channel();
    eng.start(Times(tx)).unwrap();
    let times = (0..count)
        .map(|_| rx.recv_timeout(WAIT).expect("scan"))
        .collect();
    eng.stop();
    wait_idle(&eng);
    times
}

/// Times between consecutive scans in ms, shortest first.
fn sorted_periods_ms(times: &[Instant]) -> Vec<f64> {
    let mut periods: Vec<f64> = times
        .windows(2)
        .map(|pair| (pair[1] - pair[0]).as_secs_f64() * 1000.0)
        .collect();
    periods.sort_by(f64::total_cmp);
    periods
}

/// The system timer of Windows ticks every 15.6 ms, which must not show in
/// the scan period.
#[test]
fn scan_period_matches_the_cycle() {
    let periods = sorted_periods_ms(&scan_times(10, 101));
    let median = periods[periods.len() / 2];
    assert!((9.0..12.0).contains(&median), "median period {median} ms");
}

/// Measurement, not a check:
/// `cargo test measure_scan_period -- --ignored --nocapture`
#[test]
#[ignore = "measurement, takes 40 s"]
fn measure_scan_period() {
    println!("cycle  scans/s  mean    p50     p95     p99     max [ms]");
    for cycle_ms in [5, 10, 20, 50] {
        let times = scan_times(cycle_ms, (10_000 / cycle_ms) as usize + 1);
        let periods = sorted_periods_ms(&times);
        let at = |share: f64| periods[((periods.len() - 1) as f64 * share) as usize];
        let mean = periods.iter().sum::<f64>() / periods.len() as f64;
        println!(
            "{cycle_ms:>5}  {:>7.1}  {mean:>6.2}  {:>6.2}  {:>6.2}  {:>6.2}  {:>6.2}",
            1000.0 / mean,
            at(0.5),
            at(0.95),
            at(0.99),
            at(1.0),
        );
    }
}

/// Every scan takes four times the cycle; the timers still keep their time.
#[test]
fn timers_follow_the_clock_when_scans_are_late() {
    struct Slow;
    impl ScanEvents for Slow {
        fn every_scan(&self) -> bool {
            true
        }
        fn scan_tick(&self, _tick: &ScanTickEvent) {
            std::thread::sleep(Duration::from_millis(20));
        }
        fn memory(&self, _snapshot: &MemorySnapshot) {}
        fn fault(&self, _tick: &ScanTickEvent) {}
    }

    const PRESET: Duration = Duration::from_millis(500);
    let preset_ms = PRESET.as_millis() as u32;
    let mem = PlcMemory::new().into_arc();
    let eng = PlcEngine::new(Arc::clone(&mem));
    let program = program_of(vec![
        vec![
            no("ton_in", 0),
            LadderElement::Ton {
                id: "ton".into(),
                preset_ms,
                timer_index: 0,
                done_address: Some(Address::coil(0)),
            },
        ],
        vec![
            no("rto_in", 0),
            LadderElement::Rto {
                id: "rto".into(),
                preset_ms,
                timer_index: 1,
                done_address: Some(Address::coil(1)),
                reset_address: None,
            },
        ],
        vec![
            LadderElement::ContactNc {
                id: "tof_in".into(),
                address: Address::discrete(0),
            },
            LadderElement::Tof {
                id: "tof".into(),
                preset_ms,
                timer_index: 2,
                done_address: Some(Address::coil(2)),
            },
        ],
    ]);
    mem.set_cycle_ms(5);
    eng.load_program(compile(program).unwrap());
    eng.start(Slow).unwrap();
    wait_until(|| mem.get_coil(2).unwrap());

    mem.set_discrete(0, true).unwrap();
    let started = Instant::now();
    let mut took = [None; 3];
    wait_until(|| {
        for (index, done) in [(0, true), (1, true), (2, false)] {
            if took[index].is_none() && mem.get_coil(index as u16).unwrap() == done {
                took[index] = Some(started.elapsed());
            }
        }
        took.iter().all(Option::is_some)
    });
    eng.stop();
    wait_idle(&eng);

    for (name, took) in ["TON", "RTO", "TOF"].iter().zip(took.iter().flatten()) {
        // One scan early, as a timer counts a whole scan when it starts.
        assert!(
            (PRESET.mul_f64(0.8)..PRESET * 2).contains(took),
            "{name} with preset {PRESET:?} took {took:?}"
        );
    }
}

/// Micro-benchmark of the deterministic scan loop without a clock thread.
/// Run: `cargo test --release --lib bench_scan_loop -- --ignored --nocapture`.
#[test]
#[ignore = "performance benchmark; run manually with --release --ignored --nocapture"]
fn bench_scan_loop() {
    let program = compile(demo_program()).unwrap();
    let mut run = OfflineRun::new(program);
    run.put(MemArea::Discrete, 0, 1);
    run.put(MemArea::Holding, 40, 100);
    run.put(MemArea::Holding, 41, 50);
    for _ in 0..5_000 {
        run.scan(20).unwrap();
    }
    let scans: u32 = 500_000;
    let start = Instant::now();
    for i in 0..scans {
        if i == scans / 2 {
            run.put(MemArea::Discrete, 1, 1);
        }
        run.scan(20).unwrap();
    }
    let elapsed = start.elapsed();
    let avg_ns = elapsed.as_nanos() as f64 / f64::from(scans);
    let per_sec = f64::from(scans) / elapsed.as_secs_f64();
    println!(
        "BENCH_SCAN scans={scans} total_ms={:.2} avg_ns={avg_ns:.1} scans_per_s={per_sec:.0}",
        elapsed.as_secs_f64() * 1000.0
    );
}

#[test]
fn the_window_hears_of_the_first_scan_and_then_at_most_every_45_ms() {
    let start = Instant::now();
    let mut pace = UiPace::default();
    let sent: Vec<u64> = (0..=200)
        .step_by(10)
        .filter(|ms| pace.due(start + Duration::from_millis(*ms)))
        .collect();
    assert_eq!(sent, [0, 50, 100, 150, 200]);

    let mut slow = UiPace::default();
    assert!((0..5).all(|n| slow.due(start + Duration::from_millis(n * 50))));
}

#[test]
fn a_fast_cycle_sends_few_pictures_but_always_the_last_one() {
    let mem = Arc::new(PlcMemory::new());
    mem.set_cycle_ms(5);
    let engine = PlcEngine::new(mem.clone());
    engine.load_program(compile(demo_program()).expect("demo compiles"));
    let (tx, rx) = channel();
    engine.start(Sink(tx)).expect("starts");
    let deadline = Instant::now() + WAIT;
    while mem.scan_count() < 60 && Instant::now() < deadline {
        std::thread::sleep(Duration::from_millis(1));
    }
    engine.stop();
    assert!(!engine.is_running());
    let scans = mem.scan_count();
    let ticks: Vec<ScanTickEvent> = rx
        .iter()
        .filter_map(|e| if let Ev::Tick(t) = e { Some(t) } else { None })
        .collect();
    assert!(scans >= 60);
    assert!(
        (ticks.len() as u64) < scans / 2,
        "{} pictures of {scans} scans",
        ticks.len()
    );
    let last = ticks.last().expect("a last picture");
    assert_eq!(last.run_state, PlcRunState::Stop);
    assert_eq!(last.scan_count, scans);
}
