use std::collections::BTreeSet;

use crate::Character;
use crate::loot::{Luck, dig, resource};
use crate::map::Biome;
use crate::registry::{self, id};
use crate::rng::Rng;

use super::gathering::{TREE_AT, tree, world};

const CLASSIC: u8 = 0;
const SINGLE_ISLAND: u8 = 1;
const BRIDGE: u8 = 11;
/// Enough rolls for a one percent find to come up many times.
const ROLLS: u64 = 4000;

fn of_mode(mode: u8, lands: u32) -> Character {
    Character {
        mode,
        lands,
        ..Character::default()
    }
}

/// Which of the dug artifacts turn up in grass over many digs.
fn dug(character: &Character) -> BTreeSet<&'static str> {
    let mut rng = Rng::new(1);
    let luck = Luck {
        multiplier: 1.0,
        lucky: false,
    };
    let artifacts = id::DUG_ARTIFACTS.map(registry::key);

    (0..ROLLS)
        .flat_map(|_| dig(Biome::Grass, false, character, luck, &mut rng))
        .filter_map(|(item, _)| artifacts.into_iter().find(|&key| key == item))
        .collect()
}

fn gems_from(object: &str, character: &Character) -> bool {
    let mut rng = Rng::new(1);
    let luck = Luck {
        multiplier: 1.0,
        lucky: false,
    };
    let gems = id::GEMS.map(registry::key);

    (0..ROLLS).any(|_| {
        resource(object, 0, character, luck, &mut rng)
            .iter()
            .any(|(item, _)| gems.contains(item))
    })
}

#[test]
fn a_single_island_digs_up_every_artifact_without_owning_land() {
    assert_eq!(
        dug(&of_mode(SINGLE_ISLAND, 1)).len(),
        id::DUG_ARTIFACTS.len()
    );
    assert!(dug(&of_mode(CLASSIC, 3)).is_empty());
    assert_eq!(
        dug(&of_mode(CLASSIC, 4)),
        BTreeSet::from([registry::key(id::FOSSIL)])
    );
}

#[test]
fn plain_rock_holds_gems_only_with_some_land_or_on_a_single_island() {
    assert!(!gems_from("objRock", &of_mode(CLASSIC, 2)));
    assert!(gems_from("objRock", &of_mode(CLASSIC, 3)));
    assert!(gems_from("objRock", &of_mode(SINGLE_ISLAND, 1)));
    assert!(gems_from("objDesertRock", &of_mode(CLASSIC, 1)));
}

#[test]
fn a_single_island_has_no_bridge_to_build() {
    for (mode, offered) in [(CLASSIC, true), (SINGLE_ISLAND, false)] {
        let (mut world, _) = world(vec![tree(1, TREE_AT)]);

        world.set_character(of_mode(mode, 1));

        let listed = world
            .build_menu()
            .iter()
            .any(|offer| offer.structure.number == BRIDGE);

        assert_eq!(listed, offered);
    }
}

#[test]
fn a_fallen_star_may_hold_a_gem() {
    assert!(gems_from("objStarfall", &of_mode(CLASSIC, 1)));
}
