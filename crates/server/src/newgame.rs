//! What the files beside `data.win` say about new land.

use forager_assets::Assets;
use forager_sim::Layouts;

/// The layouts of the lands and the words of their signposts, from the files beside
/// `data.win`.
pub fn layouts(assets: &Assets) -> Option<Layouts> {
    let text = assets.companion("data.txt").ok()?;
    let words = assets.companion("local/english.json").ok()?;
    let first = translation(&words, "signpost0")?;
    let second = translation(&words, "signpost1")?;

    Layouts::parse(&text, [&first, &second])
}

/// One entry of a file of translations, a flat object of strings.
fn translation(json: &str, key: &str) -> Option<String> {
    let after = &json[json.find(&format!("\"{key}\""))? + key.len() + 2..];
    let value = after.trim_start().strip_prefix(':')?.trim_start();
    let mut characters = value.strip_prefix('"')?.chars();
    let mut text = String::new();

    loop {
        match characters.next()? {
            '"' => return Some(text),
            '\\' => text.push(match characters.next()? {
                'n' => '\n',
                other => other,
            }),
            other => text.push(other),
        }
    }
}
