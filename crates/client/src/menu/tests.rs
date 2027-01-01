use super::{Action, Choice, MAIN, Menu, Mode, Screen, Step};

#[test]
fn hosting_leads_through_coop_to_a_slot() {
    let mut menu = Menu::default();

    assert_eq!(menu.choose(Choice::Coop), Action::Stay);
    assert_eq!(menu.choose(Choice::Host), Action::Stay);
    assert_eq!(
        menu.choose(Choice::Slot(1)),
        Action::Start {
            mode: Mode::Host,
            slot: 1
        }
    );
}

#[test]
fn back_goes_up_and_never_quits() {
    let mut menu = Menu::default();

    menu.choose(Choice::Coop);
    menu.choose(Choice::SameScreen);

    for screen in [Screen::Coop, Screen::Main, Screen::Main] {
        assert_eq!(menu.back(), Action::Stay);
        assert_eq!(menu.screen, screen);
    }
}

#[test]
fn joining_needs_a_code() {
    let mut menu = Menu::default();

    menu.choose(Choice::Coop);
    menu.choose(Choice::Join);

    assert_eq!(menu.choose(Choice::Connect), Action::Stay);
    assert!(menu.message.is_some());

    menu.paste(" endpoint\nabc 123\t");

    assert_eq!(
        menu.choose(Choice::Connect),
        Action::Connect("endpointabc123".to_owned())
    );
}

#[test]
fn pasting_nothing_usable_says_so() {
    let mut menu = Menu::default();

    menu.paste("  \n ");

    assert!(menu.code.is_empty() && menu.message.is_some());
}

#[test]
fn a_new_game_takes_a_kind_and_keeps_the_way_it_was_asked_for() {
    let mut menu = Menu::default();

    menu.choose(Choice::Coop);
    menu.choose(Choice::Host);
    menu.choose(Choice::New);

    assert_eq!(menu.choose(Choice::Begin), Action::Stay);

    menu.choose(Choice::Kind(0));
    menu.choose(Choice::Cheats);

    assert_eq!(
        menu.choose(Choice::Begin),
        Action::New {
            mode: Mode::Host,
            game: (0, true)
        }
    );
}

#[test]
fn locked_kinds_cannot_be_chosen_until_enough_feats() {
    let mut menu = Menu {
        feats: 12,
        ..Menu::default()
    };

    menu.choose(Choice::Play);
    menu.choose(Choice::New);
    menu.choose(Choice::Kind(3));

    assert_eq!(menu.choose(Choice::Begin), Action::Stay);

    menu.feats = 13;
    menu.choose(Choice::Kind(3));

    assert_eq!(
        menu.choose(Choice::Begin),
        Action::New {
            mode: Mode::Solo,
            game: (3, false)
        }
    );
}

#[test]
fn a_slot_is_deleted_only_once_confirmed() {
    let mut menu = Menu::default();

    // No slot is shown on the main menu.
    menu.choose(Choice::Delete(0));

    assert_eq!(menu.deleting, None);

    menu.choose(Choice::Play);
    menu.choose(Choice::Delete(1));

    // The question stays until answered.
    assert_eq!(menu.choose(Choice::Slot(0)), Action::Stay);
    assert_eq!(menu.deleting, Some(1));
    assert_eq!(menu.choose(Choice::No), Action::Stay);
    assert_eq!(menu.deleting, None);

    menu.choose(Choice::Delete(1));

    assert_eq!(menu.back(), Action::Stay);
    assert_eq!(
        (menu.deleting, &menu.screen),
        (None, &Screen::Slots(Mode::Solo))
    );

    menu.choose(Choice::Delete(1));

    assert_eq!(menu.choose(Choice::Yes), Action::Delete(1));
    assert_eq!(menu.choose(Choice::Yes), Action::Stay);
}

#[test]
fn the_main_menu_is_walked_as_the_original_walks_it() {
    let menu = Menu::default();
    let from = |choice: Choice, step| {
        let at = MAIN.iter().position(|&other| other == choice).unwrap();

        MAIN[menu.walk(at, MAIN.len(), step)]
    };

    assert_eq!(from(Choice::Play, Step::Down), Choice::Extras);
    assert_eq!(from(Choice::Credits, Step::Down), Choice::Options);
    assert_eq!(from(Choice::Exit, Step::Down), Choice::Play);
    assert_eq!(from(Choice::Coop, Step::Down), Choice::Play);
    assert_eq!(from(Choice::Play, Step::Up), Choice::Coop);
    assert_eq!(from(Choice::Exit, Step::Right), Choice::Coop);
    assert_eq!(from(Choice::Coop, Step::Left), Choice::Exit);
    // Sideways leads nowhere from the column, not even from beside the exit.
    assert_eq!(from(Choice::Options, Step::Right), Choice::Options);
    assert_eq!(from(Choice::Play, Step::Left), Choice::Play);
}

#[test]
fn slots_are_walked_up_and_down_and_kinds_sideways() {
    let mut menu = Menu::default();

    menu.choose(Choice::Play);

    assert_eq!(menu.walk(0, 3, Step::Up), 2);
    assert_eq!(menu.walk(2, 3, Step::Down), 0);
    assert_eq!(menu.walk(1, 3, Step::Right), 1);
    assert_eq!(menu.walk(0, 0, Step::Down), 0);

    menu.choose(Choice::New);

    assert_eq!(menu.walk(1, 4, Step::Down), 1);
    assert_eq!(menu.walk(3, 4, Step::Right), 0);

    menu.choose(Choice::Kind(0));

    assert_eq!(menu.walk(0, 2, Step::Down), 1);
    assert_eq!(menu.walk(0, 2, Step::Right), 0);
}
