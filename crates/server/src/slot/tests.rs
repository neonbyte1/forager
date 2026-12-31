use std::path::Path;

use forager_save::{Field, SaveFile, Value};

use super::{SlotError, load_slot, object, read_slot, stack};

/// A save with an empty key table and no other chunk.
const EMPTY_SAVE: &[u8] =
    b"cndr\x03\x00\x01\x00\x00\x00KEYS\x04\x00\x00\x00\x16\x00\x00\x00\0\0\0\0";

#[test]
fn refuses_a_folder_without_a_save() {
    let error = read_slot(Path::new("does/not/exist"))
        .map(|_| ())
        .unwrap_err();

    assert!(matches!(error, SlotError::Read("Data.cin", _)));
}

#[test]
fn refuses_a_save_without_the_world() {
    let save = SaveFile::parse(EMPTY_SAVE).unwrap();
    let error = load_slot(&save, &save).map(|_| ()).unwrap_err();

    assert!(matches!(error, SlotError::Missing("GLOB chunk")));
}

/// Keys 0 `Name`, 1 `Sprite` (text) and 2 `Position` (array), and no other chunk.
const OBJECT_KEYS: &[u8] =
    b"cndr\x03\x00\x01\x00\x00\x00KEYS\x1c\x00\x00\x00\x16\x00\x00\x00\x03\0\0\0Name\0\x0bSprite\0\x0bPosition\0\x10";

#[test]
fn an_unset_sprite_is_left_to_the_object() {
    let save = SaveFile::parse(OBJECT_KEYS).unwrap();
    let record = |sprite: &[u8]| {
        let values = [
            Value::Text(b"objTree".to_vec()),
            Value::Text(sprite.to_vec()),
            Value::Array {
                kind: Value::F32(0.0).kind(),
                items: vec![Value::F32(1.0), Value::F32(2.0)],
            },
        ];

        (0..)
            .zip(values)
            .map(|(key, value)| Field { key, value })
            .collect::<Vec<_>>()
    };

    assert_eq!(object(&save, &record(b"<undefined>")).unwrap().sprite, None);
    assert_eq!(
        object(&save, &record(b"sprTree"))
            .unwrap()
            .sprite
            .as_deref(),
        Some("sprTree")
    );
}

#[test]
fn only_filled_slots_hold_something() {
    let id = |id: &[u8]| Value::Id(id.to_vec());
    let count = |count: &[u8]| Value::Text(count.to_vec());

    assert_eq!(
        stack(&id(b"Forager.wood"), &count(b"23")),
        Some(("Forager.wood".to_owned(), 23))
    );

    for (item, amount) in [
        (&b"."[..], &b"3"[..]),
        (b"Forager.wood", b"0"),
        (b"Forager.wood", b"lots"),
        (b"Forager.wood", b"inf"),
    ] {
        assert_eq!(stack(&id(item), &count(amount)), None);
    }
}
