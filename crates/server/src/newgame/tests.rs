use std::collections::BTreeMap;

use forager_save::SaveFile;
use forager_sim::{
    Area, Command, IVec2, Kind, Layouts, Object, PlayerId, Progress, SKILL_LEARNED, Upkeep, Vec2,
    Vitals, World, vec2,
};

use super::{NewGame, START, blank, new_progress_slot, translation};
use crate::furnish::stocked;
use crate::slot::load_slot;
use crate::writeback::{Original, written_back};

const STONE: &str = "Forager.stone";
const WOOD: &str = "Forager.wood";
const FURNACE: u8 = 1;
/// The first structure that is not built from the menu or an item.
const NUCLEAR: usize = 81;
/// A free tile of the first land.
const BUILD_AT: IVec2 = IVec2::new(37, 37);

fn thing(name: &str, kind: Kind, solid: bool, half: f32) -> Object {
    Object {
        silhouette: None,
        id: 0,
        name: name.to_owned(),
        sprite: Some(format!("spr{}", &name[3..])),
        frame: 0,
        position: Vec2::ZERO,
        health: 1.0,
        kind,
        extent: Area {
            min: Vec2::splat(-half),
            max: Vec2::splat(half),
        },
        solid,
        job: None,
        storage: Vec::new(),
        locks: Vec::new(),
        door: None,
        hidden: false,
        riddle: Default::default(),
        upkeep: Upkeep::default(),
        xp: 0,
        max_health: 0,
        structure: None,
    }
}

/// Ground everywhere, with one flower just east of where the player starts.
fn layouts() -> Layouts {
    let mut rows = vec![".".repeat(12); 12];

    rows[6].replace_range(7..8, "f");

    let plain = format!("{}\n", vec![".".repeat(12); 12].join("\n"));
    let first = format!("{}\n", rows.join("\n"));
    let mut blocks = vec![plain; 54];

    blocks[0] = first;

    Layouts::parse(&blocks.join("#\n"), ["one*two", "three"]).unwrap()
}

fn world_from(original: &Original) -> (World, PlayerId) {
    let slot = load_slot(&original.game, &original.overworld).unwrap();
    let position = slot.player;
    let mut world = stocked(slot);

    world.set_layouts(layouts());
    world.set_body(Area {
        min: vec2(-4.0, -3.0),
        max: vec2(4.0, 3.0),
    });
    world.set_prototypes(vec![
        thing("objFlower", Kind::Plant, false, 8.0),
        thing("objFurnace", Kind::Other, true, 15.0),
    ]);

    // What the game's data says about the objects of the save.
    for object in world.map_mut().objects_mut() {
        object.extent = Area {
            min: Vec2::splat(-8.0),
            max: Vec2::splat(8.0),
        };
        object.kind = if object.name == "objFlower" {
            Kind::Plant
        } else {
            Kind::Other
        };
        object.solid = object.kind == Kind::Other;
        object.xp = u32::from(object.kind == Kind::Plant);
    }

    world.set_frame_counts([("objFlower".to_owned(), 5)]);

    let id = world.join(position);

    (world, id)
}

fn written(original: &Original, world: &World) -> Original {
    let out = written_back(original, world, START, Some(0)).unwrap();

    Original {
        game: SaveFile::parse(&out.game.to_bytes().unwrap()).unwrap(),
        overworld: SaveFile::parse(&out.overworld.to_bytes().unwrap()).unwrap(),
    }
}

/// What a save has to bring back.
fn state(world: &World) -> impl PartialEq + std::fmt::Debug {
    let mut objects: Vec<(String, [i32; 2], u32)> = world
        .map()
        .objects()
        .iter()
        .map(|object| {
            let at = object.position.as_ivec2();

            (object.name.clone(), at.into(), object.health as u32)
        })
        .collect();

    objects.sort();

    (
        objects,
        world.map().tiles().to_vec(),
        Progress {
            // Loading counts anew by object, which the nuclear machines share.
            scaling: world.progress().scaling[..NUCLEAR].to_vec(),
            ..world.progress().clone()
        },
        world.inventory().clone(),
        *world.vitals(),
    )
}

