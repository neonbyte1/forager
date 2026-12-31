use forager_sim::Kind;

use super::kind;

#[test]
fn behaviour_follows_the_ancestors() {
    assert_eq!(
        kind(&["parNatural", "parObject", "parSolid"]),
        Kind::Resource
    );
    assert_eq!(kind(&["parHerb"]), Kind::Plant);
    assert_eq!(
        kind(&["parStructure", "parObject", "parSolid"]),
        Kind::Other
    );
    assert_eq!(kind(&[]), Kind::Other);
}
