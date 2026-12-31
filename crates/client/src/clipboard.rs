//! The system clipboard. macroquad's own does not work on current macOS.

/// Kept for as long as the game runs: on Linux what was copied lives in the program
/// that copied it.
pub struct Clipboard(Option<arboard::Clipboard>);

impl Clipboard {
    /// A system without a clipboard gives one that holds nothing.
    pub fn new() -> Self {
        Self(arboard::Clipboard::new().ok())
    }

    pub fn text(&mut self) -> String {
        self.0
            .as_mut()
            .and_then(|clipboard| clipboard.get_text().ok())
            .unwrap_or_default()
    }

    /// Whether the text is now on the clipboard.
    pub fn set(&mut self, text: &str) -> bool {
        self.0
            .as_mut()
            .is_some_and(|clipboard| clipboard.set_text(text).is_ok())
    }
}
