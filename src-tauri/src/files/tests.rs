//! Tests of `files`.

use super::*;
use crate::tia::mirror::{Mirror, FORMAT};

fn folder() -> PathBuf {
    let folder = std::env::temp_dir().join(format!("plc-files-{}", uuid::Uuid::new_v4()));
    std::fs::create_dir_all(&folder).unwrap();
    folder
}

#[test]
fn the_newest_file_of_a_project_comes_first_and_old_ones_go() {
    let (folder, files) = (folder(), Files::default());
    let path = |n: usize| folder.join(format!("{n}.plcproj"));
    for n in 0..KEPT + 3 {
        files.remember(
            &folder,
            &path(n),
            Kind::Project,
            ["P", &format!("id{n}"), ""],
        );
    }
    files.remember(&folder, Path::new("C:/x.ap19"), Kind::Tia, ["x", "", ""]);
    let list = files.list(&folder);
    assert_eq!(list.len(), KEPT + 1);
    assert!(list.iter().all(|r| !r.found));
    // Save as gives the project another file.
    let other = folder.join("other.plcproj");
    files.remember(&folder, &other, Kind::Project, ["P", "id9", ""]);
    assert_eq!(
        files.of(&folder, "id9").map(|r| r.path),
        Some(other.clone())
    );
    assert_eq!(files.of(&folder, ""), None);
    // Only files of the list can be named, and only as what they are.
    assert!(files.known(&folder, &other, Kind::Project).is_ok());
    assert!(files.known(&folder, &other, Kind::Tia).is_err());
    let strange = Path::new("C:/Windows/win.ini");
    assert!(files.known(&folder, strange, Kind::Project).is_err());
    files.forget(&folder, &other).unwrap();
    assert_eq!(files.of(&folder, "id9"), None);
    std::fs::remove_dir_all(folder).unwrap();
}

#[test]
fn an_ending_that_was_added_replaces_no_file() {
    let folder = folder();
    let bare = folder.join("a");
    let whole = folder.join("a.plcproj");
    assert_eq!(with_its_ending(&bare, "plcproj"), Ok(whole.clone()));
    std::fs::write(&whole, "x").unwrap();
    assert!(with_its_ending(&bare, "plcproj").is_err());
    // The window has asked about this one.
    assert_eq!(with_its_ending(&whole, "plcproj"), Ok(whole.clone()));
    std::fs::remove_dir_all(folder).unwrap();
}

#[cfg(windows)]
#[test]
fn a_share_is_told_from_a_drive() {
    for (path, drive) in [
        (r"C:\a\x.ap19", true),
        (r"\\?\C:\a\x.ap19", true),
        (r"\\server\share\x.ap19", false),
        ("//server/share/x.ap19", false),
        (r"\\?\UNC\server\share\x.ap19", false),
        (r"\\.\pipe\x", false),
        ("x.ap19", false),
    ] {
        assert_eq!(on_a_drive(Path::new(path)), drive, "{path}");
    }
    assert!(same(Path::new("C:/A/x.ap19"), Path::new(r"c:\a\X.ap19")));
}

#[test]
fn a_project_file_carries_its_import_to_another_computer() {
    let (here, there) = (folder(), folder());
    let service = |folder: &Path| {
        let tia = TiaService::default();
        tia.open(folder.to_path_buf());
        tia
    };
    let mirror = Mirror {
        format: FORMAT,
        name: "Linia".into(),
        ..Mirror::default()
    };
    let one = service(&here);
    let id = one.keep(mirror).unwrap().id;
    let project = json!({"id": "p1", "name": "Moj", "programs": [
        {"kind": "main", "program": {"metadata": {MIRROR: id}}}
    ]});
    let (_, content) = pack(&project.to_string(), &one, |_| None).unwrap();
    let file = here.join("Moj.plcproj");
    write(&file, &content).unwrap();

    let two = service(&there);
    assert!(two.mirror_index(&id).is_err());
    // Not known here yet: the file keeps its import even when it is saved.
    let (_, again) = pack(&project.to_string(), &two, |id| import_in(&file, id)).unwrap();
    assert_eq!(again, content);
    let (_, without) = pack(&project.to_string(), &two, |_| None).unwrap();
    assert!(!without.contains(IMPORT));
    let unpacked = unpack(&read(&file).unwrap(), &two).unwrap();
    assert_eq!(unpacked.project, project);
    assert_eq!(unpacked.problem, None);
    assert!(!unpacked.json.contains(IMPORT));
    assert_eq!(two.mirror_index(&id).unwrap().name, "Linia");

    // Data that are not what their name says are not taken, but the project opens.
    let bad = content.replace(
        &format!("\"id\":\"{id}\""),
        "\"id\":\"00000000000000000000000000000000\"",
    );
    let unpacked = unpack(&bad, &two).unwrap();
    assert_eq!(unpacked.project["name"], "Moj");
    assert!(unpacked.problem.is_some());
    assert!(two
        .mirror_index("00000000000000000000000000000000")
        .is_err());
    std::fs::remove_dir_all(here).unwrap();
    std::fs::remove_dir_all(there).unwrap();
}

#[test]
fn a_file_that_somebody_else_has_changed_is_not_written_over() {
    let folder = folder();
    let path = folder.join("p.plcproj");
    std::fs::write(&path, "{\"a\":1}").unwrap();
    let files = Files::default();
    let kept = |sum: &str| {
        files.remember(&folder, &path, Kind::Project, ["P", "id", sum]);
        files.of(&folder, "id").unwrap()
    };
    let last = kept(&sum("{\"a\":1}"));
    assert_eq!(untouched(&last), Ok(()));
    std::fs::write(&path, "{\"a\":2}").unwrap();
    assert!(untouched(&last).unwrap_err().starts_with("FILE_CHANGED: "));
    // A list of an older version knows no sum, and a file that is gone is made again.
    assert_eq!(untouched(&kept("")), Ok(()));
    let last = kept(&sum("{\"a\":1}"));
    std::fs::remove_file(&path).unwrap();
    assert_eq!(untouched(&last), Ok(()));
}
