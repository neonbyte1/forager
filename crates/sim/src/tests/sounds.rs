use std::collections::BTreeMap;

use super::gathering::{TREE_AT, gather_all, swing, tick, tree, world};
use crate::{Command, Object, Sfx, vec2};

#[test]
fn a_swing_a_blow_and_a_fall_are_heard() {
    let (mut world, id) = world(vec![tree(0, TREE_AT)]);

    tick(&mut world, &swing(id, TREE_AT));

    assert_eq!(world.take_sounds(), [Sfx::PickSwing, Sfx::HitWood]);

    for _ in 0..30 {
        tick(&mut world, &BTreeMap::new());
    }

    tick(&mut world, &swing(id, TREE_AT));

    assert_eq!(
        world.take_sounds(),
        [Sfx::PickSwing, Sfx::HitWood, Sfx::TreeDown]
    );

    gather_all(&mut world, id);

    assert!(world.take_sounds().contains(&Sfx::Pickup));
}

#[test]
fn steps_are_heard_every_quarter_second_of_walking_only() {
    let (mut world, id) = world(Vec::new());
    let walking = BTreeMap::from([(
        id,
        Command {
            direction: vec2(1.0, 0.0),
            ..Command::default()
        },
    )]);

    for _ in 0..31 {
        tick(&mut world, &walking);
    }

    assert_eq!(world.take_sounds(), [Sfx::Step; 3]);

    // Long enough to stand still again.
    for _ in 0..120 {
        tick(&mut world, &BTreeMap::new());
    }

    world.take_sounds();

    for _ in 0..60 {
        tick(&mut world, &BTreeMap::new());
    }

    assert_eq!(world.take_sounds(), []);
}

#[test]
fn a_blow_that_cannot_land_is_not_heard() {
    let (mut world, id) = world(Vec::new());

    assert!(world.hurt_player(id, 1));
    assert_eq!(world.take_sounds(), [Sfx::Hurt]);
    // Still safe from the last.
    assert!(!world.hurt_player(id, 1));
    assert_eq!(world.take_sounds(), []);
}

#[test]
fn a_blow_sounds_of_what_it_lands_on() {
    let heard = |name: &str, sprite: Option<&str>| {
        let thing = Object {
            name: name.to_owned(),
            sprite: sprite.map(str::to_owned),
            ..tree(0, TREE_AT)
        };

        crate::sound::hit_of(&thing)
    };

    assert_eq!(heard("objFence", None), Some(Sfx::HitWood));
    assert_eq!(heard("objGate", Some("sprPlasticGate")), Some(Sfx::HitWood));
    assert_eq!(
        heard("objFence", Some("sprSlimeFence")),
        Some(Sfx::HitSlime)
    );
    assert_eq!(heard("objFence", Some("sprIronFence")), Some(Sfx::HitRock));
    assert_eq!(heard("objDummy", None), Some(Sfx::EnemyHit));
    assert_eq!(heard("objGiantBeetSmaller", None), Some(Sfx::EnemyHit));
    assert_eq!(heard("objEyeStatue", None), Some(Sfx::HitRock));
    assert_eq!(heard("objTreasureChestVoid", None), Some(Sfx::HitWood));
    assert_eq!(heard("objWheat", None), None);
}
