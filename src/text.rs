//! Text helpers: word wrapping, boxes, and the typewriter dialogue box.

use macroquad::prelude::*;

pub fn col(c: [f32; 3]) -> Color {
    Color::new(c[0], c[1], c[2], 1.0)
}

// ---- input: keyboard and game controller (see pad.rs) ----

use crate::pad::{self, P};

use crate::settings;

/// The controller's confirm and back buttons (swappable in settings).
fn pad_ab() -> (P, P) {
    if settings::get().swap_ab { (P::B, P::A) } else { (P::A, P::B) }
}

/// Confirm key (Z by default) / Enter, or A / Start
pub fn confirm() -> bool {
    is_key_pressed(settings::key(0)) || is_key_pressed(KeyCode::Enter) || pad::pressed(pad_ab().0) || pad::pressed(P::Start)
}
/// Back key (X by default) / Backspace, or B
pub fn cancel() -> bool {
    is_key_pressed(settings::key(1)) || is_key_pressed(KeyCode::Backspace) || pad::pressed(pad_ab().1)
}
pub fn pressed_up() -> bool {
    is_key_pressed(KeyCode::Up) || is_key_pressed(KeyCode::W) || pad::pressed(P::Up)
}
pub fn pressed_down() -> bool {
    is_key_pressed(KeyCode::Down) || is_key_pressed(KeyCode::S) || pad::pressed(P::Down)
}
pub fn pressed_left() -> bool {
    is_key_pressed(KeyCode::Left) || is_key_pressed(KeyCode::A) || pad::pressed(P::Left)
}
pub fn pressed_right() -> bool {
    is_key_pressed(KeyCode::Right) || is_key_pressed(KeyCode::D) || pad::pressed(P::Right)
}
/// C, or X on a controller
pub fn pressed_items() -> bool {
    is_key_pressed(settings::key(2)) || pad::pressed(P::X)
}
/// M, or Y on a controller
pub fn pressed_map() -> bool {
    is_key_pressed(settings::key(3)) || pad::pressed(P::Y)
}
/// I, or the View button
pub fn pressed_code() -> bool {
    is_key_pressed(settings::key(4)) || pad::pressed(P::View)
}
/// Shift, or RB / RT: run in the world, move slowly in battle
pub fn run_held() -> bool {
    is_key_down(settings::key(5)) || is_key_down(KeyCode::RightShift) || pad::held(P::Run)
}
pub fn move_dir() -> Vec2 {
    let mut d = Vec2::ZERO;
    if is_key_down(KeyCode::Left) || is_key_down(KeyCode::A) {
        d.x -= 1.0;
    }
    if is_key_down(KeyCode::Right) || is_key_down(KeyCode::D) {
        d.x += 1.0;
    }
    if is_key_down(KeyCode::Up) || is_key_down(KeyCode::W) {
        d.y -= 1.0;
    }
    if is_key_down(KeyCode::Down) || is_key_down(KeyCode::S) {
        d.y += 1.0;
    }
    if d != Vec2::ZERO {
        return d.normalize();
    }
    // the stick is analog, so gentle pushes move slower
    pad::move_dir()
}

pub fn wrap(text: &str, max_w: f32, size: u16) -> Vec<String> {
    let mut out = Vec::new();
    for para in text.split('\n') {
        let mut line = String::new();
        for word in para.split_whitespace() {
            let cand = if line.is_empty() { word.to_string() } else { format!("{line} {word}") };
            if !line.is_empty() && measure_text(&cand, None, size, 1.0).width > max_w {
                out.push(std::mem::take(&mut line));
                line = word.to_string();
            } else {
                line = cand;
            }
        }
        out.push(line);
    }
    out
}

/// Draws wrapped text, showing at most `limit` characters (for typewriter effect).
pub fn draw_wrapped(text: &str, x: f32, y: f32, max_w: f32, size: u16, color: Color, limit: usize) {
    let mut remaining = limit;
    for (i, l) in wrap(text, max_w, size).iter().enumerate() {
        if remaining == 0 {
            break;
        }
        let shown: String = l.chars().take(remaining).collect();
        draw_text(&shown, x, y + i as f32 * (size as f32 + 8.0), size as f32, color);
        remaining = remaining.saturating_sub(l.chars().count() + 1);
    }
}

pub fn draw_box(r: Rect) {
    draw_rectangle(r.x, r.y, r.w, r.h, BLACK);
    draw_rectangle_lines(r.x, r.y, r.w, r.h, 4.0, WHITE);
}

pub fn center_text(text: &str, y: f32, size: u16, color: Color) {
    let w = measure_text(text, None, size, 1.0).width;
    // the game draws into a fixed 800x600 canvas, whatever the window size
    draw_text(text, 400.0 - w / 2.0, y, size as f32, color);
}

