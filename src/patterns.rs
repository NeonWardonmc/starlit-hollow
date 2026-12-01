//! Custom bullet patterns made in the admin panel's pattern editor. A
//! pattern is a list of emitters that fire together. The same code runs in
//! battles and in the editor's live preview.

use macroquad::math::{vec2, Rect, Vec2};
use macroquad::rand::gen_range;
use serde::{Deserialize, Serialize};
use std::f32::consts::TAU;

pub const EMITTER_KINDS: [&str; 6] = ["ring (closes in)", "aimed (at you)", "rain (from above)", "spiral (from the middle)", "wall (with a gap)", "burst (outward)"];

#[derive(Clone, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct EmitterCfg {
    pub kind: usize,
    /// bullets per shot
    pub count: u32,
    /// pixels per second
    pub speed: f32,
    /// seconds between shots
    pub interval: f32,
    /// degrees per second the aim turns (spiral, burst, ring)
    pub spin: f32,
    /// bullet radius
    pub size: f32,
}

impl Default for EmitterCfg {
    fn default() -> Self {
        Self { kind: 0, count: 12, speed: 90.0, interval: 1.0, spin: 90.0, size: 5.0 }
    }
}

#[derive(Clone, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct PatternCfg {
    pub name: String,
    pub emitters: Vec<EmitterCfg>,
}

impl Default for PatternCfg {
    fn default() -> Self {
        Self { name: "My pattern".into(), emitters: vec![EmitterCfg::default()] }
    }
}

/// A bullet to spawn: position, velocity, size (radius for round ones,
/// width/height for walls) and whether it's round.
pub struct Shot {
    pub pos: Vec2,
    pub vel: Vec2,
    pub size: Vec2,
    pub round: bool,
}

/// Bullets emitter `e` fires at time `t` (seconds into the attack).
pub fn fire(e: &EmitterCfg, t: f32, b: Rect, soul: Vec2) -> Vec<Shot> {
    let c = b.center();
    let n = e.count.clamp(1, 64);
    let spd = e.speed.clamp(10.0, 600.0);
    let r = e.size.clamp(2.0, 20.0);
    let turn = (e.spin * t).to_radians();
    let round = |pos: Vec2, vel: Vec2| Shot { pos, vel, size: vec2(r, r), round: true };
    let mut out = vec![];
    match e.kind {
        // a ring that closes in, with a gap to slip through
        0 => {
            let gap = gen_range(0, n);
            let rad = b.w.max(b.h) * 0.8;
            for i in 0..n {
                if n > 4 && (i + n - gap) % n < 2 {
                    continue;
                }
                let d = Vec2::from_angle(i as f32 / n as f32 * TAU + turn);
                out.push(round(c + d * rad, -d * spd));
            }
        }
        // shots from the edges aimed at the spark
        1 => {
            for _ in 0..n {
                let a = gen_range(0.0, TAU);
                let pos = c + Vec2::from_angle(a) * b.w.max(b.h) * 0.75;
                out.push(round(pos, (soul - pos).normalize_or_zero() * spd));
            }
        }
        // falling from above
        2 => {
            for _ in 0..n {
                out.push(round(vec2(gen_range(b.x, b.x + b.w), b.y - 8.0), vec2(gen_range(-10.0, 10.0), spd)));
            }
        }
        // spinning arms from the middle
        3 => {
            for i in 0..n {
                let d = Vec2::from_angle(turn + i as f32 / n as f32 * TAU);
                out.push(round(c, d * spd));
            }
        }
        // a wall sweeping across, with one gap
        4 => {
            let gap = 46.0;
            let th = 10.0;
            if gen_range(0, 2) == 0 {
                let gx = gen_range(b.x + 8.0, b.x + b.w - gap - 8.0);
                let v = vec2(0.0, spd);
                out.push(Shot { pos: vec2(b.x, b.y - th - 2.0), vel: v, size: vec2(gx - b.x, th), round: false });
                out.push(Shot { pos: vec2(gx + gap, b.y - th - 2.0), vel: v, size: vec2(b.x + b.w - gx - gap, th), round: false });
            } else {
                let gy = gen_range(b.y + 8.0, b.y + b.h - gap - 8.0);
                let v = vec2(spd, 0.0);
                out.push(Shot { pos: vec2(b.x - th - 2.0, b.y), vel: v, size: vec2(th, gy - b.y), round: false });
                out.push(Shot { pos: vec2(b.x - th - 2.0, gy + gap), vel: v, size: vec2(th, b.y + b.h - gy - gap), round: false });
            }
        }
        // bursting outward from a random point
        _ => {
            let at = vec2(gen_range(b.x + 20.0, b.x + b.w - 20.0), gen_range(b.y + 20.0, b.y + b.h - 20.0));
            for i in 0..n {
                let d = Vec2::from_angle(turn + i as f32 / n as f32 * TAU);
                out.push(round(at, d * spd));
            }
        }
    }
    out
}
