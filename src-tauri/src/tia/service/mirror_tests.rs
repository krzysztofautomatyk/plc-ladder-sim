//! Tests of `service`.

use super::*;

#[test]
fn an_import_is_kept_and_found_again() {
    let folder = std::env::temp_dir().join(format!("plc-mirror-{}", uuid::Uuid::new_v4()));
    let service = TiaService::default();
    service.open(folder.clone());
    let mirror = Mirror {
        format: mirror::FORMAT,
        name: "Linia".into(),
        ..Mirror::default()
    };
    let kept = service.keep(mirror).unwrap();
    // As after a new start of the application.
    let again = TiaService::default();
    again.open(folder.clone());
    assert_eq!(again.mirror_index(&kept.id).unwrap().name, "Linia");
    for bad in ["", "../../secret", "00000000000000000000000000000000"] {
        assert_eq!(again.mirror_index(bad).unwrap_err().code, "NO_MIRROR");
    }
    std::fs::remove_dir_all(folder).unwrap();
}

/// One draft that cannot be taken stops the others as well.
#[test]
fn several_blocks_are_one_change() {
    let folder = std::env::temp_dir().join(format!("plc-blocks-{}", uuid::Uuid::new_v4()));
    let service = TiaService::default();
    service.open(folder.clone());
    let item = |id, name: &str, protected| Item {
        id,
        kind: "block".into(),
        name: name.into(),
        protected,
        ..Item::default()
    };
    let cpu = mirror::MirrorCpu {
        items: vec![item(1, "A", false), item(2, "B", false), item(3, "C", true)],
        ..mirror::MirrorCpu::default()
    };
    let project = Mirror {
        format: mirror::FORMAT,
        cpus: vec![cpu],
        ..Mirror::default()
    };
    let id = service.keep(project).unwrap().id;
    let draft = |id, name: &str| Draft {
        id: Some(id),
        name: name.into(),
        ..Draft::default()
    };
    assert!(service
        .edit_all(&id, vec![draft(1, "A"), draft(3, "C")])
        .is_err());
    assert!(!service.mirrored(&id).unwrap().item(1).unwrap().edited);
    assert!(service.edit_all(&id, vec![]).is_err());
    let (kept, items) = service
        .edit_all(&id, vec![draft(2, "B"), draft(1, "A")])
        .unwrap();
    assert_eq!(items, [2, 1]);
    let now = service.mirrored(&kept.id).unwrap();
    assert!([1, 2].iter().all(|i| now.item(*i).unwrap().edited));
    std::fs::remove_dir_all(folder).unwrap();
}

#[test]
fn alarms_of_a_workbook_stay_after_a_new_reading() {
    let folder = std::env::temp_dir().join(format!("plc-alarms-{}", uuid::Uuid::new_v4()));
    let service = TiaService::default();
    service.open(folder.clone());
    let panel = mirror::Panel {
        name: "HMI_1".into(),
        ..mirror::Panel::default()
    };
    let mirror = Mirror {
        format: mirror::FORMAT,
        panels: vec![panel],
        ..Mirror::default()
    };
    let id = service.keep(mirror.clone()).unwrap().id;
    let book = |heads: [&str; 4]| {
        let row = |cells: [&str; 4]| cells.map(String::from).to_vec();
        crate::xlsx::write(&[crate::xlsx::Sheet {
            name: "DiscreteAlarms".into(),
            rows: vec![row(heads), row(["1", "Brak oleju", "Alarmy", "3"])],
        }])
        .unwrap()
    };
    let good = book([
        "ID",
        "Alarm text [pl-PL], Alarm text",
        "Trigger tag",
        "Trigger bit",
    ]);
    let kept = service.add_alarms(&id, "HMI_1", &good).unwrap();
    let with = service.mirrored(&kept.id).unwrap();
    assert_eq!(with.panels[0].items[0].kind, "alarms");
    let mut fresh = mirror;
    keep_alarms(&with, &mut fresh);
    let body = fresh.panels[0].items[0].body.as_ref().unwrap();
    assert_eq!(body.tags[0].comment, "Brak oleju");
    // Another workbook is refused and changes nothing.
    let other = book(["A", "B", "C", "D"]);
    for bad in [other.as_slice(), b"text"] {
        let refused = service.add_alarms(&id, "HMI_1", bad).unwrap_err();
        assert_eq!(refused.code, "BAD_FILE");
    }
    std::fs::remove_dir_all(folder).unwrap();
}