/// The little diamond "spark" that stands in for the player in battle and menus.
pub fn draw_spark(p: Vec2, r: f32, color: Color) {
    let (t, b, l, rt) = (vec2(p.x, p.y - r), vec2(p.x, p.y + r), vec2(p.x - r, p.y), vec2(p.x + r, p.y));
    draw_triangle(t, l, rt, color);
    draw_triangle(b, l, rt, color);
}

/// Splits "[Name] text" into ("Name", "text").
pub fn split_speaker(line: &str) -> (Option<&str>, &str) {
    if let Some(rest) = line.strip_prefix('[') {
        if let Some(end) = rest.find(']') {
            return (Some(&rest[..end]), rest[end + 1..].trim_start());
        }
    }
    (None, line)
}

pub struct Dialogue {
    /// (speaker, text) per line
    pub lines: Vec<(String, String)>,
    pub idx: usize,
    pub shown: f32,
    /// Story scenes get letterbox bars.
    pub cutscene: bool,
}

impl Dialogue {
    /// `speaker` is the default; any line can override it with "[Name] text".
    pub fn new(speaker: impl Into<String>, lines: Vec<String>) -> Self {
        let def = speaker.into();
        let lines = lines
            .iter()
            .map(|l| {
                let (s, t) = split_speaker(l);
                (s.map_or(def.clone(), str::to_string), t.to_string())
            })
            .collect();
        Self { lines, idx: 0, shown: 0.0, cutscene: false }
    }

    pub fn scene(lines: Vec<String>) -> Self {
        Self { cutscene: true, ..Self::new("", lines) }
    }

    /// Returns true once the last line has been dismissed.
    pub fn update(&mut self, dt: f32, speed: f32) -> bool {
        let Some((_, cur)) = self.lines.get(self.idx) else { return true };
        let total = cur.chars().count() as f32;
        let before = self.shown as usize;
        self.shown = (self.shown + dt * speed * settings::text_mul()).min(total);
        if self.shown as usize > before && cur.chars().nth(before).is_some_and(|c| c.is_alphanumeric()) {
            crate::audio::sfx(crate::audio::Sfx::Blip);
        }
        if cancel() {
            self.shown = total;
        }
        if confirm() {
            if self.shown < total {
                self.shown = total;
            } else {
                self.idx += 1;
                self.shown = 0.0;
                return self.idx >= self.lines.len();
            }
        }
        false
    }

    pub fn draw(&self, time: f32) {
        if self.cutscene {
            draw_rectangle(0.0, 0.0, 800.0, 50.0, BLACK);
        }
        let r = Rect::new(30.0, 420.0, 740.0, 160.0);
        draw_box(r);
        let Some((speaker, l)) = self.lines.get(self.idx) else { return };
        let mut x = r.x + 20.0;
        let mut y = r.y + 34.0;
        if !speaker.is_empty() {
            if speaker == "Mote" {
                // a little portrait for Mote
                let p = vec2(r.x + 48.0, r.y + 80.0);
                draw_mote(p, time, 2.2);
                x += 76.0;
            }
            draw_text(speaker, x, y, 24.0, YELLOW);
            y += 30.0;
        }
        draw_wrapped(l, x, y, r.x + r.w - 20.0 - x, 24, WHITE, self.shown as usize);
        if self.shown as usize >= l.chars().count() && (get_time() * 2.0) as i64 % 2 == 0 {
            draw_spark(vec2(r.x + r.w - 24.0, r.y + r.h - 20.0), 6.0, WHITE);
        }
    }
}

/// Mote, the lantern-moth companion. `s` is the scale.
pub fn draw_mote(p: Vec2, t: f32, s: f32) {
    let flap = (t * 14.0).sin() * 0.5 + 0.5;
    let wing = Color::new(0.95, 0.9, 0.75, 0.85);
    for side in [-1.0, 1.0] {
        let tip = p + vec2(side * (7.0 + 3.0 * flap) * s, -6.0 * s);
        let low = p + vec2(side * (6.0 + 2.0 * flap) * s, 4.0 * s);
        draw_triangle(p, tip, low, wing);
    }
    draw_circle(p.x, p.y + 4.0 * s, 4.5 * s, Color::new(1.0, 0.8, 0.3, 0.35));
    draw_circle(p.x, p.y + 4.0 * s, 2.5 * s, Color::new(1.0, 0.9, 0.5, 1.0));
    draw_ellipse(p.x, p.y, 2.6 * s, 4.5 * s, 0.0, Color::new(0.55, 0.45, 0.35, 1.0));
    draw_circle(p.x, p.y - 4.0 * s, 2.4 * s, Color::new(0.6, 0.5, 0.4, 1.0));
    draw_circle(p.x - 1.0 * s, p.y - 4.3 * s, 0.7 * s, BLACK);
    draw_circle(p.x + 1.0 * s, p.y - 4.3 * s, 0.7 * s, BLACK);
    for side in [-1.0, 1.0] {
        draw_line(p.x, p.y - 6.0 * s, p.x + side * 2.5 * s, p.y - 9.0 * s, 0.6 * s, Color::new(0.6, 0.5, 0.4, 1.0));
    }
}
