//! Procedurally drawn creatures. Drawing goes through the small `Canvas`
//! trait so the same code draws enemies in the game (macroquad) and in the
//! admin panel's live preview (egui).

use crate::data::EnemyCfg;
use macroquad::math::{vec2, Vec2};
use std::f32::consts::TAU;

pub type Rgba = [f32; 4];

pub trait Canvas {
    fn circle(&mut self, c: Vec2, r: f32, col: Rgba);
    fn rect(&mut self, x: f32, y: f32, w: f32, h: f32, col: Rgba);
    fn rect_lines(&mut self, x: f32, y: f32, w: f32, h: f32, thick: f32, col: Rgba);
    fn line(&mut self, a: Vec2, b: Vec2, thick: f32, col: Rgba);
    fn tri(&mut self, a: Vec2, b: Vec2, c: Vec2, col: Rgba);
    fn ellipse(&mut self, c: Vec2, rx: f32, ry: f32, col: Rgba);
}

/// Draws straight to the macroquad window.
pub struct Mq;

fn mc(c: Rgba) -> macroquad::color::Color {
    macroquad::color::Color::new(c[0], c[1], c[2], c[3])
}

impl Canvas for Mq {
    fn circle(&mut self, c: Vec2, r: f32, col: Rgba) {
        macroquad::shapes::draw_circle(c.x, c.y, r, mc(col));
    }
    fn rect(&mut self, x: f32, y: f32, w: f32, h: f32, col: Rgba) {
        macroquad::shapes::draw_rectangle(x, y, w, h, mc(col));
    }
    fn rect_lines(&mut self, x: f32, y: f32, w: f32, h: f32, thick: f32, col: Rgba) {
        macroquad::shapes::draw_rectangle_lines(x, y, w, h, thick, mc(col));
    }
    fn line(&mut self, a: Vec2, b: Vec2, thick: f32, col: Rgba) {
        macroquad::shapes::draw_line(a.x, a.y, b.x, b.y, thick, mc(col));
    }
    fn tri(&mut self, a: Vec2, b: Vec2, c: Vec2, col: Rgba) {
        macroquad::shapes::draw_triangle(a, b, c, mc(col));
    }
    fn ellipse(&mut self, c: Vec2, rx: f32, ry: f32, col: Rgba) {
        macroquad::shapes::draw_ellipse(c.x, c.y, rx, ry, 0.0, mc(col));
    }
}

fn rgb(c: [f32; 3], a: f32) -> Rgba {
    [c[0], c[1], c[2], a]
}
fn shade(c: [f32; 3], k: f32) -> Rgba {
    [c[0] * k, c[1] * k, c[2] * k, 1.0]
}
const WHITE: Rgba = [1.0, 1.0, 1.0, 1.0];
const BLACK: Rgba = [0.0, 0.0, 0.0, 1.0];

pub fn draw_enemy_mq(e: &EnemyCfg, c: Vec2, t: f32, scale: f32, flash: bool) {
    draw_enemy(&mut Mq, e, c, t, scale, flash);
}

