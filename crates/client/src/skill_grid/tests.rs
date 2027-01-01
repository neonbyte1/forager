use super::neighbour;

#[test]
fn a_controller_steps_one_skill_over_and_never_round() {
    // 15 stands in the top left corner, 63 in the bottom right.
    assert_eq!(neighbour(15, 1, 0), Some(14));
    assert_eq!(neighbour(15, 0, 1), Some(11));
    assert_eq!(neighbour(15, -1, 0), None);
    assert_eq!(neighbour(15, 0, -1), None);
    assert_eq!(neighbour(63, 1, 0), None);
    assert_eq!(neighbour(63, 0, 1), None);
    assert_eq!(neighbour(200, 1, 0), None);
}
