//! Invented files in the game's layout; real saves are not committed.

use std::io::Write;

use flate2::Compression;
use flate2::write::ZlibEncoder;
use forager_save::{Error, SaveFile, Value, verify_lossless};

fn zlib(payload: &[u8]) -> Vec<u8> {
    // Another level than the writer uses, as the game's compressor may differ.
    let mut encoder = ZlibEncoder::new(Vec::new(), Compression::best());

    encoder
        .write_all(payload)
        .expect("writing to memory cannot fail");

    encoder.finish().expect("writing to memory cannot fail")
}

/// Magic and version.
const PREAMBLE: &[u8] = b"cndr\x03\x00";
/// Name, `u32` length and `u32` offset.
const DIRECTORY_ENTRY: usize = 12;
const KEYS_NAME: &[u8; 4] = b"KEY\xd3";
const DATA_NAME: [u8; 4] = *b"DATA";
/// Deeper than the codec allows.
const TOO_DEEP: usize = 1000;
const UNKNOWN_KEY: u8 = 9;
const UNKNOWN_TYPE: u8 = 0x7f;

fn file(chunks: &[(&[u8; 4], &[u8])]) -> Vec<u8> {
    let mut out = PREAMBLE.to_vec();
    let mut offset = out.len() + size_of::<u32>() + chunks.len() * DIRECTORY_ENTRY;

    out.extend((chunks.len() as u32).to_le_bytes());

    for (name, bytes) in chunks {
        out.extend(*name);
        out.extend((bytes.len() as u32).to_le_bytes());
        out.extend((offset as u32).to_le_bytes());
        offset += bytes.len();
    }

    for (_, bytes) in chunks {
        out.extend(*bytes);
    }

    out
}

/// Keys: 0 `Coins` (text), 1 `Lands` (bits), 2 `Things` (records), 3 `HP` (f32),
/// 4 `Spots` (array).
const KEYS: &[u8] = b"\x05\0\0\0Coins\0\x0bLands\0\x13Things\0\x11HP\0\x08Spots\0\x10";

fn sample() -> Vec<u8> {
    let mut data = Vec::new();

    data.extend(b"\0\x001809\0");
    data.extend(b"\x01\0\x0a\0\xff\x03");
    // One record holding a NaN with a payload, which must survive unchanged.
    data.extend(b"\x02\0\x01\0\x01\x03\0\x01\0\xc0\x7f");
    data.extend(b"\x04\0\x04\x02\0\xfc\xff\x07\0");

    file(&[
        (KEYS_NAME, &zlib(KEYS)),
        (b"DAT\xc1", &zlib(&data)),
        (b"MOD\xd3", b""),
    ])
}

#[test]
fn unchanged_and_reencoded_content_match() {
    verify_lossless(&sample()).unwrap();
}

#[test]
fn an_edit_survives_and_leaves_the_rest_alone() {
    let bytes = sample();
    let mut save = SaveFile::parse(&bytes).unwrap();

    save.chunk_mut(DATA_NAME).unwrap().fields_mut()[0].value = Value::Text(b"2000".to_vec());

    let written = save.to_bytes().unwrap();
    let again = SaveFile::parse(&written).unwrap();
    let before = SaveFile::parse(&bytes).unwrap();

    assert_eq!(
        again.chunks()[0].fields()[0].value,
        Value::Text(b"2000".to_vec())
    );
    assert_eq!(
        again.chunks()[0].fields()[1],
        before.chunks()[0].fields()[1]
    );
    assert_eq!(
        again.chunks()[0].fields()[3],
        before.chunks()[0].fields()[3]
    );
    assert!(again.chunks()[1].fields().is_empty());
}

#[test]
fn refuses_a_value_of_the_wrong_type() {
    let mut save = SaveFile::parse(&sample()).unwrap();

    save.chunk_mut(DATA_NAME).unwrap().fields_mut()[0].value = Value::I32(2000);

    assert!(matches!(save.to_bytes(), Err(Error::Unencodable(_))));
}

#[test]
fn refuses_text_that_would_split_in_two() {
    let mut save = SaveFile::parse(&sample()).unwrap();

    save.chunk_mut(DATA_NAME).unwrap().fields_mut()[0].value = Value::Text(b"1\x002".to_vec());

    assert!(matches!(save.to_bytes(), Err(Error::Unencodable(_))));
}

#[test]
fn refuses_every_truncation() {
    let bytes = sample();

    for len in 0..bytes.len() {
        assert!(SaveFile::parse(&bytes[..len]).is_err(), "length {len}");
    }
}

#[test]
fn refuses_trailing_bytes() {
    let mut bytes = sample();

    bytes.push(0);

    assert!(SaveFile::parse(&bytes).is_err());
}

#[test]
fn refuses_unknown_keys_and_types() {
    let unknown_key = file(&[(KEYS_NAME, &zlib(KEYS)), (&DATA_NAME, &[UNKNOWN_KEY, 0, 0])]);
    let unknown_type = file(&[
        (KEYS_NAME, &zlib(b"\x01\0\0\0A\0\x7f")),
        (&DATA_NAME, b"\0\0\0"),
    ]);

    assert!(matches!(
        SaveFile::parse(&unknown_key),
        Err(Error::UnknownKey(key)) if key == u16::from(UNKNOWN_KEY)
    ));
    assert!(matches!(
        SaveFile::parse(&unknown_type),
        Err(Error::UnknownType(UNKNOWN_TYPE))
    ));
}

#[test]
fn refuses_endless_nesting() {
    // An array of arrays of arrays, far deeper than the limit.
    let mut data = b"\0\0".to_vec();

    data.extend(b"\x10\x01\0".repeat(TOO_DEEP));

    let bytes = file(&[
        (KEYS_NAME, &zlib(b"\x01\0\0\0A\0\x10")),
        (&DATA_NAME, &data),
    ]);

    assert!(matches!(SaveFile::parse(&bytes), Err(Error::Malformed(_))));
}

#[test]
fn finds_a_value_by_its_key_name() {
    let save = SaveFile::parse(&sample()).unwrap();
    let fields = save.chunk(DATA_NAME).unwrap().fields();

    assert_eq!(
        save.value(fields, "Coins"),
        Some(&Value::Text(b"1809".to_vec()))
    );
    assert_eq!(save.value(fields, "Missing"), None);
}

#[test]
fn builds_a_field_only_for_a_known_name_and_type() {
    let save = SaveFile::parse(&sample()).unwrap();
    let coins = save.field("Coins", Value::Text(b"1".to_vec())).unwrap();

    assert_eq!(coins.key, 0);
    assert_eq!(save.field("Coins", Value::I32(1)), None);
    assert_eq!(save.field("Missing", Value::I32(1)), None);
}