#[test]
fn tables_of_the_tools_become_a_part_of_the_import() {
    let folder = std::env::temp_dir().join(format!("plc-tools-{}", uuid::Uuid::new_v4()));
    let out = folder.join("out");
    std::fs::create_dir_all(&out).unwrap();
    let service = TiaService::default();
    service.open(folder.clone());
    let mirror = Mirror {
        format: mirror::FORMAT,
        name: "Linia/1".into(),
        ..Mirror::default()
    };
    let sheet = crate::xlsx::Sheet {
        name: "Alarms".into(),
        rows: vec![vec!["ID".into(), "Empty".into()], vec!["1".into()]],
    };
    let book = crate::xlsx::write(&[sheet]).unwrap();
    std::fs::write(folder.join("alarms-0.xlsx"), book).unwrap();
    std::fs::write(folder.join("project.aml"), "aml").unwrap();
    std::fs::write(folder.join("secret.txt"), "x").unwrap();
    let sums = |value: &str| {
        json!({
            "tables": [{"key": "sums", "head": ["a", "b"], "rows": [["Main", value]]}],
            "files": [
                {"what": "alarms", "cpu": "PLC", "file": "alarms-0.xlsx"},
                {"what": "aml", "file": "../project.aml"},
            ],
            "notes": [{"what": "texts", "text": "no"}],
        })
    };
    let done = service
        .done(mirror, &sums("1"), &folder, Some(&out))
        .unwrap();
    assert_eq!((done.files.len(), done.notes.len()), (2, 1));
    // A name never leads out of the folder that the user has chosen.
    assert!(done
        .files
        .iter()
        .all(|f| f.parent() == Some(out.as_path()) && f.is_file()));
    let index = &done.kept.mirror;
    assert_eq!((index.tables[0].count, index.tables[0].rows.len()), (1, 0));
    assert_eq!(
        service.table(&done.kept.id, "alarms").unwrap().rows,
        [["1"]]
    );

    // The state of the acceptance stays while new ones come.
    let id = service.set_base(&done.kept.id, "sums").unwrap().id;
    let mirror = Mirror::clone(&service.mirrored(&id).unwrap());
    let done = service.done(mirror, &sums("2"), &folder, None).unwrap();
    assert!(done.files.is_empty());
    let table = service.table(&done.kept.id, "sums").unwrap();
    assert_eq!(table.rows, [["Main", "2"]]);
    assert_eq!(table.base.unwrap().rows, [["Main", "1"]]);
    assert!(service.table(&id, "nothing").is_err());
    assert!(service.set_base(&id, "nothing").is_err());
    std::fs::remove_dir_all(folder).unwrap();
}

#[test]
fn files_are_only_taken_into_an_open_project() {
    let service = TiaService::default();
    let origin = Origin {
        process_id: 0,
        version: 19,
        path: "C:/x.ap19".into(),
    };
    let refused = service.take(&origin, "aml", Path::new("C:/x.aml"), &|_| {});
    assert_eq!(refused.unwrap_err().code, "PROJECT_CLOSED");
}

#[test]
fn nothing_is_stopped_when_nothing_is_read() {
    assert!(!TiaService::default().cancel());
}

#[test]
fn only_project_files_are_opened() {
    for bad in ["C:/x.exe", "C:/x", "C:/x.apx"] {
        assert_eq!(version_of(Path::new(bad)).unwrap_err().code, "BAD_REQUEST");
    }
    let gone = version_of(Path::new("C:/nothing/x.ap19")).unwrap_err();
    assert_eq!(gone.code, "PROJECT_CLOSED");
}
