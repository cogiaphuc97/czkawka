//! Bundles the Inter variable font and registers it with the text system.
//!
//! Inter is licensed under the SIL Open Font License 1.1; the license text sits
//! next to the font file in `assets/fonts/LICENSE-Inter.txt`.

use std::borrow::Cow;

use gpui_kit::App;

/// Family name stored inside the font file. It differs from the file name.
pub const FONT_FAMILY: &str = "Inter Variable";

static INTER: &[u8] = include_bytes!("../assets/fonts/InterVariable.ttf");

/// Registers the bundled font. Call it before the first window opens.
pub fn install(cx: &App) {
    if let Err(error) = cx.text_system().add_fonts(vec![Cow::Borrowed(INTER)]) {
        log::error!("Failed to register the bundled Inter font: {error}");
    }
}
