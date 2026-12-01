//! Game controller support (Xbox and most other gamepads) through gilrs.
//!
//! `update()` runs once a frame; the rest of the game asks `pressed()` for
//! "went down this frame" and `held()` for "is down", the same way it asks
//! the keyboard. The left stick also acts as a D-pad for menus.

use gilrs::{Axis, Button, Gilrs};
use macroquad::math::{vec2, Vec2};
use std::cell::RefCell;

#[derive(Clone, Copy)]
pub enum P {
    /// Xbox A
    A = 0,
    /// Xbox B
    B,
    /// Xbox X
    X,
    /// Xbox Y
    Y,
    Up,
    Down,
    Left,
    Right,
    /// RB or RT
    Run,
    Start,
    /// the View (back) button
    View,
}

/// Stick deflection that counts as a menu step, and where it resets.
const STEP_ON: f32 = 0.6;
const STEP_OFF: f32 = 0.35;
const DEADZONE: f32 = 0.2;

struct Pad {
    gilrs: Option<Gilrs>,
    held: u32,
    prev: u32,
    stick: Vec2,
}

thread_local! {
    static PAD: RefCell<Pad> = RefCell::new(Pad {
        gilrs: Gilrs::new().ok(),
        held: 0,
        prev: 0,
        stick: Vec2::ZERO,
    });
}

fn bit(p: P) -> u32 {
    1 << p as u32
}

/// Reads every connected controller. Call once at the start of each frame.
pub fn update() {
    PAD.with(|pad| {
        let mut pad = pad.borrow_mut();
        let pad = &mut *pad;
        pad.prev = pad.held;
        let Some(g) = &mut pad.gilrs else { return };
        while g.next_event().is_some() {}
        let mut held = 0;
        let mut stick = Vec2::ZERO;
        for (_, gp) in g.gamepads() {
            let on = |b: Button| gp.is_pressed(b);
            let mut add = |p: P, down: bool| {
                if down {
                    held |= bit(p);
                }
            };
            add(P::A, on(Button::South));
            add(P::B, on(Button::East));
            add(P::X, on(Button::West));
            add(P::Y, on(Button::North));
            add(P::Start, on(Button::Start));
            add(P::View, on(Button::Select));
            add(P::Run, on(Button::RightTrigger) || on(Button::RightTrigger2));
            add(P::Up, on(Button::DPadUp));
            add(P::Down, on(Button::DPadDown));
            add(P::Left, on(Button::DPadLeft));
            add(P::Right, on(Button::DPadRight));
            let s = vec2(gp.value(Axis::LeftStickX), -gp.value(Axis::LeftStickY));
            if s.length() > stick.length() {
                stick = s;
            }
        }
        // The stick also steps through menus, with a little hysteresis so
        // one push is one step.
        let was = |p: P| pad.prev & bit(p) != 0;
        for (p, v) in [(P::Up, -stick.y), (P::Down, stick.y), (P::Left, -stick.x), (P::Right, stick.x)] {
            let limit = if was(p) { STEP_OFF } else { STEP_ON };
            if v > limit {
                held |= bit(p);
            }
        }
        pad.held = held;
        pad.stick = if stick.length() < DEADZONE { Vec2::ZERO } else { stick };
    });
}

/// Went down this frame.
pub fn pressed(p: P) -> bool {
    PAD.with(|pad| {
        let pad = pad.borrow();
        pad.held & bit(p) != 0 && pad.prev & bit(p) == 0
    })
}

pub fn held(p: P) -> bool {
    PAD.with(|pad| pad.borrow().held & bit(p) != 0)
}

/// Movement from the left stick and D-pad, length up to 1.
pub fn move_dir() -> Vec2 {
    PAD.with(|pad| {
        let pad = pad.borrow();
        let mut d = pad.stick;
        let dpad = |p: P| pad.held & bit(p) != 0;
        if dpad(P::Left) && d.x > -0.5 {
            d.x = -1.0;
        }
        if dpad(P::Right) && d.x < 0.5 {
            d.x = 1.0;
        }
        if dpad(P::Up) && d.y > -0.5 {
            d.y = -1.0;
        }
        if dpad(P::Down) && d.y < 0.5 {
            d.y = 1.0;
        }
        if d.length() > 1.0 { d.normalize() } else { d }
    })
}
