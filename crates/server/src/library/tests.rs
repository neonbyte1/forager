use std::fs;

use super::slots;
use crate::store::tests::slot_folder;

#[test]
fn folders_that_are_no_readable_slot_are_left_out() {
    let folder = slot_folder("library");

    for name in ["saveData0", "saveDataX", "mods"] {
        fs::create_dir_all(folder.join(name)).unwrap();
    }

    // A slot folder whose game file is damaged.
    fs::write(folder.join("saveData0/Data.cin"), b"cndr").unwrap();

    assert!(slots(&folder, &folder.join("progress")).is_empty());
    assert!(slots(&folder.join("missing"), &folder).is_empty());
}
