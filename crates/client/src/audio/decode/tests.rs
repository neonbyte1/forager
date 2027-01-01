use super::Recording;

const RATE: u32 = 44_100;

fn chunk(name: &[u8; 4], body: &[u8]) -> Vec<u8> {
    let mut bytes = name.to_vec();

    bytes.extend((body.len() as u32).to_le_bytes());
    bytes.extend(body);

    if body.len() % 2 == 1 {
        bytes.push(0);
    }

    bytes
}

fn format(kind: u16, channels: u16, bits: u16) -> Vec<u8> {
    let mut body = Vec::new();

    body.extend(kind.to_le_bytes());
    body.extend(channels.to_le_bytes());
    body.extend(RATE.to_le_bytes());
    body.extend([0; 6]);
    body.extend(bits.to_le_bytes());

    chunk(b"fmt ", &body)
}

fn wave(chunks: &[Vec<u8>]) -> Vec<u8> {
    let mut body = b"WAVE".to_vec();

    body.extend(chunks.concat());

    chunk(b"RIFF", &body)
}

#[test]
fn a_mono_recording_plays_on_both_speakers() {
    let samples = [16_384_i16.to_le_bytes(), (-16_384_i16).to_le_bytes()].concat();
    // An odd chunk in between is padded.
    let file = wave(&[
        format(1, 1, 16),
        chunk(b"LIST", b"abc"),
        chunk(b"data", &samples),
    ]);
    let mut source = Recording::read(file).unwrap().source().unwrap();

    assert_eq!(source.rate(), RATE);
    assert_eq!(source.frame(0), Some([0.5, 0.5]));
    assert_eq!(source.frame(1), Some([-0.5, -0.5]));
    assert_eq!(source.frame(2), None);
}

#[test]
fn refuses_what_is_no_sixteen_bit_recording() {
    let samples = chunk(b"data", &[0; 4]);
    let mut cut = wave(&[format(1, 1, 16), samples.clone()]);

    cut.truncate(cut.len() - 2);

    for file in [
        b"MThd".to_vec(),
        b"OggSnonsense".to_vec(),
        wave(&[format(3, 1, 16), samples.clone()]),
        wave(&[format(1, 3, 16), samples.clone()]),
        wave(&[format(1, 1, 8), samples.clone()]),
        wave(&[samples]),
        wave(&[format(1, 1, 16)]),
        cut,
    ] {
        assert!(Recording::read(file).is_err());
    }
}
