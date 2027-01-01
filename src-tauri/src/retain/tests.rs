//! Files of retained memory: good, damaged, foreign, missing.

use super::*;

fn project(layout: &str, holding: &str) -> String {
    let retain = format!(r#"{{"layout":"{layout}","holding":{holding},"memory_word":[[5,1]]}}"#);
    serde_json::json!({
        "id": "prj_test",
        "programs": [{"kind": "main", "program": {"metadata": {"retain": retain}}}],
    })
    .to_string()
}

struct Folder(PathBuf);

impl Folder {
    fn new() -> Self {
        let folder = std::env::temp_dir().join(format!("plc-retain-{}", uuid::Uuid::new_v4()));
        std::fs::create_dir_all(&folder).unwrap();
        Self(folder)
    }
    fn file(&self) -> PathBuf {
        self.0.join("retained.json")
    }
}

impl Drop for Folder {
    fn drop(&mut self) {
        let _ = storage::remove_folder(&self.0);
    }
}

fn memory(r40: u16) -> Arc<PlcMemory> {
    let memory = PlcMemory::new().into_arc();
    memory.set_holding(40, r40).unwrap();
    memory.set_holding(42, 1).unwrap();
    memory.set_memory_word(5, 77).unwrap();
    memory
}

#[test]
fn a_new_run_goes_on_with_the_values_of_the_last_one() {
    let (folder, text) = (Folder::new(), project("a", "[[40,2]]"));
    let (first, retention) = (memory(1234), Retention::default());
    assert!(retention.begin(&text, &folder.file(), &first).is_err());
    // Nothing has run yet, so there is nothing to keep.
    retention.end(true);
    assert!(!folder.file().exists());
    let _ = retention.begin(&text, &folder.file(), &first);
    first.increment_scan(1);
    retention.end(true);

    let second = memory(0);
    second.set_memory_word(5, 0).unwrap();
    second.set_holding(42, 9).unwrap();
    let said = retention.begin(&text, &folder.file(), &second).unwrap();
    assert!(said.starts_with("3 registers"), "{said}");
    assert_eq!(second.get_holding(40).unwrap(), 1234);
    assert_eq!(second.get_memory_word(5).unwrap(), 77);
    assert_eq!(second.get_holding(42).unwrap(), 9, "not one of the kept");
    retention.end(true);
}

#[test]
fn a_file_that_is_not_ours_changes_nothing() {
    let (folder, text) = (Folder::new(), project("a", "[[40,2]]"));
    let plan = Plan::of(&text).unwrap().unwrap();
    let (_, good) = plan.image(&memory(1234)).unwrap();
    let foreign = Plan::of(&project("b", "[[40,2]]")).unwrap().unwrap();
    let longer = Plan::of(&project("a", "[[40,3]]")).unwrap().unwrap();
    for wrong in [
        String::new(),
        "{}".into(),
        good[..good.len() / 2].into(),
        good.replace("1234", "1235"),
        foreign.image(&memory(1)).unwrap().1,
        longer.image(&memory(1)).unwrap().1,
    ] {
        std::fs::write(folder.file(), &wrong).unwrap();
        let now = memory(600);
        let retention = Retention::default();
        let said = retention.begin(&text, &folder.file(), &now);
        assert!(said.is_err(), "{wrong}");
        assert_eq!(now.get_holding(40).unwrap(), 600);
        // The next save puts a good file there.
        now.increment_scan(1);
        retention.end(true);
        let kept = std::fs::read_to_string(folder.file()).unwrap();
        assert_eq!(plan.put(&kept, &memory(0)), Ok(3));
    }
}

#[test]
fn the_copy_before_helps_when_the_file_is_damaged() {
    let (folder, text) = (Folder::new(), project("a", "[[40,2]]"));
    let plan = Plan::of(&text).unwrap().unwrap();
    for value in [100, 200] {
        let (_, text) = plan.image(&memory(value)).unwrap();
        storage::replace(&folder.file(), text.as_bytes(), true).unwrap();
    }
    std::fs::write(folder.file(), "half a fi").unwrap();
    let now = memory(0);
    assert!(plan.restore(&folder.file(), &now).is_ok());
    assert_eq!(now.get_holding(40).unwrap(), 100);
}

#[test]
fn another_program_and_a_cleared_memory_are_not_saved() {
    let (folder, text) = (Folder::new(), project("a", "[[40,2]]"));
    let (now, retention) = (memory(1234), Retention::default());
    now.set_program_meta("one".into(), "1".into());
    let _ = retention.begin(&text, &folder.file(), &now);
    now.increment_scan(1);
    let keeper = retention.0.lock().clone().unwrap();
    keeper.save();
    let before = std::fs::read_to_string(folder.file()).unwrap();
    now.reset_process_image();
    keeper.save();
    now.increment_scan(1);
    now.increment_scan(1);
    now.set_program_meta("two".into(), "1".into());
    keeper.save();
    retention.end(true);
    assert_eq!(std::fs::read_to_string(folder.file()).unwrap(), before);
}

#[test]
fn a_project_says_what_it_keeps() {
    assert_eq!(Plan::of(r#"{"programs":[{"kind":"main"}]}"#), Ok(None));
    assert!(Plan::of("x").is_err());
    for wrong in ["[[2047,2]]", "[[4096,1]]", "[[65535,65535]]", "[[1,-1]]"] {
        assert!(Plan::of(&project("a", wrong)).is_err(), "{wrong}");
    }
}
