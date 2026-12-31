use forager_sim::{MAP_TILES, Map, Object, Tile, vec2};

use super::{ClientMessage, ServerMessage, WorldData, decode, encode};

fn overworld() -> Map {
    let mut tiles = vec![Tile::default(); MAP_TILES * MAP_TILES];

    tiles[1] = Tile {
        ground: 7,
        detail: 3,
    };

    let tree = Object {
        name: "objTree".to_owned(),
        sprite: None,
        frame: 2,
        position: vec2(24.0, 40.0),
    };

    Map::overworld(tiles, &[vec2(40.0, 8.0)], vec![tree]).unwrap()
}

#[test]
fn a_world_arrives_as_it_was_sent() {
    let sent = ServerMessage::Welcome {
        you: 1,
        world: WorldData::of(&overworld()),
    };
    let received: ServerMessage = decode(&encode(&sent).unwrap()).unwrap();
    let ServerMessage::Welcome { world, .. } = received else {
        panic!("not a welcome");
    };
    let map = world.into_map().unwrap();

    assert_eq!(map.tiles(), overworld().tiles());
    assert_eq!(map.objects(), overworld().objects());
    assert!(map.bridges().eq(overworld().bridges()));
}

#[test]
fn refuses_extra_and_missing_bytes() {
    let mut bytes = encode(&ClientMessage::Input { x: 1.0, y: 0.0 }).unwrap();

    bytes.push(0);
    assert!(decode::<ClientMessage>(&bytes).is_err());

    bytes.truncate(bytes.len() - 2);
    assert!(decode::<ClientMessage>(&bytes).is_err());
}

#[test]
fn refuses_a_world_that_cannot_be() {
    let broken = |change: fn(&mut WorldData)| {
        let mut world = WorldData::of(&overworld());

        change(&mut world);

        world.into_map().is_none()
    };

    assert!(broken(|world| world.size.0 = f32::NAN));
    assert!(broken(|world| world.size.1 = 1e9));
    assert!(broken(|world| world.tiles.truncate(10)));
    assert!(broken(|world| world.objects[0].x = f32::INFINITY));
}
