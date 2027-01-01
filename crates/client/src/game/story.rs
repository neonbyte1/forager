//! What the game's frame does for the story: people, fading things and the end of
//! a timed run.

use forager_assets::Assets;
use forager_sim::{Line, Object, PlayerId, Speech, World};
use macroquad::prelude::*;

use super::{BLINK_TICKS, FROZEN_TINT, HURT_TINT};
use crate::gui::{self, Align, Face, Gui, faded};
use crate::hud::CHALK;
use crate::input::{self, action};
use crate::lui;
use crate::scenery::Scenery;
use crate::session::{Shown, Told};
use crate::story::{StoryUi, museum};
use crate::strings::Strings;

const DANCE_SPRITE: &str = "sprHopFrogDance";
const PEOPLE_FRAMES_PER_SECOND: f64 = 15.0;

/// `dialoguePlayer9`, said at a machine one cannot pay.
pub fn poor(player: usize) -> Told {
    Told::Speech(
        player,
        Speech {
            to: PlayerId::from_number(0),
            speaker: None,
            lines: vec![Line::Key("dialoguePlayer9".to_owned())],
            question: None,
        },
    )
}

/// People, whoever they face, and whatever fades. `true` if that was it.
pub fn draw_person(
    scenery: &mut Scenery,
    assets: &mut Assets,
    (object, alpha, dancing): (&Object, f32, bool),
    (world, story): (&World, &StoryUi),
    (shift, view, scale, now): (Vec2, Rect, f32, f64),
) -> bool {
    let person = World::npc_of(object).is_some();
    let picture = museum::picture(world, object);
    let finished = object.name == "objMuseum" && world.museum_done();

    if !person && picture.is_none() && !finished && alpha >= 1.0 {
        return false;
    }

    let mut shown = object.clone();

    if let Some(picture) = picture {
        shown.frame = picture;
    }

    if finished {
        shown.frame = 1;
    }

    if dancing {
        shown.sprite = Some(DANCE_SPRITE.to_owned());
    }

    if shown.sprite.is_some() {
        scenery.require(assets, &shown);
    }

    let Some(animation) = scenery.animation(&shown) else {
        return false;
    };
    let frame = if person {
        (now * PEOPLE_FRAMES_PER_SECOND) as usize
    } else {
        shown.frame.into()
    };

    animation.draw(
        frame,
        shown.position + shift - view.point(),
        scale,
        story.looks.turned(object.id),
        faded(WHITE, alpha),
    );

    true
}

/// The hurt and frozen colours, without the one that tells players apart.
pub fn unharmed(player: &Shown) -> Color {
    if player.frozen > 0 {
        FROZEN_TINT
    } else if player.safe > 0 && (player.safe / BLINK_TICKS) % 2 == 1 {
        HURT_TINT
    } else {
        WHITE
    }
}

/// `objLeaderboardDisplay`: the run of a timed mode is over. Without Steam there
/// is no list to show. `true` once left.
pub fn end_screen(gui: &mut Gui<'_>, strings: &Strings, world: &World) -> bool {
    let size = gui::size();
    let seconds = world.clock().run() / 60;

    gui.rect(lui::screen(), faded(BLACK, 0.75));

    for (text, down) in [
        (strings.get("uiFinished").to_owned(), 100.0),
        (
            format!(
                "{:02}:{:02}:{:02}",
                seconds / 3600,
                seconds / 60 % 60,
                seconds % 60
            ),
            180.0,
        ),
        (strings.get("uiExit").to_owned(), size.y - 60.0),
    ] {
        gui.text(
            Face::Menu,
            &text,
            vec2(size.x * 0.5, down),
            2.0,
            Align::Centre,
            CHALK,
        );
    }

    let controls = input::menu();

    controls.pressed(action::MENU) || is_key_pressed(KeyCode::Escape) || gui::clicked()
}