/// `t` drives the idle animation; `scale` 1.0 is battle size.
pub fn draw_enemy(cv: &mut impl Canvas, e: &EnemyCfg, c: Vec2, t: f32, scale: f32, flash: bool) {
    let base = e.color;
    let main = if flash { WHITE } else { rgb(base, 1.0) };
    let dark = shade(base, 0.6);
    let light = [(base[0] + 0.25).min(1.0), (base[1] + 0.25).min(1.0), (base[2] + 0.25).min(1.0), 1.0];
    let r = e.size * scale;
    // idle: bob up and down and "breathe"
    let c = c + vec2(0.0, (t * 2.0).sin() * 4.0 * scale);
    let breath = 1.0 + (t * 2.6).sin() * 0.05;
    let th = |k: f32| (k * scale).max(1.0);
    let spikes = 3 + e.name.len() % 5;

    // ground shadow
    cv.ellipse(c + vec2(0.0, r * 1.25), r * 0.9, r * 0.22, [0.0, 0.0, 0.0, 0.35]);

    if e.is_boss {
        // pulsing aura
        for k in 0..3 {
            let a = 0.05 + 0.04 * ((t * 2.0 + k as f32).sin());
            cv.circle(c, r * (1.25 + k as f32 * 0.12), rgb(base, a.max(0.0)));
        }
    }
    if e.ends_game {
        let g = 0.25 + 0.15 * (t * 3.0).sin();
        let lp = c + vec2(r * 1.1, -r * 0.9);
        cv.line(vec2(c.x + r * 0.6, c.y - r * 0.2), vec2(lp.x, lp.y + r * 0.3), th(3.0), [0.5, 0.5, 0.5, 1.0]);
        cv.circle(lp, r * 0.6, [1.0, 0.8, 0.3, g]);
        cv.rect(lp.x - r * 0.18, lp.y - r * 0.25, r * 0.36, r * 0.5, [1.0, 0.85, 0.4, 1.0]);
    }

    let top; // y of the head top, for the crown
    match e.shape {
        // block: a chunky little golem
        1 => {
            for s in [-1.0, 1.0] {
                cv.rect(c.x + s * r * 0.55 - r * 0.15, c.y - r * 1.15, r * 0.3, r * 0.35, dark);
                let swing = (t * 3.0 + s).sin() * r * 0.12;
                cv.rect(c.x + s * r * 1.0 - r * 0.2, c.y - r * 0.2 + swing, r * 0.4, r * 0.7, dark);
            }
            let h = r * 1.8 * breath;
            cv.rect(c.x - r * 0.9, c.y + r * 0.9 - h, r * 1.8, h, main);
            cv.rect(c.x - r * 0.9, c.y + r * 0.9 - h, r * 1.8, r * 0.25, light);
            cv.rect_lines(c.x - r * 0.9, c.y + r * 0.9 - h, r * 1.8, h, th(3.0), dark);
            top = c.y + r * 0.9 - h;
        }
        // wisp: a flickering flame with a trailing tail
        2 => {
            for i in 0..4 {
                let f = i as f32 + 1.0;
                let p = c + vec2((t * 3.0 + f).sin() * r * 0.2, r * (0.7 + f * 0.35));
                cv.circle(p, r * (0.55 - f * 0.11), rgb(base, 0.7 - f * 0.12));
            }
            let tip = c + vec2((t * 4.0).sin() * r * 0.25, -r * 1.9 * breath);
            cv.tri(tip, c + vec2(-r * 0.85, -r * 0.3), c + vec2(r * 0.85, -r * 0.3), main);
            cv.ellipse(c, r, r * breath, main);
            let flick = c + vec2((t * 5.0).sin() * r * 0.15, -r * 1.1);
            cv.tri(flick + vec2(0.0, -r * 0.5), flick + vec2(-r * 0.25, r * 0.2), flick + vec2(r * 0.25, r * 0.2), light);
            top = c.y - r * 0.85;
        }
        // shell: a domed critter on little legs
        3 => {
            for i in 0..4 {
                let x = c.x - r * 0.75 + i as f32 * r * 0.5;
                let kick = (t * 6.0 + i as f32).sin() * r * 0.1;
                cv.line(vec2(x, c.y + r * 0.3), vec2(x + kick, c.y + r * 1.05), th(3.0), dark);
            }
            cv.ellipse(c, r * 1.3, r * 0.85 * breath, main);
            cv.ellipse(c + vec2(-r * 0.3, -r * 0.4), r * 0.45, r * 0.18, light);
            for i in -1..=1 {
                let x = c.x + i as f32 * r * 0.45;
                cv.line(vec2(x, c.y - r * 0.75), vec2(x * 0.9 + c.x * 0.1, c.y + r * 0.6), th(2.0), dark);
            }
            top = c.y - r * 0.85;
        }
        // skeleton: a tall robed figure with a bone-white skull
        4 => {
            let robe = [0.12, 0.08, 0.18, 1.0];
            let robe_hi = [0.25, 0.16, 0.35, 1.0];
            let bone = if flash { WHITE } else { [0.93, 0.91, 0.86, 1.0] };
            // tattered robe, swaying
            let sway = (t * 1.6).sin() * r * 0.12;
            cv.tri(c + vec2(0.0, -r * 0.6), c + vec2(-r * 1.1 + sway, r * 1.5), c + vec2(r * 1.1 + sway, r * 1.5), robe);
            for k in 0..5 {
                let x = c.x - r * 1.0 + k as f32 * r * 0.5 + sway;
                let len = r * (0.25 + 0.15 * ((t * 3.0 + k as f32).sin() + 1.0));
                cv.tri(vec2(x - r * 0.18, c.y + r * 1.45), vec2(x + r * 0.18, c.y + r * 1.45), vec2(x, c.y + r * 1.45 + len), robe);
            }
            cv.tri(c + vec2(0.0, -r * 0.4), c + vec2(-r * 0.5, r * 0.9), c + vec2(r * 0.5, r * 0.9), robe_hi);
            // ribs and spine showing through
            cv.line(c + vec2(0.0, -r * 0.3), c + vec2(0.0, r * 0.7), th(3.0), bone);
            for k in 0..4 {
                let y = c.y - r * 0.15 + k as f32 * r * 0.2;
                let w = r * (0.42 - k as f32 * 0.06);
                cv.line(vec2(c.x - w, y + r * 0.06), vec2(c.x, y), th(2.5), bone);
                cv.line(vec2(c.x + w, y + r * 0.06), vec2(c.x, y), th(2.5), bone);
            }
            // bony arms raised, fingers spread
            for s in [-1.0f32, 1.0] {
                let sh = c + vec2(s * r * 0.45, -r * 0.35);
                let el = sh + vec2(s * r * 0.55, r * 0.05 + (t * 2.0 + s).sin() * r * 0.1);
                let hand = el + vec2(s * r * 0.35, -r * 0.55 + (t * 2.4 + s).cos() * r * 0.12);
                cv.line(sh, el, th(3.5), bone);
                cv.line(el, hand, th(3.0), bone);
                for f in -1..=1 {
                    let tip = hand + Vec2::from_angle(-1.57 + s * 0.3 + f as f32 * 0.35) * r * 0.22;
                    cv.line(hand, tip, th(1.6), bone);
                }
            }
            // hood and skull
            let skull = c + vec2(0.0, -r * 0.85);
            cv.circle(skull + vec2(0.0, -r * 0.05), r * 0.62, robe);
            cv.ellipse(skull, r * 0.42, r * 0.46, bone);
            cv.rect(skull.x - r * 0.24, skull.y + r * 0.25, r * 0.48, r * 0.2, bone);
            for k in 0..4 {
                let x = skull.x - r * 0.18 + k as f32 * r * 0.12;
                cv.line(vec2(x, skull.y + r * 0.27), vec2(x, skull.y + r * 0.43), th(1.2), BLACK);
            }
            cv.ellipse(skull + vec2(-r * 0.17, -r * 0.04), r * 0.12, r * 0.14, BLACK);
            cv.ellipse(skull + vec2(r * 0.17, -r * 0.04), r * 0.12, r * 0.14, BLACK);
            cv.tri(skull + vec2(-r * 0.05, r * 0.16), skull + vec2(r * 0.05, r * 0.16), skull + vec2(0.0, r * 0.07), BLACK);
            // one violet eye that burns brighter now and then
            let glow = 0.6 + 0.4 * (t * 4.0).sin().abs();
            cv.circle(skull + vec2(r * 0.17, -r * 0.04), r * 0.16, [0.7, 0.3, 1.0, 0.35 * glow]);
            cv.circle(skull + vec2(r * 0.17, -r * 0.04), r * 0.06, [0.85, 0.6, 1.0, glow]);
            return;
        }
        // demon: a winged, horned king wreathed in fire
        5 => {
            let dark = [0.25, 0.03, 0.03, 1.0];
            let crimson = if flash { WHITE } else { [base[0], base[1], base[2], 1.0] };
            let ember = [1.0, 0.55, 0.1, 1.0];
            // flames licking up all around him
            for k in 0..9 {
                let x = c.x - r * 1.6 + k as f32 * r * 0.4;
                let h = r * (0.8 + 0.5 * ((t * 7.0 + k as f32 * 1.7).sin() * 0.5 + 0.5));
                cv.tri(vec2(x - r * 0.22, c.y + r * 1.4), vec2(x + r * 0.22, c.y + r * 1.4), vec2(x + (t * 5.0 + k as f32).sin() * r * 0.1, c.y + r * 1.4 - h), [1.0, 0.3 + 0.2 * (k % 2) as f32, 0.05, 0.55]);
            }
            // great ragged wings, slowly beating
            let beat = (t * 1.8).sin() * r * 0.15;
            for s in [-1.0f32, 1.0] {
                let root = c + vec2(s * r * 0.3, -r * 0.4);
                let tip = c + vec2(s * r * 1.9, -r * 1.3 - beat);
                let low = c + vec2(s * r * 1.6, r * 0.6 + beat * 0.5);
                cv.tri(root, tip, low, dark);
                for k in 1..4 {
                    let f = k as f32 / 4.0;
                    cv.line(root, tip + (low - tip) * f, th(2.0), [0.5, 0.08, 0.05, 1.0]);
                }
            }
            // robed body
            cv.tri(c + vec2(0.0, -r * 0.7), c + vec2(-r * 0.95, r * 1.45), c + vec2(r * 0.95, r * 1.45), crimson);
            cv.tri(c + vec2(0.0, -r * 0.2), c + vec2(-r * 0.45, r * 1.45), c + vec2(r * 0.45, r * 1.45), dark);
            // head and horns
            let head = c + vec2(0.0, -r * 0.85);
            for s in [-1.0f32, 1.0] {
                cv.tri(head + vec2(s * r * 0.25, -r * 0.2), head + vec2(s * r * 0.45, -r * 0.05), head + vec2(s * r * 0.75, -r * 0.95), [0.15, 0.1, 0.1, 1.0]);
            }
            cv.circle(head, r * 0.42, [0.35, 0.05, 0.04, 1.0]);
            // burning eyes
            let glow = 0.7 + 0.3 * (t * 6.0).sin().abs();
            for s in [-1.0f32, 1.0] {
                let e = head + vec2(s * r * 0.16, -r * 0.02);
                cv.circle(e, r * 0.12, [1.0, 0.6, 0.1, 0.4 * glow]);
                cv.ellipse(e, r * 0.08, r * 0.045, [1.0, 0.9, 0.3, glow]);
            }
            cv.line(head + vec2(-r * 0.15, r * 0.22), head + vec2(r * 0.15, r * 0.22), th(2.5), [0.1, 0.0, 0.0, 1.0]);
            // a crown of fire
            for k in 0..5 {
                let x = head.x - r * 0.36 + k as f32 * r * 0.18;
                let h = r * (0.35 + 0.15 * (t * 9.0 + k as f32 * 2.1).sin().abs());
                cv.tri(vec2(x - r * 0.09, head.y - r * 0.35), vec2(x + r * 0.09, head.y - r * 0.35), vec2(x, head.y - r * 0.35 - h), ember);
            }
            return;
        }
        // hooded: Samiel, a tall pale cloak with a tally-marked staff
        6 => {
            let cloak = if flash { WHITE } else { [base[0], base[1], base[2], 1.0] };
            let fold = shade(base, 0.7);
            let void = [0.04, 0.04, 0.07, 1.0];
            let sway = (t * 1.2).sin() * r * 0.05;
            // the staff, leaning against him, notched all the way down
            let top_s = c + vec2(r * 0.85 + sway, -r * 1.35);
            let bot_s = c + vec2(r * 1.0, r * 1.4);
            cv.line(top_s, bot_s, th(4.0), [0.45, 0.38, 0.3, 1.0]);
            for k in 0..9 {
                let p = top_s + (bot_s - top_s) * (0.12 + k as f32 * 0.09);
                let glow = 0.5 + 0.5 * ((t * 2.0 - k as f32 * 0.6).sin() * 0.5 + 0.5);
                cv.line(p + vec2(-r * 0.09, 0.0), p + vec2(r * 0.09, -r * 0.03), th(1.5), [0.75, 0.85, 1.0, glow]);
            }
            // the cloak, ragged at the hem
            cv.tri(c + vec2(sway, -r * 1.2), c + vec2(-r * 0.95, r * 1.35), c + vec2(r * 0.95, r * 1.35), cloak);
            cv.tri(c + vec2(sway, -r * 0.5), c + vec2(-r * 0.4, r * 1.35), c + vec2(r * 0.4, r * 1.35), fold);
            for k in 0..6 {
                let x = c.x - r * 0.95 + k as f32 * r * 0.38;
                cv.tri(vec2(x, c.y + r * 1.3), vec2(x + r * 0.38, c.y + r * 1.3), vec2(x + r * 0.19, c.y + r * (1.5 + 0.08 * (t * 3.0 + k as f32).sin())), cloak);
            }
            // a hand on the staff
            cv.circle(c + vec2(r * 0.88, r * 0.05), r * 0.11, [0.85, 0.85, 0.9, 1.0]);
            // the hood: deep and dark, with two pinpoint lights
            let head = c + vec2(sway, -r * 0.85);
            cv.circle(head, r * 0.5, cloak);
            cv.ellipse(head + vec2(0.0, r * 0.08), r * 0.33, r * 0.36, void);
            let blink = (t * 0.5).rem_euclid(5.0) < 0.12;
            if !blink {
                for sx in [-1.0f32, 1.0] {
                    let e = head + vec2(sx * r * 0.13, r * 0.02);
                    cv.circle(e, r * 0.07, [0.6, 0.8, 1.0, 0.35]);
                    cv.circle(e, r * 0.035, WHITE);
                }
            }
            return;
        }
        // blob: round body ringed with bobbles
        _ => {
            for i in 0..spikes * 2 {
                let a = i as f32 / (spikes * 2) as f32 * TAU + t * 0.4;
                let p = c + Vec2::from_angle(a) * r * 1.1;
                cv.circle(p, r * (0.28 + 0.04 * (t * 3.0 + i as f32).sin()), dark);
            }
            cv.ellipse(c, r * (2.0 - breath), r * breath, main);
            cv.circle(c + vec2(-r * 0.35, -r * 0.45), r * 0.2, light);
            top = c.y - r * 1.1;
        }
    }

    // eyes, with an occasional blink
    let ey = c.y - r * 0.15;
    let blink = (t * 0.7 + e.name.len() as f32).rem_euclid(4.0) < 0.1;
    for s in [-1.0, 1.0] {
        let ex = c.x + s * r * 0.35;
        if blink {
            cv.line(vec2(ex - r * 0.18, ey), vec2(ex + r * 0.18, ey), th(3.0), BLACK);
        } else {
            cv.circle(vec2(ex, ey), r * 0.2, WHITE);
            cv.circle(vec2(ex + t.sin() * r * 0.06, ey), r * 0.1, BLACK);
        }
    }
    let smile = (t * 1.3).sin() * r * 0.05;
    cv.line(vec2(c.x - r * 0.25, c.y + r * 0.4), vec2(c.x, c.y + r * 0.45 + smile), th(3.0), BLACK);
    cv.line(vec2(c.x, c.y + r * 0.45 + smile), vec2(c.x + r * 0.25, c.y + r * 0.4), th(3.0), BLACK);

    // area bosses wear a little crown
    if e.is_boss && !e.ends_game {
        let gold = [1.0, 0.85, 0.3, 1.0];
        let y = top - r * 0.1;
        cv.rect(c.x - r * 0.4, y - r * 0.15, r * 0.8, r * 0.18, gold);
        for k in 0..3 {
            let x = c.x - r * 0.4 + k as f32 * r * 0.4;
            cv.tri(vec2(x - r * 0.12, y - r * 0.14), vec2(x + r * 0.12, y - r * 0.14), vec2(x, y - r * 0.45), gold);
        }
        cv.circle(vec2(c.x, y - r * 0.06), r * 0.06, [0.9, 0.2, 0.3, 1.0]);
    }
}
