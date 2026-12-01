//! Settings and achievements screens.

use crate::audio::{sfx, Sfx};
use crate::settings::{self, Settings, ACTIONS};
use crate::text::*;
use crate::Game;
use macroquad::prelude::*;

pub struct SettingsUi {
    pub sel: usize,
    /// waiting for a key to bind to this action
    pub capture: Option<usize>,
}

const ROWS: usize = 12 + ACTIONS.len();
const SCALES: [f32; 4] = [1.0, 1.25, 1.5, 2.0];

fn onoff(b: bool) -> &'static str {
    if b { "ON" } else { "OFF" }
}

fn row_label(s: &Settings, i: usize) -> (String, String) {
    let pct = |v: f32| format!("{:.0}%", v * 100.0);
    match i {
        0 => ("Music volume".into(), pct(s.music)),
        1 => ("Sound volume".into(), pct(s.sfx)),
        2 => ("Text speed".into(), format!("{:.2}x", s.text_speed)),
        3 => ("Fullscreen".into(), onoff(s.fullscreen).into()),
        4 => ("Window size".into(), format!("{}x{}", (800.0 * s.scale) as i32, (600.0 * s.scale) as i32)),
        5 => ("CRT scanlines".into(), onoff(s.crt).into()),
        6 => ("Screen shake".into(), onoff(s.shake).into()),
        7 => ("Speedrun timer".into(), onoff(s.timer).into()),
        8 => ("Check for updates".into(), onoff(s.check_updates).into()),
        9 => ("Controller: swap A/B".into(), onoff(s.swap_ab).into()),
        i if (10..10 + ACTIONS.len()).contains(&i) => {
            let a = i - 10;
            (format!("Key: {}", ACTIONS[a]), s.keys[a].clone())
        }
        i if i == 10 + ACTIONS.len() => ("Reset to defaults".into(), String::new()),
        _ => ("Back".into(), String::new()),
    }
}

impl Game {
    pub fn open_settings(&mut self) {
        self.settings_ui = Some(SettingsUi { sel: 0, capture: None });
        sfx(Sfx::Select);
    }

    pub fn update_settings(&mut self) {
        let Some(ui) = &mut self.settings_ui else { return };
        let mut s = self.settings.clone();
        if let Some(a) = ui.capture {
            if let Some(k) = get_last_key_pressed() {
                if k != KeyCode::Escape {
                    if let Some(name) = settings::key_name(k) {
                        s.keys[a] = name.to_string();
                        sfx(Sfx::Select);
                    } else {
                        sfx(Sfx::Deny);
                    }
                }
                ui.capture = None;
            }
        } else {
            if cancel() || is_key_pressed(KeyCode::Escape) {
                self.settings_ui = None;
                sfx(Sfx::Back);
                return;
            }
            if pressed_up() {
                ui.sel = (ui.sel + ROWS - 1) % ROWS;
                sfx(Sfx::Move);
            }
            if pressed_down() {
                ui.sel = (ui.sel + 1) % ROWS;
                sfx(Sfx::Move);
            }
            let dir = if pressed_right() {
                1.0
            } else if pressed_left() {
                -1.0
            } else {
                0.0
            };
            let ok = confirm();
            let clampf = |v: f32, lo: f32, hi: f32| (v * 100.0).round().clamp(lo * 100.0, hi * 100.0) / 100.0;
            match ui.sel {
                0 if dir != 0.0 => s.music = clampf(s.music + dir * 0.1, 0.0, 1.0),
                1 if dir != 0.0 => s.sfx = clampf(s.sfx + dir * 0.1, 0.0, 1.0),
                2 if dir != 0.0 => s.text_speed = clampf(s.text_speed + dir * 0.25, 0.25, 4.0),
                3 if ok || dir != 0.0 => s.fullscreen = !s.fullscreen,
                4 if ok || dir != 0.0 => {
                    let i = SCALES.iter().position(|&x| (x - s.scale).abs() < 0.01).unwrap_or(0);
                    let n = if dir < 0.0 { (i + SCALES.len() - 1) % SCALES.len() } else { (i + 1) % SCALES.len() };
                    s.scale = SCALES[n];
                }
                5 if ok || dir != 0.0 => s.crt = !s.crt,
                6 if ok || dir != 0.0 => s.shake = !s.shake,
                7 if ok || dir != 0.0 => s.timer = !s.timer,
                8 if ok || dir != 0.0 => s.check_updates = !s.check_updates,
                9 if ok || dir != 0.0 => s.swap_ab = !s.swap_ab,
                i if ok && (10..10 + ACTIONS.len()).contains(&i) => {
                    ui.capture = Some(i - 10);
                    // forget keys pressed before the capture started
                    while get_last_key_pressed().is_some() {}
                }
                i if ok && i == 10 + ACTIONS.len() => {
                    s = Settings::default();
                    sfx(Sfx::Save);
                }
                i if ok && i == ROWS - 1 => {
                    self.settings_ui = None;
                    sfx(Sfx::Back);
                }
                _ => {}
            }
        }
        if s != self.settings {
            self.apply_settings(&s);
        }
    }

