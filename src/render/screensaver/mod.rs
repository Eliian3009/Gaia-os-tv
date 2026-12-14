//! GAIA-TV OS — Modes d'écran de veille (`slate`, `oled`, `slideshow`, Lot 10.1)

pub mod oled;
pub mod slate;
pub mod slideshow;

pub use oled::render_oled_clock_screensaver;
pub use slate::{
    render_chalkboard_detail_card, render_chalkboard_left_column, render_interactive_screensaver,
    render_washi_sumie_screensaver, WorldNewsItem, WORLD_TELEMETRY_ITEMS,
};
pub use slideshow::render_photo_slideshow_screensaver;
