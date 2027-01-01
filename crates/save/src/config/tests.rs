use super::{Config, Device, Secret, Secrets, UNBOUND, default_bindings, option};
use crate::gm::{self, Datum};

/// A `config.txt` with the given options and no bindings.
fn file(version: &str, options: &[Datum]) -> String {
    let text = |text: &str| Datum::Text(text.to_owned());
    let map = gm::write_map(&[
        (text("options"), text(&gm::write_list(options))),
        (text("totalFeats"), Datum::Real(27.0)),
    ]);

    format!("{{ \"mvc\": \"{version}\", \"config\": \"{map}\" }}")
}

fn written_options(config: &Config) -> Vec<Datum> {
    let file: serde_json::Value = serde_json::from_str(&config.write()).unwrap();
    let map = gm::read_map(file["config"].as_str().unwrap()).unwrap();
    let list = map
        .iter()
        .find(|(key, _)| key.text() == Some("options"))
        .unwrap();

    gm::read_list(list.1.text().unwrap()).unwrap()
}

fn changed() -> Config {
    let mut config = Config::new("english");

    config.set_text(option::LANGUAGE, "thai");
    config.set_number(option::SOUND, 0.3);
    config.set_number(option::INPUT, 2.0);
    config.set_text(option::TOAST, "new only");
    config.total_feats = 27.0;
    config.reassign(Device::Keyboard, 17, false, 70);
    config.reassign(Device::Gamepad, 9, true, 32776);

    config
}

#[test]
fn a_config_is_read_back_as_it_was_written() {
    let config = changed();
    let read = Config::parse(&config.write(), "english").unwrap();

    assert_eq!(read, config);
    assert_eq!(read.write(), config.write());
}

#[test]
fn the_kinds_of_the_original_are_kept() {
    let mut options = vec![Datum::Real(1.0); option::COUNT];

    options[option::LANGUAGE] = Datum::Text("german".to_owned());
    options[option::INPUT] = Datum::Int64(0);

    let mut config = Config::parse(&file("1.2", &options), "english").unwrap();

    config.set_number(option::INPUT, 2.0);

    assert_eq!(config.text(option::LANGUAGE), "german");
    assert_eq!(config.total_feats, 27.0);

    let mut expected = options;

    expected[option::INPUT] = Datum::Int64(2);
    // These three are texts, and numbers there are put right.
    expected[option::TOAST] = Datum::Text("yes".to_owned());
    expected[option::GLYPHS] = Datum::Text("xbox".to_owned());
    expected[option::RANGES] = Datum::Text("yes".to_owned());

    assert_eq!(written_options(&config), expected);
}

#[test]
fn an_older_config_gets_weather_and_zeroes_where_it_is_short() {
    let config = Config::parse(
        &file("1.1", &[Datum::Text("french".to_owned()), Datum::Real(1.0)]),
        "english",
    )
    .unwrap();

    assert_eq!(config.text(option::LANGUAGE), "french");
    assert!(config.flag(option::FULLSCREEN));
    assert!(!config.flag(option::SHAKE));
    assert!(config.flag(option::WEATHER));
    // The original's defaults where there are no bindings.
    assert_eq!(
        *config.bindings(Device::Keyboard),
        default_bindings(Device::Keyboard)
    );
}

#[test]
fn broken_configs_are_refused() {
    let whole = Config::new("english").write();
    let map = |hex: &str| format!("{{ \"config\": \"{hex}\" }}");

    for broken in [
        String::new(),
        "{}".to_owned(),
        whole[..whole.len() / 2].to_owned(),
        map("zz"),
        map("9201000"),
        // A list where the map belongs.
        map(&gm::write_list(&[])),
        // A count that its bytes do not hold.
        map("92010000FFFFFFFF"),
        whole.replace("\\\"1\\\": [", "\\\"1\\\": "),
    ] {
        assert!(Config::parse(&broken, "english").is_err(), "{broken}");
    }
}

#[test]
fn a_rebound_key_leaves_its_old_holder_with_the_previous_one() {
    let mut config = Config::new("english");

    // Dodge takes the key of interact.
    config.reassign(Device::Keyboard, 17, false, 69);

    let bindings = config.bindings(Device::Keyboard);

    assert_eq!(bindings[17], [69, UNBOUND]);
    assert_eq!(bindings[18], [32, UNBOUND]);
    // The tab keys are put back even when the key was theirs.
    assert_eq!(bindings[12], [69, UNBOUND]);
    assert_eq!(bindings[14], [69, UNBOUND]);
    assert_eq!(
        *config.bindings(Device::Gamepad),
        default_bindings(Device::Gamepad)
    );

    config.reset(Device::Keyboard);

    assert_eq!(config, Config::new("english"));
}

#[test]
fn start_and_actions_that_do_not_exist_change_nothing() {
    let mut config = Config::new("english");

    config.reassign(Device::Gamepad, 9, false, 32778);
    config.reassign(Device::Gamepad, 20, false, 32771);

    assert_eq!(config, Config::new("english"));
}

#[test]
fn secrets_are_read_back_and_junk_is_not() {
    let secrets = Secrets::parse(
        "[secrets]\nnumberabbreviations=\"0\"\nhurryUp=\"1\"\nbabyDroids=\"x\"\nunknown=\"1\"\n",
    );

    assert!(!secrets.on(Secret::NumberAbbreviations));
    assert!(secrets.on(Secret::HurryUp));
    assert!(!secrets.on(Secret::BabyDroids));
    assert_eq!(Secrets::parse(&secrets.write()), secrets);
    assert_eq!(Secrets::parse(""), Secrets::default());
}
