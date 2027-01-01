use super::{BETWEEN, FADE, RAIN, SNOW, Spell, WEATHERS, region};
use crate::tests::gathering::world;
use crate::vec2;

const NEVER: f32 = 1.0e9;

#[test]
fn a_spell_breaks_out_when_its_countdown_ends_and_arms_the_next() {
    let (mut world, _) = world(Vec::new());
    let mut timers = [NEVER; WEATHERS];

    timers[SNOW] = 2.0;
    world.set_weather_timers(timers);
    world.run_weather();
    assert!(world.sky.spells[SNOW].is_none());

    world.run_weather();

    let spell = world.sky.spells[SNOW].unwrap();

    assert_eq!(spell.strength, 0.0);
    assert!((-10.0..=-5.0).contains(&spell.rate), "{}", spell.rate);
    assert!(world.sky.spells[RAIN].is_none());

    world.run_weather();
    assert_eq!(world.sky.spells[SNOW].unwrap().strength, FADE);
    assert!(world.scene().weather[SNOW].is_some());

    world.sky.spells[SNOW] = Some(Spell { left: 1, ..spell });
    world.run_weather();

    assert!(world.sky.spells[SNOW].is_none());
    assert!(world.sky.timers[SNOW] >= BETWEEN.0 as f32);
}

#[test]
fn a_saved_countdown_of_nothing_starts_a_spell_at_once() {
    let (mut world, _) = world(Vec::new());

    world.set_weather_timers([NEVER, NEVER, 0.0, f32::NAN]);
    world.run_weather();

    assert!(world.sky.spells[RAIN].is_some());
    // A countdown that is no number counts as none.
    assert!(world.sky.spells[3].is_some());
    assert!(world.sky.spells[SNOW].is_none());
}

#[test]
fn the_weathers_lie_in_strips_two_lands_wide() {
    let size = vec2(1344.0, 1344.0);

    assert_eq!(region(SNOW, size).1, vec2(1344.0, 384.0));
    assert_eq!(region(RAIN, size), (vec2(0.0, 384.0), vec2(960.0, 960.0)));
}