    /// Saves and applies settings (window size, fullscreen, volumes).
    pub fn apply_settings(&mut self, s: &Settings) {
        let old = self.settings.clone();
        if s.fullscreen != old.fullscreen {
            set_fullscreen(s.fullscreen);
        }
        if (s.scale - old.scale).abs() > 0.01 && !s.fullscreen {
            request_new_screen_size(800.0 * s.scale, 600.0 * s.scale);
        }
        settings::save(s);
        self.settings = s.clone();
    }

    pub fn draw_settings(&self) {
        let Some(ui) = &self.settings_ui else { return };
        draw_rectangle(0.0, 0.0, 800.0, 600.0, Color::new(0.0, 0.0, 0.0, 0.75));
        let r = Rect::new(120.0, 20.0, 560.0, 560.0);
        draw_box(r);
        center_text("SETTINGS", r.y + 38.0, 30, YELLOW);
        let s = &self.settings;
        for i in 0..ROWS {
            let y = r.y + 72.0 + i as f32 * 25.0;
            let (label, value) = row_label(s, i);
            let c = if i == ui.sel { YELLOW } else { WHITE };
            draw_text(&label, r.x + 50.0, y, 22.0, c);
            let value = if ui.capture == Some(i.wrapping_sub(10)) { "press a key...".to_string() } else { value };
            let w = measure_text(&value, None, 22, 1.0).width;
            draw_text(&value, r.x + r.w - 40.0 - w, y, 22.0, if i == ui.sel { YELLOW } else { SKYBLUE });
            if i == ui.sel {
                draw_spark(vec2(r.x + 30.0, y - 7.0), 6.0, SKYBLUE);
            }
        }
        center_text("Up/Down choose   Left/Right change   Z select   X back", r.y + r.h - 16.0, 18, GRAY);
    }

    pub fn draw_achievements(&self) {
        let list = crate::achievements::ALL;
        draw_rectangle(0.0, 0.0, 800.0, 600.0, Color::new(0.0, 0.0, 0.0, 0.8));
        let r = Rect::new(60.0, 20.0, 680.0, 560.0);
        draw_box(r);
        let got = list.iter().filter(|a| self.records.achievements.iter().any(|x| x == a.id)).count();
        center_text(&format!("ACHIEVEMENTS  {got} / {}", list.len()), r.y + 38.0, 28, YELLOW);
        let per = 14;
        let page = self.ach_page.min(list.len().saturating_sub(1) / per);
        for (i, a) in list.iter().enumerate().skip(page * per).take(per) {
            let y = r.y + 78.0 + (i % per) as f32 * 33.0;
            let have = self.records.achievements.iter().any(|x| x == a.id);
            let (name, desc) = if have || !a.secret { (a.name, a.desc) } else { ("???", "A secret achievement.") };
            draw_spark(vec2(r.x + 26.0, y - 7.0), 6.0, if have { GOLD } else { DARKGRAY });
            draw_text(name, r.x + 44.0, y, 22.0, if have { YELLOW } else { GRAY });
            draw_text(desc, r.x + 270.0, y, 18.0, if have { WHITE } else { DARKGRAY });
        }
        let pages = list.len().div_ceil(per);
        center_text(&format!("Page {} / {pages}   Left/Right page   X back", page + 1), r.y + r.h - 16.0, 18, GRAY);
    }
}
