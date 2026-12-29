//! The project that the application brings along.

use super::*;
use crate::s7::example::packing_line;
use crate::s7::plant::Plant;
use crate::s7::scene::{check, verify, Hmi};

fn seconds(cpu: &mut Cpu, plant: &mut Plant, n: i64) {
    for _ in 0..n * 100 {
        assert!(cpu.scan(), "{:?}", cpu.events);
        plant.step(cpu);
    }
}

#[test]
fn the_packing_line_packs_the_order_and_stops() {
    for language in ["pl", "en"] {
        let (mirror, texts) = packing_line(language).unwrap();
        assert!(!texts.plant.contains('\u{1}') && !texts.hmi.contains('\u{1}'));
        let program = build(&mirror, &mirror.cpus[0]);
        assert_eq!(program.notes, vec![], "everything is understood");
        let plan = verify(&texts).unwrap().unwrap();
        let hmi = Hmi::read(&serde_json::from_str(&texts.hmi).unwrap()).unwrap();
        assert_eq!(check(&hmi, &plan, &program), vec![]);

        let mut cpu = Cpu::new(Arc::new(program), 1_700_000_000_000_000_000, 0);
        let mut plant = Plant::new(plan, &cpu.program);
        assert_eq!(plant.problems, vec![]);
        plant.begin(&mut cpu);
        seconds(&mut cpu, &mut plant, 1);
        assert_eq!(get(&cpu, "\"Lamp_Run\""), "FALSE", "nobody has started it");
        plant.launch(&cpu);
        seconds(&mut cpu, &mut plant, 6);
        assert_eq!(get(&cpu, "\"Lamp_Run\""), "TRUE");
        set(&mut cpu, "\"Stop_NC\"", "0");
        seconds(&mut cpu, &mut plant, 1);
        assert_eq!(get(&cpu, "\"Lamp_Run\""), "FALSE", "Stop stops it");
        set(&mut cpu, "\"Stop_NC\"", "1");
        plant.launch(&cpu);
        seconds(&mut cpu, &mut plant, 90);
        assert_eq!(get(&cpu, "\"Line\".packed"), "5");
        assert_eq!(get(&cpu, "\"Lamp_Done\""), "TRUE");
        assert_eq!(get(&cpu, "\"Lamp_Run\""), "FALSE", "the order is done");
        assert_eq!(get(&cpu, "\"Drive_Speed\""), "0");
        set(&mut cpu, "\"Reset\"", "1");
        seconds(&mut cpu, &mut plant, 1);
        assert_eq!(get(&cpu, "\"Line\".progress"), "0.0");
    }
}
