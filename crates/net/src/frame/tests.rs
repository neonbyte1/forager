use std::io::ErrorKind;

use super::{read_frame, write_frame};

const LIMIT: usize = 8;

fn block_on<T>(future: impl Future<Output = T>) -> T {
    tokio::runtime::Builder::new_current_thread()
        .build()
        .unwrap()
        .block_on(future)
}

#[test]
fn a_frame_at_the_limit_passes() {
    let mut stream = Vec::new();

    block_on(write_frame(&mut stream, &[1; LIMIT])).unwrap();

    assert_eq!(
        block_on(read_frame(&mut stream.as_slice(), LIMIT)).unwrap(),
        [1; LIMIT]
    );
}

#[test]
fn refuses_a_frame_over_the_limit_and_a_cut_one() {
    let mut stream = Vec::new();

    block_on(write_frame(&mut stream, &[1; LIMIT + 1])).unwrap();

    let over = block_on(read_frame(&mut stream.as_slice(), LIMIT)).unwrap_err();
    let cut = block_on(read_frame(&mut &stream[..LIMIT], LIMIT + 1)).unwrap_err();

    assert_eq!(over.kind(), ErrorKind::InvalidData);
    assert_eq!(cut.kind(), ErrorKind::UnexpectedEof);
}
