//! Tests of `memory`.

use super::*;

#[test]
fn coil_roundtrip() {
    let m = PlcMemory::new();
    m.set_coil(10, true).unwrap();
    assert!(m.get_coil(10).unwrap());
    assert!(!m.get_coil(11).unwrap());
}

#[test]
fn clear_coils_resets_only_outputs() {
    let m = PlcMemory::new();
    let last = (COIL_COUNT - 1) as u16;
    m.set_coil(0, true).unwrap();
    m.set_coil(last, true).unwrap();
    m.set_discrete(1, true).unwrap();
    m.set_memory_bit(2, true).unwrap();
    m.set_holding(3, 33).unwrap();
    m.set_memory_word(4, 44).unwrap();
    m.set_input_reg(10, 55).unwrap();

    m.clear_coils();

    assert!(m.snapshot().coils.iter().all(|c| !c));
    assert!(m.get_discrete(1).unwrap());
    assert!(m.get_memory_bit(2).unwrap());
    assert_eq!(m.get_holding(3).unwrap(), 33);
    assert_eq!(m.get_memory_word(4).unwrap(), 44);
    assert_eq!(m.get_input_reg(10).unwrap(), 55);
}

#[test]
fn timer_image_appears_in_ui_snapshot() {
    let m = PlcMemory::new();
    m.set_timer_image(3, 450, true).unwrap();
    let snap = m.snapshot_ui();
    assert_eq!(snap.timer_et[3], 450);
    assert!(snap.timer_q[3]);
    // Holding bank mirror for MOVE TV3 → R…
    assert_eq!(m.get_holding(TIMER_HR_BASE + 6).unwrap(), 450);
    assert_eq!(m.get_holding(TIMER_HR_BASE + 7).unwrap(), 1);
}

#[test]
fn counter_image_appears_in_ui_snapshot() {
    let m = PlcMemory::new();
    m.set_counter_image(2, 7, false).unwrap();
    let snap = m.snapshot_ui();
    assert_eq!(snap.counter_cv[2], 7);
    assert!(!snap.counter_q[2]);
    assert_eq!(m.get_holding(COUNTER_HR_BASE + 4).unwrap(), 7);
}

#[test]
fn the_window_sees_all_that_a_project_has_allocated() {
    let m = PlcMemory::new();
    m.set_holding(899, 7).unwrap();
    assert_eq!(m.snapshot_ui().holding_registers.len(), COMPACT_WORD_COUNT);
    m.show_allocated(1024, 1024);
    let image = m.snapshot_ui();
    assert_eq!(image.holding_registers[899], 7);
    assert_eq!((image.memory_words.len(), image.coils.len()), (1024, 1024));
    m.show_allocated(0, 10);
    let image = m.snapshot_ui();
    assert_eq!(image.holding_registers.len(), COMPACT_WORD_COUNT);
    assert_eq!(image.memory_bits.len(), COMPACT_BIT_COUNT);
}

#[test]
fn holding_bounds() {
    let m = PlcMemory::new();
    assert!(m.get_holding(HOLDING_REGISTER_COUNT as u16).is_err());
}

#[test]
fn cycle_clamped() {
    let m = PlcMemory::new();
    m.set_cycle_ms(1);
    assert_eq!(m.cycle_ms(), 5);
    m.set_cycle_ms(500);
    assert_eq!(m.cycle_ms(), 100);
}

#[test]
fn snapshot_is_coherent_across_areas() {
    let m = PlcMemory::new();
    m.set_coil(1, true).unwrap();
    m.set_discrete(2, true).unwrap();
    m.set_holding(3, 0xBEEF).unwrap();
    m.set_input_reg(4, 0x1234).unwrap();

    let snap = m.snapshot();
    assert_eq!(snap.coils.len(), COIL_COUNT);
    assert_eq!(snap.discrete_inputs.len(), DISCRETE_INPUT_COUNT);
    assert_eq!(snap.holding_registers.len(), HOLDING_REGISTER_COUNT);
    assert_eq!(snap.input_registers.len(), INPUT_REGISTER_COUNT);
    assert!(snap.coils[1]);
    assert!(snap.discrete_inputs[2]);
    assert_eq!(snap.holding_registers[3], 0xBEEF);
    assert_eq!(snap.input_registers[4], 0x1234);
}

#[test]
fn force_overrides_process_image_and_release_restores_it() {
    let m = PlcMemory::new();
    m.set_coil(5, false).unwrap();
    m.set_holding(20, 10).unwrap();
    m.set_discrete(1, false).unwrap();

    m.set_force(MemArea::Coil, 5, None, 1).unwrap();
    m.set_force(MemArea::Holding, 20, None, 123).unwrap();
    m.set_force(MemArea::Discrete, 1, None, 1).unwrap();
    assert!(m.get_coil(5).unwrap());
    assert_eq!(m.get_holding(20).unwrap(), 123);
    assert!(m.get_discrete(1).unwrap());
    assert_eq!(m.forces().len(), 3);
    let snap = m.snapshot();
    assert!(snap.coils[5]);
    assert_eq!(snap.holding_registers[20], 123);
    assert!(snap.discrete_inputs[1]);

    // A write during Force Mode updates the underlying value but stays hidden.
    m.set_holding(20, 55).unwrap();
    assert_eq!(m.get_holding(20).unwrap(), 123);
    assert!(m.release_force(MemArea::Coil, 5, None));
    assert!(m.release_force(MemArea::Holding, 20, None));
    assert!(!m.get_coil(5).unwrap());
    assert_eq!(m.get_holding(20).unwrap(), 55);
    assert_eq!(m.release_all_forces(), 1);
    assert!(m.forces().is_empty());
}

