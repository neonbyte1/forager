use super::{LANGUAGES, abbreviated, language_name};

#[test]
fn numbers_keep_four_characters_and_no_trailing_zeros() {
    for (value, shown) in [
        (0, "0"),
        (999, "999"),
        (1_000, "1k"),
        (1_234, "1.23k"),
        (12_500, "12.5k"),
        // Cut, not rounded.
        (999_999, "999k"),
        (100_900, "100k"),
        (1_000_000, "1m"),
        (2_050_000_000, "2.05b"),
        (7_000_000_000_000, "7t"),
    ] {
        assert_eq!(abbreviated(value), shown, "{value}");
    }
}

#[test]
fn every_language_has_a_name_of_its_own() {
    let mut names: Vec<&str> = LANGUAGES.into_iter().map(language_name).collect();

    names.sort_unstable();
    names.dedup();

    assert_eq!(names.len(), LANGUAGES.len());
    // English is the only one named as its file.
    assert_eq!(
        LANGUAGES
            .iter()
            .filter(|&&language| language_name(language) == language)
            .count(),
        1
    );
}
