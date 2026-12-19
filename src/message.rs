use ratatui::crossterm::event::KeyEvent;
use image::DynamicImage;

use crate::player::PlayerEvent;
use crate::search::Video;

/// Everything the main loop reacts to. Workers, the player and the terminal
/// input thread all send their events through this single channel.
pub enum Message {
    Key(KeyEvent),
    Paste(String),
    Redraw,
    SearchDone {
        generation: u64,
        result: Result<Vec<Video>, String>,
    },
    ThumbDone {
        id: String,
        result: Result<DynamicImage, String>,
    },
    Player(PlayerEvent),
}
