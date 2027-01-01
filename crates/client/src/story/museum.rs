//! The museum: its shelves, its pedestals and the menu of donating
//! (`objSocketMenu`).

use forager_protocol::MenuAction;
use forager_sim::{Object, World, registry};
use macroquad::prelude::*;

use crate::audio::ui as cues;
use crate::gui::{self, Align, Face, Gui, faded};
use crate::hud::{elastic, wave};
use crate::lui;
use crate::panels::carried;
use crate::placement::Lens;
use crate::player_menu::Order;
use crate::strings::Strings;

/// The pitch of a donation into an empty place.
const DONATION_PITCH: f32 = 0.8;
const TICKS_PER_SECOND: f32 = 60.0;
const BAR_SPRITE: &str = "sprBundleBar";
const DONE_SPRITE: &str = "sprDungeonCompleted";
const BAR_WIDTH: f32 = 200.0;
const ENTRY_HALF: Vec2 = vec2(100.0, 30.0);
const SHADE: f32 = 0.5;
const BOB: f32 = 4.0;

/// How far a pedestal floats up from where it stands.
pub fn lift(world: &World, object: &Object) -> Option<f32> {
    let bundle = world.bundle_of(object)?;

    Some(-wave(0.0, BOB, bundle as f32 + 4.0, get_time()))
}

/// The frame a pedestal shows.
pub fn picture(world: &World, object: &Object) -> Option<u8> {
    registry::bundles()
        .get(world.bundle_of(object)?)
        .map(|bundle| bundle.picture)
}

/// The donated items on their shelves.
pub fn showcases(gui: &mut Gui<'_>, world: &World, lens: Lens) {
    let zoom = lens.zoom();

    for object in world.map().objects() {
        let Some(number) = world.bundle_of(object) else {
            continue;
        };
        let corner = world.map().region(object.position).min;
        let bundle = &registry::bundles()[number];
        let held = world.bundles()[number].counts;

        for &(place, item) in bundle.showcases {
            let full = bundle
                .slots
                .iter()
                .zip(held)
                .any(|(&(wanted, need), count)| wanted == item && count >= need);

            if let Some(found) = registry::item_number(item).filter(|_| full) {
                gui.item(
                    found.key,
                    lens.on_screen(corner + Vec2::from(place)),
                    zoom,
                    WHITE,
                );
            }
        }
    }
}

/// The glow of a museum that holds all there is.
pub fn glow(gui: &mut Gui<'_>, world: &World, object: &Object, lens: Lens) {
    if world.museum_done() {
        gui.sprite(
            DONE_SPRITE,
            0,
            lens.on_screen(object.position),
            lens.zoom(),
            WHITE,
        );
    }
}

/// What a bundle wants beside what is carried. `false` once it should close.
pub fn donate_screen(
    gui: &mut Gui<'_>,
    strings: &Strings,
    world: &World,
    number: u8,
    age: f32,
    orders: &mut Vec<Order>,
) -> bool {
    let Some(bundle) = registry::bundles().get(usize::from(number)) else {
        return false;
    };
    let state = world.bundles()[usize::from(number)];

    if state.complete {
        return false;
    }

    let size = gui::size();
    let ease = elastic(0.0, 1.0, age * TICKS_PER_SECOND, TICKS_PER_SECOND);

    gui.rect(lui::screen(), faded(BLACK, SHADE));
    gui.text(
        Face::Menu,
        strings.get(&format!("museumBundle{number}")),
        vec2(size.x * 0.5, 60.0),
        2.0,
        Align::Centre,
        YELLOW,
    );

    let entries = bundle.slots.len() as f32;
    let step = 90.0 - 2.0 * entries;

    for (place, (&(item, need), count)) in bundle.slots.iter().zip(state.counts).enumerate() {
        let Some(item) = registry::item_number(item) else {
            continue;
        };
        let at = vec2(
            size.x - 200.0,
            size.y * 0.5 - entries / 2.25 * step + place as f32 * step,
        );
        let half = ENTRY_HALF * ease;

        gui.nine(
            lui::BOX_SPRITE,
            2,
            Rect::new(at.x - half.x, at.y - half.y, half.x * 2.0, half.y * 2.0),
            WHITE,
        );
        gui.item(item.key, at - vec2(75.0, 0.0), 4.0 * ease, WHITE);

        if count >= need {
            gui.fitted(
                Face::Menu,
                strings.get("uiCompleted"),
                at + vec2(25.0, 0.0),
                1.5,
                130.0,
                GREEN,
            );

            continue;
        }

        let width = BAR_WIDTH * f32::from(count) / f32::from(need);
        let bar = at + vec2(-100.0, 12.0);

        gui.part(
            BAR_SPRITE,
            0,
            Rect::new(0.0, 0.0, width, 15.0),
            Rect::new(bar.x, bar.y, width, 15.0),
            WHITE,
        );
        gui.text(
            Face::Plain,
            &format!("{count}/{need}"),
            at + vec2(35.0, 10.0),
            1.5,
            Align::Centre,
            if world.stock(item.key) == 0 {
                RED
            } else {
                WHITE
            },
        );
    }

    if let Some((slot, all)) = carried(gui, strings, world, &[]) {
        // The scroll rises with what the place holds; a whole stack sounds plain.
        let filled = world
            .inventory()
            .slots
            .get(usize::from(slot))
            .and_then(Option::as_ref)
            .and_then(|(item, _)| registry::item_of(item))
            .and_then(|item| {
                bundle
                    .slots
                    .iter()
                    .zip(state.counts)
                    .find(|&(&(wanted, need), count)| wanted == item.number && count < need)
            })
            .map(|(&(_, need), count)| f32::from(count + 1) / f32::from(need));

        if let Some(filled) = filled {
            gui.play(cues::donation(if all {
                1.0
            } else {
                DONATION_PITCH + filled / 2.0
            }));
        }

        orders.push(Order::Menu(MenuAction::Donate {
            bundle: number,
            slot,
            all,
        }));
    }

    true
}
