//! Player settings (volume, window, effects, controls), saved per player in
//! `data/settings.json`, separate from the game content in game.json.

use crate::data::{load_json, save_json};
use macroquad::prelude::KeyCode;
use serde::{Deserialize, Serialize};
use std::cell::RefCell;

pub const SETTINGS_FILE: &str = "data/settings.json";

/// Remappable keyboard actions.
pub const ACTIONS: [&str; 6] = ["Confirm", "Back", "Items", "Map", "Code", "Run"];

#[derive(Clone, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Settings {
    pub music: f32,
    pub sfx: f32,
    /// multiplies the text speed
    pub text_speed: f32,
    pub fullscreen: bool,
    /// window size as a multiple of 800x600
    pub scale: f32,
    pub crt: bool,
    pub shake: bool,
    pub timer: bool,
    pub check_updates: bool,
    /// swap the controller's A and B buttons
    pub swap_ab: bool,
    /// key names for ACTIONS, in order
    pub keys: Vec<String>,
}

impl Default for Settings {
    fn default() -> Self {
        Self {
            music: 1.0,
            sfx: 1.0,
            text_speed: 1.0,
            fullscreen: false,
            scale: 1.0,
            crt: false,
            shake: true,
            timer: false,
            check_updates: true,
            swap_ab: false,
            keys: ["Z", "X", "C", "M", "I", "LeftShift"].iter().map(|s| s.to_string()).collect(),
        }
    }
}

thread_local! {
    static CUR: RefCell<Settings> = RefCell::new(Settings::default());
}

pub fn get() -> Settings {
    CUR.with(|c| c.borrow().clone())
}

pub fn set(s: Settings) {
    CUR.with(|c| *c.borrow_mut() = s);
}

pub fn load() -> Settings {
    let mut s: Settings = load_json(SETTINGS_FILE).unwrap_or_default();
    s.keys.resize(ACTIONS.len(), String::new());
    for (i, k) in s.keys.iter_mut().enumerate() {
        if key_from_name(k).is_none() {
            *k = Settings::default().keys[i].clone();
        }
    }
    set(s.clone());
    s
}

pub fn save(s: &Settings) {
    let _ = save_json(SETTINGS_FILE, s);
    set(s.clone());
}

/// The key bound to action `i` (see ACTIONS).
pub fn key(i: usize) -> KeyCode {
    CUR.with(|c| c.borrow().keys.get(i).and_then(|k| key_from_name(k))).unwrap_or(KeyCode::Unknown)
}

pub fn text_mul() -> f32 {
    CUR.with(|c| c.borrow().text_speed.clamp(0.25, 4.0))
}

const KEYS: [(&str, KeyCode); 52] = [
    ("A", KeyCode::A), ("B", KeyCode::B), ("C", KeyCode::C), ("D", KeyCode::D), ("E", KeyCode::E),
    ("F", KeyCode::F), ("G", KeyCode::G), ("H", KeyCode::H), ("I", KeyCode::I), ("J", KeyCode::J),
    ("K", KeyCode::K), ("L", KeyCode::L), ("M", KeyCode::M), ("N", KeyCode::N), ("O", KeyCode::O),
    ("P", KeyCode::P), ("Q", KeyCode::Q), ("R", KeyCode::R), ("S", KeyCode::S), ("T", KeyCode::T),
    ("U", KeyCode::U), ("V", KeyCode::V), ("W", KeyCode::W), ("X", KeyCode::X), ("Y", KeyCode::Y),
    ("Z", KeyCode::Z), ("0", KeyCode::Key0), ("1", KeyCode::Key1), ("2", KeyCode::Key2), ("3", KeyCode::Key3),
    ("4", KeyCode::Key4), ("5", KeyCode::Key5), ("6", KeyCode::Key6), ("7", KeyCode::Key7), ("8", KeyCode::Key8),
    ("9", KeyCode::Key9), ("Space", KeyCode::Space), ("Enter", KeyCode::Enter), ("Tab", KeyCode::Tab),
    ("LeftShift", KeyCode::LeftShift), ("RightShift", KeyCode::RightShift), ("LeftControl", KeyCode::LeftControl),
    ("RightControl", KeyCode::RightControl), ("LeftAlt", KeyCode::LeftAlt), ("Backspace", KeyCode::Backspace),
    ("Comma", KeyCode::Comma), ("Period", KeyCode::Period), ("Slash", KeyCode::Slash), ("Semicolon", KeyCode::Semicolon),
    ("Quote", KeyCode::Apostrophe), ("LeftBracket", KeyCode::LeftBracket), ("RightBracket", KeyCode::RightBracket),
];

pub fn key_from_name(n: &str) -> Option<KeyCode> {
    KEYS.iter().find(|(k, _)| *k == n).map(|(_, c)| *c)
}

pub fn key_name(c: KeyCode) -> Option<&'static str> {
    KEYS.iter().find(|(_, k)| *k == c).map(|(n, _)| *n)
}
