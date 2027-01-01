use std::fs;

use super::{SlotInfo, delete_slot, slots};
use crate::store::tests::slot_folder;

#[test]
fn folders_that_are_no_readable_slot_are_left_out() {
    let folder = slot_folder("library");

    for name in ["saveData0", "saveDataX", "mods"] {
        fs::create_dir_all(folder.join(name)).unwrap();
    }

    // A slot folder whose game file is damaged.
    fs::write(folder.join("saveData0/Data.cin"), b"cndr").unwrap();

    assert!(slots(Some(&folder), &folder.join("progress")).is_empty());
    assert!(slots(Some(&folder.join("missing")), &folder.join("empty")).is_empty());
}

#[test]
fn deleting_a_slot_removes_only_what_was_written_here() {
    let folder = slot_folder("delete");
    let (source, progress) = (folder.join("original"), folder.join("progress"));
    let slot = |name: &str| SlotInfo {
        number: 0,
        source: source.join(name),
        progress: progress.join(name),
        continued: true,
        coins: 0,
        level: 1,
        lands: 1,
        mode: 0,
        cheats: false,
        pure: true,
        playtime: 0,
        timestamp: 0,
    };

    for place in [&source, &progress] {
        for name in ["saveData0", "saveData1"] {
            fs::create_dir_all(place.join(name)).unwrap();
            fs::write(place.join(name).join("Data.cin"), b"save").unwrap();
        }
    }

    delete_slot(&slot("saveData0")).unwrap();

    assert!(!progress.join("saveData0").exists());
    assert_eq!(
        fs::read(source.join("saveData0/Data.cin")).unwrap(),
        b"save"
    );
    assert!(progress.join("saveData0.deleted").exists());
    assert!(progress.join("saveData1/Data.cin").exists());

    // One begun here leaves nothing behind to hide.
    fs::remove_dir_all(source.join("saveData1")).unwrap();
    delete_slot(&slot("saveData1")).unwrap();

    assert!(!progress.join("saveData1").exists());
    assert!(!progress.join("saveData1.deleted").exists());
}
