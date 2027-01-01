use super::blobs;

/// An audio group with one recording of the bytes `abc`, claiming `count` of them.
fn group(count: u32, length: u32) -> Vec<u8> {
    let mut file = b"FORM\0\0\0\0AUDO\0\0\0\0".to_vec();

    file.extend(count.to_le_bytes());
    file.extend(24_u32.to_le_bytes());
    file.extend(length.to_le_bytes());
    file.extend(b"abc");

    file
}

#[test]
fn recordings_are_found_by_their_places() {
    assert_eq!(blobs(&group(1, 3)).unwrap(), [b"abc"]);
}

#[test]
fn refuses_places_past_the_end_of_the_file() {
    for file in [
        group(1, 4),
        group(1, u32::MAX),
        group(2, 3),
        group(u32::MAX, 3),
        b"FORM\0\0\0\0GEN8".to_vec(),
    ] {
        assert!(blobs(&file).is_err());
    }
}