#[test]
fn bit_force_overlays_one_bit_and_invalid_force_changes_nothing() {
    let m = PlcMemory::new();
    m.set_holding(20, 0).unwrap();
    m.set_force(MemArea::Holding, 20, Some(3), 1).unwrap();
    assert_eq!(m.get_holding(20).unwrap(), 1 << 3);
    m.set_force(MemArea::Holding, 20, Some(3), 0).unwrap();
    assert_eq!(m.get_holding(20).unwrap(), 0);

    assert!(m.set_force(MemArea::Coil, 4096, None, 1).is_err());
    assert!(m.set_force(MemArea::Coil, 0, None, 2).is_err());
    assert!(m.set_force(MemArea::Holding, 0, Some(16), 1).is_err());
    assert!(m.set_force(MemArea::Holding, 0, Some(0), 2).is_err());
    assert_eq!(m.forces().len(), 1);
}

#[test]
fn a_bit_write_beside_a_forced_bit_leaves_the_force_out_of_the_memory() {
    let mem = PlcMemory::new();
    for area in [MemArea::Holding, MemArea::InputReg, MemArea::MemoryWord] {
        let word = |mem: &PlcMemory| match area {
            MemArea::Holding => mem.get_holding(10).unwrap(),
            MemArea::InputReg => mem.get_input_reg(10).unwrap(),
            _ => mem.get_memory_word(10).unwrap(),
        };
        mem.set_force(area, 10, Some(3), 1).unwrap();
        mem.set_word_bit(area, 10, 0, true).unwrap();
        assert_eq!(word(&mem), 0b1001, "{area:?}");
        mem.release_force(area, 10, Some(3));
        assert_eq!(word(&mem), 0b0001, "{area:?}");
        mem.set_word_bit(area, 10, 0, false).unwrap();
        assert_eq!(word(&mem), 0, "{area:?}");
    }
    assert!(mem
        .set_word_bit(MemArea::Holding, u16::MAX, 0, true)
        .is_err());
    assert!(mem.set_word_bit(MemArea::Coil, 0, 0, true).is_err());
}

#[test]
fn bits_of_one_word_written_from_two_sides_are_not_lost() {
    let mem = PlcMemory::new();
    std::thread::scope(|s| {
        for bit in [0u8, 7] {
            let mem = &mem;
            s.spawn(move || {
                for n in 0..2_001 {
                    mem.set_word_bit(MemArea::Holding, 5, bit, n % 2 == 0)
                        .unwrap();
                }
            });
        }
    });
    assert_eq!(mem.get_holding(5).unwrap(), 0b1000_0001);
}

#[test]
fn force_on_block_banks_overlays_timer_and_counter_images() {
    let m = PlcMemory::new();
    let timer_et = TIMER_HR_BASE + 2 * 3;
    let timer_q = timer_et + 1;
    let counter_cv = COUNTER_HR_BASE + 2 * 2;
    let counter_q = counter_cv + 1;

    m.set_force(MemArea::Holding, timer_et, None, 4321).unwrap();
    m.set_force(MemArea::Holding, timer_q, None, 1).unwrap();
    m.set_force(MemArea::Holding, counter_cv, None, 77).unwrap();
    m.set_force(MemArea::Holding, counter_q, None, 1).unwrap();

    let snap = m.snapshot();
    assert_eq!(snap.timer_et[3], 4321);
    assert!(snap.timer_q[3]);
    assert_eq!(snap.counter_cv[2], 77);
    assert!(snap.counter_q[2]);
    assert_eq!(snap.holding_registers[timer_et as usize], 4321);

    m.release_force(MemArea::Holding, timer_et, None);
    let snap = m.snapshot();
    assert_eq!(snap.timer_et[3], 0);
    assert!(snap.timer_q[3]);
}

#[test]
fn concurrent_writes_never_deadlock_snapshot() {
    use std::sync::atomic::{AtomicBool, Ordering};
    let m = PlcMemory::new().into_arc();
    let stop = Arc::new(AtomicBool::new(false));

    let mw = Arc::clone(&m);
    let sw = Arc::clone(&stop);
    let writer = std::thread::spawn(move || {
        let mut i: u16 = 0;
        while !sw.load(Ordering::Relaxed) {
            let _ = mw.set_coil(i % 64, i.is_multiple_of(2));
            let _ = mw.set_holding(i % 64, i);
            i = i.wrapping_add(1);
        }
    });

    // Many snapshots concurrent with writes must always complete.
    for _ in 0..2000 {
        let s = m.snapshot();
        assert_eq!(s.coils.len(), COIL_COUNT);
    }
    stop.store(true, Ordering::Relaxed);
    writer.join().unwrap();
}