#[test]
fn a_new_game_is_played_saved_and_found_again_as_it_was() {
    let game = NewGame::default();
    let empty = blank(game, 1_700_000_000, 7).unwrap();
    let (mut world, _) = world_from(&empty);

    assert!(world.start_game());

    let new = written(&empty, &world);
    let (mut world, id) = world_from(&new);

    assert_eq!(world.progress().lands.count_ones(), 1);
    assert_eq!(world.inventory().slots.len(), 16);

    // Break what stands beside the player and gather it.
    let mut inventory = world.inventory().clone();

    assert!(inventory.add(STONE, 20));
    assert!(inventory.add(WOOD, 20));
    inventory.coins = 500.0;
    world.set_inventory(inventory);

    let object = world.map().objects()[0].clone();
    let swing = BTreeMap::from([(
        id,
        Command {
            swing: Some(object.position),
            ..Command::default()
        },
    )]);

    world.place(id, object.position - vec2(20.0, 0.0));

    for _ in 0..600 {
        world.step(&swing);
        world.gather(&swing);
    }

    assert!(world.map().objects().is_empty());
    assert!(world.vitals().experience > 0.0);

    // Level, learn, build and buy.
    world.gain_experience(world.vitals().next_level);
    assert_eq!(world.vitals().level, 2);
    assert!(world.learn(0));
    world.place(id, START);

    for _ in 0..30 {
        world.step(&BTreeMap::new());
    }

    assert!(world.build(id, FURNACE, BUILD_AT));
    assert!(world.buy_land(id, 2, 3));

    let saved = written(&new, &world);
    let (again, _) = world_from(&saved);

    assert_eq!(state(&again), state(&world));
    assert_eq!(again.progress().skills[0], SKILL_LEARNED);
    assert_eq!(again.progress().lands.count_ones(), 2);

    // Saving what was just loaded changes nothing.
    let twice = written(&saved, &again);

    for (first, second) in [
        (&saved.game, &twice.game),
        (&saved.overworld, &twice.overworld),
    ] {
        assert_eq!(first.to_bytes().unwrap(), second.to_bytes().unwrap());
    }
}

#[test]
fn a_new_game_holds_what_the_original_writes_first() {
    let single = NewGame {
        mode: 1,
        cheats: false,
    };
    let (world, _) = world_from(&blank(single, 0, 1).unwrap());
    let progress = world.progress();

    assert_eq!(world.vitals(), &Vitals::default());
    assert_eq!(
        progress.structures.iter().copied().collect::<Vec<_>>(),
        [1, 2, 3, 11, 12, 81, 83]
    );
    assert_eq!(
        progress.skills.iter().filter(|&&state| state == 1).count(),
        4
    );
    assert!(world.character().is_single_island());
    assert!(world.character().locked.contains(&186));
}

#[test]
fn a_new_game_takes_the_lowest_number_neither_folder_uses() {
    let folder = std::env::temp_dir().join(format!("forager-slots-{}", std::process::id()));

    let (saves, progress) = (folder.join("saves"), folder.join("progress"));

    std::fs::create_dir_all(saves.join("saveData0")).unwrap();
    std::fs::write(saves.join("savefile1.txt"), "").unwrap();
    std::fs::create_dir_all(progress.join("saveData2")).unwrap();

    assert_eq!(
        new_progress_slot(Some(&saves), &progress),
        Some(progress.join("saveData3"))
    );
    assert_eq!(
        new_progress_slot(None, &progress),
        Some(progress.join("saveData0"))
    );

    std::fs::remove_dir_all(folder).unwrap();
}

#[test]
fn a_translation_is_read_with_its_escapes() {
    let json = r#"{ "signpost0": "say \"no\"*now", "signpost1": 1 }"#;

    assert_eq!(
        translation(json, "signpost0").as_deref(),
        Some("say \"no\"*now")
    );
    assert_eq!(translation(json, "signpost1"), None);
    assert_eq!(translation(json, "missing"), None);
}
