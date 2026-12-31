use super::{Action, Choice, Menu, Mode, Screen};

#[test]
fn hosting_leads_through_coop_to_a_slot() {
    let mut menu = Menu::default();

    assert_eq!(menu.choose(Choice::Coop), Action::Stay);
    assert_eq!(menu.choose(Choice::Host), Action::Stay);
    assert_eq!(
        menu.choices(2),
        [Choice::Slot(0), Choice::Slot(1), Choice::Back]
    );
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
