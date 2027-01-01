use super::{Director, Step, track};

#[test]
fn a_new_track_waits_for_the_old_one_to_fade_out() {
    let mut director = Director::default();

    assert_eq!(director.play(199), Step::Start(199));
    director.advance(1.0);
    assert_eq!(director.fade(), 1.0);
    // The track that is on goes on.
    assert_eq!(director.play(199), Step::Nothing);
    assert_eq!(director.play(track::NIGHT), Step::Nothing);
    assert_eq!(director.advance(0.5), Step::Nothing);
    assert_eq!(director.fade(), 0.5);
    assert_eq!(director.advance(0.5), Step::Start(track::NIGHT));
    assert_eq!(director.fade(), 0.0);
    director.advance(0.25);
    assert_eq!(director.fade(), 0.25);
}
