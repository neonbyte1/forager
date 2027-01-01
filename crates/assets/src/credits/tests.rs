use super::{FIRST_HASH, FIRST_LENGTH, LOAD, hash, run_of, supporters};

const BASE: u32 = 0x40_0000;
const TEXT_AT: u32 = 0x200;
const DATA_AT: u32 = 0x400;
const SIZE: u32 = 0x200;
const HEADER: usize = 0x80;
const OPTIONAL: u16 = 0xe0;

/// A program whose code loads the literals at the given places of its data.
fn program(loads: &[u32], data: &[u8]) -> Vec<u8> {
    let mut bytes = vec![0; (DATA_AT + SIZE) as usize];
    let put = |bytes: &mut Vec<u8>, at: usize, value: &[u8]| {
        bytes[at..at + value.len()].copy_from_slice(value);
    };

    put(&mut bytes, 0x3c, &(HEADER as u32).to_le_bytes());
    put(&mut bytes, HEADER, b"PE\0\0");
    put(&mut bytes, HEADER + 6, &2_u16.to_le_bytes());
    put(&mut bytes, HEADER + 20, &OPTIONAL.to_le_bytes());
    put(&mut bytes, HEADER + 24 + 28, &BASE.to_le_bytes());

    for (index, (name, offset)) in [(&b".text"[..], TEXT_AT), (b".data", DATA_AT)]
        .into_iter()
        .enumerate()
    {
        let at = HEADER + 24 + usize::from(OPTIONAL) + index * 40;

        put(&mut bytes, at, name);
        put(&mut bytes, at + 12, &offset.to_le_bytes());
        put(&mut bytes, at + 16, &SIZE.to_le_bytes());
        put(&mut bytes, at + 20, &offset.to_le_bytes());
    }

    for (index, &place) in loads.iter().enumerate() {
        let at = TEXT_AT as usize + index * 8;

        put(&mut bytes, at, &LOAD);
        put(&mut bytes, at + 4, &(BASE + DATA_AT + place).to_le_bytes());
    }

    put(&mut bytes, DATA_AT as usize, data);

    bytes
}

/// The one name the reader looks for, which is not written down anywhere else.
fn anchor() -> String {
    let name: String = [
        71, 97, 114, 114, 101, 116, 32, 72, 105, 101, 98, 101, 114, 116,
    ]
    .into_iter()
    .map(char::from)
    .collect();

    assert_eq!((name.len(), hash(&name)), (FIRST_LENGTH, FIRST_HASH));

    name
}

#[test]
fn the_list_is_read_in_loading_order_with_repeats_up_to_the_empty_text() {
    let mut data = b"before\0".to_vec();
    let first = data.len() as u32;

    data.extend(anchor().bytes());
    data.push(0);

    let second = data.len() as u32;

    data.extend(b"Some One\0");

    let empty = data.len() as u32 - 1;
    let program = program(&[0, first, second, 0, second, empty, second], &data);
    let names = supporters(&program).unwrap();

    assert_eq!(names, [&anchor(), "Some One", "before", "Some One"]);
}

#[test]
fn another_program_names_nobody() {
    let program = program(&[0], b"somebody\0");

    assert_eq!(supporters(&program), None);
    assert_eq!(supporters(b"no program"), None);
    assert_eq!(supporters(&program[..HEADER + 2]), None);
}

#[test]
fn a_run_of_texts_is_read_across_padding_only_when_it_is_whole() {
    let data = b"noise\0first\0\0\0\0second\0third\0";
    let program = program(&[0], data);
    let first = hash("first");

    assert_eq!(
        run_of(&program, 5, first, 3).unwrap(),
        ["first", "second", "third"]
    );
    // One more than the program holds, a wrong length and a wrong hash.
    assert_eq!(run_of(&program, 5, first, 600), None);
    assert_eq!(run_of(&program, 6, first, 1), None);
    assert_eq!(run_of(&program, 5, first + 1, 1), None);
}
