//! Turn-based battles: menu (FIGHT / ACT / ITEM / SPARE), a timing bar for
//! attacks, and a dodge-the-bullets box for the enemy's turn.

use crate::audio::{sfx, Sfx};
use crate::data::*;
use crate::sprite::draw_enemy_mq;
use crate::text::*;
use macroquad::prelude::*;
use macroquad::rand::gen_range;
use std::f32::consts::{PI, TAU};

pub enum Outcome {
    Won { xp: f32, gold: f32 },
    Spared { gold: f32 },
    Died,
    /// escaped with a Smoke Puff
    Fled,
}

#[derive(Clone, Copy, PartialEq)]
enum After {
    Menu,
    EnemyTurn,
    End,
}

enum Phase {
    Menu,
    Act,
    Item,
    Fight { x: f32 },
    Hit { dmg: f32, t: f32 },
    Message { text: String, shown: f32, then: After },
    EnemyTurn { t: f32, dur: f32 },
}

struct Bullet {
    pos: Vec2,
    vel: Vec2,
    /// round: x = radius. rect: full size, pos = top-left
    size: Vec2,
    round: bool,
    life: f32,
    /// turns the velocity (rad/s) for curving shots
    curve: f32,
    /// sideways wobble amplitude for zigzag shots
    wave: f32,
    /// bounces left off the box walls
    bounce: u8,
    /// harmless warning time before a laser fires
    delay: f32,
    age: f32,
}

impl Bullet {
    fn new(pos: Vec2, vel: Vec2, size: Vec2, round: bool) -> Self {
        Self { pos, vel, size, round, life: 6.0, curve: 0.0, wave: 0.0, bounce: 0, delay: 0.0, age: 0.0 }
    }
}

/// Patterns "mixed" cycles through.
const MIXABLE: [usize; 9] = [0, 1, 2, 3, 4, 6, 7, 8, 9];



const TEXT_BOX: Rect = Rect { x: 40.0, y: 250.0, w: 720.0, h: 165.0 };
const SOUL_R: f32 = 5.0;
const BUTTONS: [&str; 4] = ["FIGHT", "ACT", "ITEM", "SPARE"];

pub struct Battle {
    pub enemy: usize,
    pub source: Option<(usize, usize)>,
    pub hp: f32,
    pub mercy: f32,
    phase: Phase,
    sel: usize,
    sub: usize,
    soul: Vec2,
    bullets: Vec<Bullet>,
    spawn_t: f32,
    pattern_t: f32,
    walls: u32,
    turn: u32,
    invuln: f32,
    shake: f32,
    flash: f32,
    box_rect: Rect,
    pending: Option<Outcome>,
    time: f32,
    extra_t: f32,
    /// hits you took this battle (for the "Untouchable" achievement)
    pub hits_taken: u32,
    /// hits still blocked this enemy turn (accessory shield + Star Shield)
    shield: u32,
    extra_shield: u32,
    /// seconds of poison and slow left
    poison: f32,
    slowed: f32,
    /// bosses get serious at half HP or half mercy
    phase2: bool,
    particles: Vec<(Vec2, Vec2, f32, Color)>,
    hurt_flash: f32,
    /// accessory powers, refreshed each frame: guard, swift, charm, regen, shield
    perks: [f32; 5],
    /// timers for custom pattern emitters
    emit_t: Vec<f32>,
    /// the Demon King's fire pillars
    fire_t: f32,
}

fn enemy_of(data: &GameData, i: usize) -> EnemyCfg {
    data.enemies.get(i).cloned().unwrap_or_default()
}

fn msg(text: impl Into<String>, then: After) -> Phase {
    Phase::Message { text: text.into(), shown: 0.0, then }
}

fn lerp_rect(a: Rect, b: Rect, k: f32) -> Rect {
    Rect::new(a.x + (b.x - a.x) * k, a.y + (b.y - a.y) * k, a.w + (b.w - a.w) * k, a.h + (b.h - a.h) * k)
}

impl Battle {
    pub fn new(enemy: usize, source: Option<(usize, usize)>, data: &GameData) -> Self {
        let e = enemy_of(data, enemy);
        Self {
            enemy,
            source,
            hp: e.max_hp,
            mercy: 0.0,
            phase: msg(format!("{} draws near!", e.name), After::Menu),
            sel: 0,
            sub: 0,
            soul: Vec2::ZERO,
            bullets: Vec::new(),
            spawn_t: 0.0,
            pattern_t: 0.0,
            walls: 0,
            turn: 0,
            invuln: 0.0,
            shake: 0.0,
            flash: 0.0,
            box_rect: TEXT_BOX,
            pending: None,
            time: 0.0,
            extra_t: 0.5,
            hits_taken: 0,
            shield: 0,
            extra_shield: 0,
            poison: 0.0,
            slowed: 0.0,
            phase2: false,
            particles: vec![],
            hurt_flash: 0.0,
            perks: [0.0; 5],
            emit_t: vec![],
            fire_t: 1.0,
        }
    }

    /// Marrow caught the admin panel: clear the field and show his warning.
    pub fn caught(&mut self, text: &str) {
        self.bullets.clear();
        self.shake = 1.0;
        self.phase = msg(text, After::Menu);
    }

    pub fn is_boss(&self, data: &GameData) -> bool {
        enemy_of(data, self.enemy).is_boss
    }

    /// Used by the admin panel.
    pub fn force_end(&mut self, data: &GameData, spare: bool) {
        let e = enemy_of(data, self.enemy);
        self.bullets.clear();
        if spare {
            self.pending = Some(Outcome::Spared { gold: e.gold });
            self.phase = msg(format!("{} was spared (admin).", e.name), After::End);
        } else {
            self.hp = 0.0;
            self.pending = Some(Outcome::Won { xp: e.xp, gold: e.gold });
            self.phase = msg(format!("{} was defeated (admin).", e.name), After::End);
        }
    }

    fn target_box(&self, data: &GameData) -> Rect {
        match self.phase {
            Phase::EnemyTurn { .. } => {
                let w = data.battle.box_w.clamp(60.0, 700.0);
                let h = data.battle.box_h.clamp(60.0, 200.0);
                Rect::new(400.0 - w / 2.0, 335.0 - h / 2.0, w, h)
            }
            _ => TEXT_BOX,
        }
    }

    pub fn update(&mut self, dt: f32, data: &GameData, run: &mut RunState, cheats: &Cheats) -> Option<Outcome> {
        let e = enemy_of(data, self.enemy);
        self.time += dt;
        self.shake = (self.shake - dt * 3.0).max(0.0);
        self.flash = (self.flash - dt).max(0.0);
        self.invuln = (self.invuln - dt).max(0.0);
        self.hurt_flash = (self.hurt_flash - dt * 3.0).max(0.0);
        self.perks = [run.perk(data, 1), run.perk(data, 2), run.perk(data, 3), run.perk(data, 4), run.perk(data, 6)];
        for p in &mut self.particles {
            p.0 += p.1 * dt;
            p.1.y += 220.0 * dt;
            p.2 -= dt;
        }
        self.particles.retain(|p| p.2 > 0.0);
        let k = 1.0 - (-dt * 14.0).exp();
        self.box_rect = lerp_rect(self.box_rect, self.target_box(data), k);

        let phase = std::mem::replace(&mut self.phase, Phase::Menu);
        self.phase = match phase {
            Phase::Menu => self.menu(run, &e),
            Phase::Act => self.act_menu(&e),
            Phase::Item => self.item_menu(data, run),
            Phase::Fight { mut x } => {
                let w = TEXT_BOX.w - 40.0;
                x += data.battle.bar_speed * dt;
                if confirm() {
                    let acc = 1.0 - ((x - w / 2.0).abs() / (w / 2.0)).min(1.0);
                    let mut dmg = (run.atk(data) * (0.5 + 1.5 * acc) - e.def).max(1.0).round();
                    if cheats.one_hit {
                        dmg = self.hp.max(1.0);
                    }
                    self.hp -= dmg;
                    sfx(Sfx::Hit);
                    self.burst(vec2(400.0, 138.0), 24, col(e.color));
                    self.shake = 1.0;
                    self.flash = 0.25;
                    Phase::Hit { dmg, t: 0.0 }
                } else if x > w {
                    Phase::Hit { dmg: 0.0, t: 0.0 }
                } else {
                    Phase::Fight { x }
                }
            }
            Phase::Hit { dmg, mut t } => {
                t += dt;
                if t < 1.0 {
                    Phase::Hit { dmg, t }
                } else if self.hp <= 0.0 {
                    self.pending = Some(Outcome::Won { xp: e.xp, gold: e.gold });
                    let text = if e.demon {
                        "Abaddon staggers. For the first time in an age, his fire goes out.\n\"...A million. You broke the unbreakable. Go, star, before I remember how to burn.\"".to_string()
                    } else if e.abyss {
                        "Marrow's bones crack apart... and slowly knit back together.\n\"A hundred thousand. ...You broke me, star.\"".to_string()
                    } else {
                        format!("{} scattered into stardust.\nYou got {} XP and {} gold.", e.name, e.xp, e.gold)
                    };
                    msg(text, After::End)
                } else {
                    self.start_enemy_turn(data)
                }
            }
            Phase::Message { text, mut shown, then } => {
                let total = text.chars().count() as f32;
                shown = (shown + dt * data.battle.text_speed * crate::settings::text_mul()).min(total);
                if cancel() {
                    shown = total;
                }
                if confirm() && shown < total {
                    shown = total;
                } else if confirm() {
                    return self.after_message(then, data);
                }
                Phase::Message { text, shown, then }
            }
            Phase::EnemyTurn { mut t, dur } => {
                t += dt;
                self.move_soul(dt, data);
                // poison stings over time, but never finishes you off
                if self.poison > 0.0 {
                    self.poison -= dt;
                    run.hp = (run.hp - 3.0 * dt).max(1.0_f32.min(run.hp));
                }
                self.slowed = (self.slowed - dt).max(0.0);
                if t > 0.4 && t < dur - 0.3 {
                    self.spawn(dt, &e, data);
                    if e.abyss {
                        self.abyss_extra(dt, &e);
                    }
                }
                self.update_bullets(dt);
                if self.check_hits() && self.invuln <= 0.0 {
                    let guard = self.perks[0];
                    // in the abyss there's barely any breathing room between hits
                    self.invuln = if e.abyss { 0.3 } else { data.player.invuln_time + guard };
                    if self.shield > 0 {
                        self.shield -= 1;
                        sfx(Sfx::Equip);
                        self.burst(self.soul, 10, SKYBLUE);
                    } else {
                        let dmg = (e.atk - run.def(data) * 0.5).max(1.0).round();
                        if !cheats.god {
                            run.hp -= dmg;
                        }
                        self.hits_taken += 1;
                        sfx(Sfx::Hurt);
                        self.shake = 0.5;
                        self.hurt_flash = 1.0;
                        self.burst(self.soul, 12, RED);
                        match e.status {
                            1 => self.poison = 4.0,
                            2 => self.slowed = 3.0,
                            _ => {}
                        }
                    }
                    if run.hp <= 0.0 {
                        run.hp = 0.0;
                        return Some(Outcome::Died);
                    }
                }
                if t >= dur {
                    self.bullets.clear();
                    self.turn += 1;
                    // regen accessories heal after each attack
                    if self.perks[3] > 0.0 {
                        run.hp = (run.hp + self.perks[3]).min(run.max_hp(data));
                    }
                    // surviving enough attacks wins a watched fight
                    if e.survive_turns > 0 && self.turn >= e.survive_turns {
                        self.pending = Some(Outcome::Won { xp: 0.0, gold: 0.0 });
                        let text = if e.demon {
                            "The fire around Abaddon gutters and sinks.\n\"...A thousand. You endured a thousand. Go. Take your light out of my pit.\""
                        } else {
                            "Marrow lowers his hands.\n\"One hundred. ...Enough. No one has ever lasted this long.\""
                        };
                        self.phase = msg(text, After::End);
                        return None;
                    }
                    Phase::Menu
                } else {
                    Phase::EnemyTurn { t, dur }
                }
            }
        };
        None
    }

    fn after_message(&mut self, then: After, data: &GameData) -> Option<Outcome> {
        self.phase = match then {
            After::Menu => Phase::Menu,
            After::EnemyTurn => self.start_enemy_turn(data),
            After::End => return self.pending.take(),
        };
        None
    }

    fn menu(&mut self, run: &RunState, e: &EnemyCfg) -> Phase {
        // bosses get serious halfway through
        if e.is_boss && !e.abyss && !self.phase2 && (self.hp < e.max_hp * 0.5 || self.mercy >= e.mercy_needed * 0.5) {
            self.phase2 = true;
            self.shake = 1.0;
            sfx(Sfx::Encounter);
            return msg(format!("{} is getting serious!\nIts attacks grow faster and fiercer.", e.name), After::Menu);
        }
        if pressed_left() {
            self.sel = (self.sel + 3) % 4;
            sfx(Sfx::Move);
        }
        if pressed_right() {
            self.sel = (self.sel + 1) % 4;
            sfx(Sfx::Move);
        }
        if !confirm() {
            return Phase::Menu;
        }
        sfx(Sfx::Select);
        self.sub = 0;
        match self.sel {
            0 => Phase::Fight { x: 0.0 },
            1 => Phase::Act,
            2 if run.inventory.is_empty() => msg("Your pockets are empty.", After::Menu),
            2 => Phase::Item,
            _ => {
                if self.mercy >= e.mercy_needed {
                    sfx(Sfx::Spare);
                    self.pending = Some(Outcome::Spared { gold: e.gold });
                    msg(format!("You spared {}.\n{}\nYou got {} XP and {} gold.", e.name, e.spare_text, e.xp, e.gold), After::End)
                } else {
                    msg(format!("{} isn't ready to be spared yet.", e.name), After::EnemyTurn)
                }
            }
        }
    }

    fn act_menu(&mut self, e: &EnemyCfg) -> Phase {
        let n = e.acts.len() + 1;
        self.list_nav(n);
        if cancel() {
            sfx(Sfx::Back);
            return Phase::Menu;
        }
        if !confirm() {
            return Phase::Act;
        }
        sfx(Sfx::Select);
        if self.sub == 0 {
            return msg(
                format!("{} - ATK {} DEF {}\n{}", e.name.to_uppercase(), e.atk, e.def, e.flavor),
                After::EnemyTurn,
            );
        }
        let a = &e.acts[self.sub - 1];
        let was_ready = self.mercy >= e.mercy_needed;
        self.mercy += a.mercy + self.perks[2];
        let mut text = a.text.replace("{name}", &e.name);
        if !was_ready && self.mercy >= e.mercy_needed {
            text.push_str(&format!("\n{} seems ready to be spared.", e.name));
        }
        msg(text, After::EnemyTurn)
    }

    fn item_menu(&mut self, data: &GameData, run: &mut RunState) -> Phase {
        let n = run.inventory.len();
        if n == 0 || cancel() {
            sfx(Sfx::Back);
            return Phase::Menu;
        }
        self.sub = self.sub.min(n - 1);
        self.list_nav(n);
        if !confirm() {
            return Phase::Item;
        }
        let id = run.inventory[self.sub];
        let it = data.items.get(id).cloned().unwrap_or_default();
        let boss = self.is_boss(data);
        match it.effect {
            7 if boss => msg("There's no escaping this one!", After::Menu),
            7 => {
                run.inventory.remove(self.sub);
                sfx(Sfx::Door);
                self.pending = Some(Outcome::Fled);
                msg("You vanish in a puff of smoke!", After::End)
            }
            8 => {
                run.inventory.remove(self.sub);
                self.extra_shield += it.power.max(1.0) as u32;
                sfx(Sfx::Equip);
                msg(format!("A shimmering shield surrounds you. It will block {} hits.", self.extra_shield), After::EnemyTurn)
            }
            _ => {
                let text = run.use_item(self.sub, data);
                msg(text, After::EnemyTurn)
            }
        }
    }

    /// Arrow keys over a two-column list.
    fn list_nav(&mut self, n: usize) {
        let before = self.sub;
        if pressed_up() && self.sub >= 2 {
            self.sub -= 2;
        }
        if pressed_down() && self.sub + 2 < n {
            self.sub += 2;
        }
        if pressed_left() && self.sub % 2 == 1 {
            self.sub -= 1;
        }
        if pressed_right() && self.sub % 2 == 0 && self.sub + 1 < n {
            self.sub += 1;
        }
        if self.sub != before {
            sfx(Sfx::Move);
        }
    }

    fn start_enemy_turn(&mut self, data: &GameData) -> Phase {
        self.bullets.clear();
        self.spawn_t = 0.3;
        self.pattern_t = 0.0;
        let h = data.battle.box_h.clamp(60.0, 200.0);
        self.soul = vec2(400.0, 335.0 + h * 0.3);
        let boss = self.is_boss(data);
        // accessory shields refresh each attack; a Star Shield lasts until used
        self.shield = self.perks[4] as u32 + std::mem::take(&mut self.extra_shield);
        Phase::EnemyTurn { t: 0.0, dur: data.battle.enemy_turn_secs + if boss { 2.0 } else { 0.0 } }
    }

    fn move_soul(&mut self, dt: f32, data: &GameData) {
        let slow = if run_held() || is_key_down(KeyCode::X) { 0.5 } else { 1.0 };
        let status = if self.slowed > 0.0 { 0.6 } else { 1.0 };
        self.soul += move_dir() * data.player.soul_speed * slow * status * (1.0 + self.perks[1]) * dt;
        let b = self.box_rect;
        let m = SOUL_R + 4.0;
        self.soul.x = self.soul.x.clamp(b.x + m, b.x + b.w - m);
        self.soul.y = self.soul.y.clamp(b.y + m, b.y + b.h - m);
    }

    fn spawn(&mut self, dt: f32, e: &EnemyCfg, data: &GameData) {
        let ramp = (1.0 + (self.turn as f32 * 0.07).min(0.6)) * if self.phase2 { 1.3 } else { 1.0 };
        let spd = e.bullet_speed * data.battle.difficulty.max(0.05) * ramp;
        let rate = (e.bullet_rate * data.battle.difficulty * ramp).max(0.05);
        let b = self.box_rect;
        let c = b.center();
        self.spawn_t -= dt;
        self.pattern_t += dt;
        let step = self.turn as usize + self.phase2 as usize;
        let mut pat = if e.patterns.is_empty() { e.pattern } else { e.patterns[step % e.patterns.len()] };
        // patterns past the built-in ones are custom ones from the editor
        if let Some(custom) = pat.checked_sub(PATTERNS.len()).and_then(|i| data.custom_patterns.get(i)) {
            if self.emit_t.len() != custom.emitters.len() {
                self.emit_t = vec![0.2; custom.emitters.len()];
            }
            for (i, em) in custom.emitters.iter().enumerate() {
                self.emit_t[i] -= dt;
                while self.emit_t[i] <= 0.0 {
                    self.emit_t[i] += em.interval.max(0.05) / rate;
                    for shot in crate::patterns::fire(em, self.pattern_t, b, self.soul) {
                        self.bullets.push(Bullet::new(shot.pos, shot.vel * spd, shot.size, shot.round));
                    }
                }
            }
            return;
        }
        if pat == 5 || pat >= PATTERNS.len() {
            pat = MIXABLE[self.turn as usize % MIXABLE.len()];
        }
        while self.spawn_t <= 0.0 {
            match pat {
                6 => {
                    // zigzag: wobbling drops
                    self.spawn_t += 0.3 / rate;
                    let mut bl = Bullet::new(vec2(gen_range(b.x, b.x + b.w), b.y - 8.0), vec2(0.0, 110.0 * spd), vec2(5.0, 5.0), true);
                    bl.wave = gen_range(70.0, 110.0) * if gen_range(0, 2) == 0 { 1.0 } else { -1.0 };
                    self.bullets.push(bl);
                }
                7 => {
                    // bounce: shots that ricochet around the box
                    self.spawn_t += 0.9 / rate;
                    let a = gen_range(0.6, 2.5);
                    let mut bl = Bullet::new(vec2(gen_range(b.x + 10.0, b.x + b.w - 10.0), b.y + 6.0), Vec2::from_angle(a) * 120.0 * spd, vec2(6.0, 6.0), true);
                    bl.bounce = 3;
                    bl.life = 5.0;
                    self.bullets.push(bl);
                }
                8 => {
                    // lasers: a warning line, then a beam
                    self.spawn_t += 1.0 / rate;
                    let th = 16.0;
                    let mut bl = if gen_range(0, 2) == 0 {
                        let y = if gen_range(0, 3) == 0 { self.soul.y - th / 2.0 } else { gen_range(b.y, b.y + b.h - th) };
                        Bullet::new(vec2(b.x - 4.0, y), Vec2::ZERO, vec2(b.w + 8.0, th), false)
                    } else {
                        let x = if gen_range(0, 3) == 0 { self.soul.x - th / 2.0 } else { gen_range(b.x, b.x + b.w - th) };
                        Bullet::new(vec2(x, b.y - 4.0), Vec2::ZERO, vec2(th, b.h + 8.0), false)
                    };
                    bl.delay = 0.7;
                    bl.life = 0.7 + 0.35;
                    self.bullets.push(bl);
                }
                9 => {
                    // vortex: a ring that spirals inward
                    self.spawn_t += 1.1 / rate;
                    let n = 7;
                    let off = gen_range(0.0, TAU);
                    let rad = b.w.max(b.h) * 0.75;
                    let dir = if self.walls % 2 == 0 { 1.0 } else { -1.0 };
                    self.walls += 1;
                    for i in 0..n {
                        let a = off + i as f32 / n as f32 * TAU;
                        let p = c + Vec2::from_angle(a) * rad;
                        let inward = -Vec2::from_angle(a) * 55.0 * spd;
                        let tangent = Vec2::from_angle(a + PI / 2.0) * 60.0 * spd * dir;
                        let mut bl = Bullet::new(p, inward + tangent, vec2(5.0, 5.0), true);
                        bl.curve = 0.5 * dir;
                        self.bullets.push(bl);
                    }
                }
                0 => {
                    self.spawn_t += 0.16 / rate;
                    self.push_round(
                        vec2(gen_range(b.x, b.x + b.w), b.y - 8.0),
                        vec2(gen_range(-15.0, 15.0), gen_range(120.0, 170.0) * spd),
                        5.0,
                    );
                }
                1 => {
                    self.spawn_t += 0.45 / rate;
                    let a = gen_range(0.0, TAU);
                    let pos = c + Vec2::from_angle(a) * b.w.max(b.h) * 0.75;
                    let vel = (self.soul - pos).normalize_or_zero() * 170.0 * spd;
                    self.push_round(pos, vel, 6.0);
                }
                2 => {
                    self.spawn_t += 1.3 / rate;
                    let n = 16;
                    let gap = gen_range(0, n);
                    let rad = b.w.max(b.h) * 0.8;
                    for i in 0..n {
                        if (i + n - gap) % n < 3 {
                            continue;
                        }
                        let dir = Vec2::from_angle(i as f32 / n as f32 * TAU);
                        self.push_round(c + dir * rad, -dir * 80.0 * spd, 5.0);
                    }
                }
                3 => {
                    self.spawn_t += 0.08 / rate;
                    let a = self.pattern_t * 2.2;
                    for arm in [a, a + PI] {
                        let dir = Vec2::from_angle(arm);
                        self.push_round(c, dir * 90.0 * spd, 4.5);
                    }
                }
                _ => {
                    self.spawn_t += 1.2 / rate;
                    let gap = 50.0;
                    let th = 10.0;
                    self.walls += 1;
                    if self.walls % 2 == 1 {
                        let gx = gen_range(b.x + 10.0, b.x + b.w - gap - 10.0);
                        let v = vec2(0.0, 100.0 * spd);
                        self.push_rect(vec2(b.x, b.y - th - 2.0), vec2(gx - b.x, th), v);
                        self.push_rect(vec2(gx + gap, b.y - th - 2.0), vec2(b.x + b.w - gx - gap, th), v);
                    } else {
                        let gy = gen_range(b.y + 10.0, b.y + b.h - gap - 10.0);
                        let v = vec2(100.0 * spd, 0.0);
                        self.push_rect(vec2(b.x - th - 2.0, b.y), vec2(th, gy - b.y), v);
                        self.push_rect(vec2(b.x - th - 2.0, gy + gap), vec2(th, b.y + b.h - gy - gap), v);
                    }
                }
            }
        }
    }

    /// Marrow's extra layer: bones that hunt the spark from every side, and
    /// sweeping walls once he gets serious.
    fn abyss_extra(&mut self, dt: f32, e: &EnemyCfg) {
        let b = self.box_rect;
        // the Demon King starts where Marrow ends, and keeps getting hotter
        let heat = if e.demon { 3.0 + (self.turn as f32 / 150.0).min(3.0) } else { 1.0 + (self.turn as f32 / 25.0).min(2.0) };
        if e.demon {
            // pillars of fire that lock onto the spark
            self.fire_t -= dt;
            while self.fire_t <= 0.0 {
                self.fire_t += 1.6 / (heat / 3.0);
                let th = 18.0;
                let mut bl = if gen_range(0, 2) == 0 {
                    Bullet::new(vec2(self.soul.x - th / 2.0, b.y - 4.0), Vec2::ZERO, vec2(th, b.h + 8.0), false)
                } else {
                    Bullet::new(vec2(b.x - 4.0, self.soul.y - th / 2.0), Vec2::ZERO, vec2(b.w + 8.0, th), false)
                };
                bl.delay = 0.55;
                bl.life = 0.55 + 0.3;
                self.bullets.push(bl);
            }
        }
        self.extra_t -= dt;
        while self.extra_t <= 0.0 {
            self.extra_t += 0.28 / heat;
            let a = gen_range(0.0, TAU);
            let pos = b.center() + Vec2::from_angle(a) * b.w.max(b.h) * 0.8;
            let vel = (self.soul - pos).normalize_or_zero() * 210.0 * e.bullet_speed.min(2.5) * (0.9 + heat * 0.1);
            self.push_round(pos, vel, 4.0);
            if (self.turn >= 30 || e.demon) && gen_range(0, 4) == 0 {
                // a bone wall with one gap, from a random side
                let gap = 46.0;
                let th = 10.0;
                if gen_range(0, 2) == 0 {
                    let gx = gen_range(b.x + 8.0, b.x + b.w - gap - 8.0);
                    let v = vec2(0.0, 120.0 * heat);
                    self.push_rect(vec2(b.x, b.y - th - 2.0), vec2(gx - b.x, th), v);
                    self.push_rect(vec2(gx + gap, b.y - th - 2.0), vec2(b.x + b.w - gx - gap, th), v);
                } else {
                    let gy = gen_range(b.y + 8.0, b.y + b.h - gap - 8.0);
                    let v = vec2(-120.0 * heat, 0.0);
                    self.push_rect(vec2(b.x + b.w + 2.0, b.y), vec2(th, gy - b.y), v);
                    self.push_rect(vec2(b.x + b.w + 2.0, gy + gap), vec2(th, b.y + b.h - gy - gap), v);
                }
            }
        }
    }

    /// A burst of sparks for hits, blocks and spares.
    fn burst(&mut self, at: Vec2, n: usize, c: Color) {
        for _ in 0..n {
            let v = Vec2::from_angle(gen_range(0.0, TAU)) * gen_range(60.0, 260.0) - vec2(0.0, 80.0);
            self.particles.push((at, v, gen_range(0.4, 0.9), c));
        }
    }

    fn push_round(&mut self, pos: Vec2, vel: Vec2, r: f32) {
        self.bullets.push(Bullet::new(pos, vel, vec2(r, r), true));
    }
    fn push_rect(&mut self, pos: Vec2, size: Vec2, vel: Vec2) {
        self.bullets.push(Bullet::new(pos, vel, size, false));
    }

    fn update_bullets(&mut self, dt: f32) {
        let b = self.box_rect;
        let area = Rect::new(b.x - 250.0, b.y - 250.0, b.w + 500.0, b.h + 500.0);
        for bl in &mut self.bullets {
            bl.age += dt;
            bl.life -= dt;
            bl.delay = (bl.delay - dt).max(0.0);
            if bl.curve != 0.0 {
                bl.vel = Vec2::from_angle(bl.curve * dt).rotate(bl.vel);
            }
            let side = vec2(-bl.vel.y, bl.vel.x).normalize_or_zero();
            bl.pos += bl.vel * dt + side * (bl.age * 7.0).cos() * bl.wave * dt;
            if bl.bounce > 0 && bl.round {
                let r = bl.size.x;
                if (bl.pos.x < b.x + r && bl.vel.x < 0.0) || (bl.pos.x > b.x + b.w - r && bl.vel.x > 0.0) {
                    bl.vel.x = -bl.vel.x;
                    bl.bounce -= 1;
                }
                if (bl.pos.y < b.y + r && bl.vel.y < 0.0) || (bl.pos.y > b.y + b.h - r && bl.vel.y > 0.0) {
                    bl.vel.y = -bl.vel.y;
                    bl.bounce -= 1;
                }
            }
        }
        self.bullets.retain(|bl| bl.life > 0.0 && area.contains(bl.pos));
    }

    fn check_hits(&self) -> bool {
        self.bullets.iter().filter(|bl| bl.delay <= 0.0).any(|bl| {
            if bl.round {
                bl.pos.distance(self.soul) < bl.size.x + SOUL_R
            } else {
                let cx = self.soul.x.clamp(bl.pos.x, bl.pos.x + bl.size.x);
                let cy = self.soul.y.clamp(bl.pos.y, bl.pos.y + bl.size.y);
                vec2(cx, cy).distance(self.soul) < SOUL_R
            }
        })
    }

    // ------------------------------------------------------------- draw ---

    pub fn draw(&self, data: &GameData, run: &RunState, cheats: &Cheats) {
        let e = enemy_of(data, self.enemy);
        let shake_on = if crate::settings::get().shake { 1.0 } else { 0.0 };
        let shake = vec2(gen_range(-1.0, 1.0), gen_range(-1.0, 1.0)) * self.shake * 6.0 * shake_on;

        // starfield backdrop
        for i in 0..40 {
            let x = (i as f32 * 97.3) % 800.0;
            let y = (i as f32 * 53.1 + self.time * 6.0) % 240.0;
            let a = 0.3 + 0.3 * ((self.time * 2.0 + i as f32).sin());
            draw_circle(x, y, 1.2, Color::new(0.7, 0.8, 1.0, a));
        }

        let flash = self.flash > 0.0 && (self.flash * 30.0) as i32 % 2 == 0;
        let ready = self.mercy >= e.mercy_needed;
        // slide in from above when the battle opens
        let enter = (1.0 - self.time * 3.0).max(0.0);
        let pos = vec2(400.0, 138.0 - enter * enter * 200.0);
        // keep big creatures inside the space above the box
        let fit = (50.0 / e.size.max(1.0)).min(1.0);
        if self.phase2 {
            // a furious red glow once a boss gets serious
            for k in 0..4 {
                let a = 0.10 + 0.06 * (self.time * 6.0 + k as f32).sin();
                draw_circle(pos.x, pos.y, 70.0 + k as f32 * 12.0 + (self.time * 4.0).sin() * 4.0, Color::new(1.0, 0.15, 0.1, a.max(0.0)));
            }
        }
        draw_enemy_mq(&e, pos + if matches!(self.phase, Phase::Hit { .. }) { shake } else { Vec2::ZERO }, self.time, fit, flash);

        // damage popup + enemy hp bar
        if let Phase::Hit { dmg, t } = self.phase {
            let y = 60.0 - (t * 3.0).min(1.0) * 20.0;
            if dmg > 0.0 {
                center_text(&format!("{dmg}"), y, 36, RED);
                let w = 200.0;
                let frac = (self.hp / e.max_hp.max(1.0)).clamp(0.0, 1.0);
                draw_rectangle(300.0, 220.0, w, 12.0, DARKGRAY);
                draw_rectangle(300.0, 220.0, w * frac, 12.0, GREEN);
            } else {
                center_text("MISS", y, 36, LIGHTGRAY);
            }
        }

        let box_shake = if matches!(self.phase, Phase::EnemyTurn { .. }) { shake } else { Vec2::ZERO };
        let b = Rect::new(self.box_rect.x + box_shake.x, self.box_rect.y + box_shake.y, self.box_rect.w, self.box_rect.h);
        draw_box(b);
        let tx = b.x + 24.0;
        let ty = b.y + 38.0;

        match &self.phase {
            Phase::Menu => {
                let mut flavor = e.flavor.clone();
                if ready {
                    flavor = format!("{} looks peaceful now.", e.name);
                } else if self.hp < e.max_hp * 0.3 {
                    flavor = format!("{} is flickering.", e.name);
                }
                draw_wrapped(&flavor, tx, ty, b.w - 48.0, 24, WHITE, usize::MAX);
            }
            Phase::Act => {
                let mut opts = vec!["Check".to_string()];
                opts.extend(e.acts.iter().map(|a| a.name.clone()));
                self.draw_list(&opts, tx, ty);
            }
            Phase::Item => {
                let opts: Vec<String> = run
                    .inventory
                    .iter()
                    .map(|&i| data.items.get(i).map(item_label).unwrap_or("???".into()))
                    .collect();
                self.draw_list(&opts, tx, ty);
            }
            Phase::Fight { x } => {
                let bar = Rect::new(b.x + 20.0, b.y + 30.0, b.w - 40.0, b.h - 60.0);
                draw_rectangle(bar.x, bar.y, bar.w, bar.h, Color::new(0.08, 0.1, 0.18, 1.0));
                let mid = bar.x + bar.w / 2.0;
                for i in 0..8 {
                    let f = i as f32 / 8.0;
                    let w = bar.w * (1.0 - f);
                    let c = Color::new(0.2 + 0.6 * f, 0.3 + 0.5 * f, 0.6, 1.0);
                    draw_rectangle(mid - w / 2.0, bar.y + bar.h * 0.35, w, bar.h * 0.3, c);
                }
                draw_rectangle(mid - 2.0, bar.y, 4.0, bar.h, YELLOW);
                draw_rectangle(bar.x + x - 3.0, bar.y - 6.0, 6.0, bar.h + 12.0, WHITE);
            }
            Phase::Hit { .. } => {}
            Phase::Message { text, shown, .. } => {
                draw_wrapped(text, tx, ty, b.w - 48.0, 24, WHITE, *shown as usize);
            }
            Phase::EnemyTurn { .. } => {
                let c = col(e.color);
                for bl in &self.bullets {
                    // only show bullets that overlap the dodge box
                    let br = if bl.round {
                        Rect::new(bl.pos.x - bl.size.x, bl.pos.y - bl.size.x, bl.size.x * 2.0, bl.size.x * 2.0)
                    } else {
                        Rect::new(bl.pos.x, bl.pos.y, bl.size.x, bl.size.y)
                    };
                    if !br.overlaps(&b) {
                        continue;
                    }
                    if bl.delay > 0.0 {
                        // laser warning
                        let a = 0.35 + 0.35 * (self.time * 30.0).sin().abs();
                        let warn = Color::new(1.0, 0.3, 0.3, a);
                        let m = bl.pos + bl.size / 2.0;
                        if bl.size.x > bl.size.y {
                            draw_line(b.x, m.y, b.x + b.w, m.y, 2.0, warn);
                        } else {
                            draw_line(m.x, b.y, m.x, b.y + b.h, 2.0, warn);
                        }
                        continue;
                    }
                    if bl.round {
                        draw_circle(bl.pos.x, bl.pos.y, bl.size.x, c);
                        draw_circle(bl.pos.x, bl.pos.y, bl.size.x * 0.45, WHITE);
                    } else {
                        draw_rectangle(bl.pos.x, bl.pos.y, bl.size.x, bl.size.y, c);
                    }
                }
                let blink = self.invuln > 0.0 && (self.invuln * 20.0) as i32 % 2 == 0;
                if !blink {
                    draw_spark(self.soul, 9.0, SKYBLUE);
                    draw_spark(self.soul, 4.0, WHITE);
                }
                if cheats.show_hitbox {
                    draw_circle_lines(self.soul.x, self.soul.y, SOUL_R, 1.0, RED);
                }
            }
        }

        // name tag: yellow when spareable
        let name_col = if ready { YELLOW } else { WHITE };
        draw_text(&e.name, 40.0, 240.0, 22.0, name_col);
        if e.abyss {
            let dealt = (e.max_hp - self.hp).max(0.0);
            let line = format!(
                "Damage {:.0} / {:.0}    Attacks survived {} / {}",
                dealt, e.max_hp, self.turn, e.survive_turns
            );
            draw_rectangle(0.0, 0.0, 800.0, 28.0, Color::new(0.1, 0.0, 0.15, 0.85));
            center_text(&line, 20.0, 20, Color::new(0.85, 0.65, 1.0, 1.0));
        }

        // player stats
        let max = run.max_hp(data);
        let y = 450.0;
        draw_text(&format!("{}   LV {}", data.player.name, run.lv(data)), 40.0, y, 26.0, WHITE);
        draw_text("HP", 300.0, y, 22.0, WHITE);
        let bw = (max * 3.0).clamp(60.0, 220.0);
        draw_rectangle(335.0, y - 18.0, bw, 22.0, RED);
        draw_rectangle(335.0, y - 18.0, (run.hp / max.max(1.0)).clamp(0.0, 1.0) * bw, 22.0, YELLOW);
        draw_text(&format!("{:.0} / {:.0}", run.hp.max(0.0), max), 345.0 + bw, y, 24.0, WHITE);
        if cheats.god {
            draw_text("GOD", 720.0, y, 20.0, GOLD);
        }
        // status effects and shields, under the HP bar
        let mut tags: Vec<(String, Color)> = vec![];
        if self.poison > 0.0 {
            tags.push(("POISONED".into(), Color::new(0.5, 1.0, 0.3, 1.0)));
        }
        if self.slowed > 0.0 {
            tags.push(("SLOWED".into(), Color::new(0.6, 0.85, 1.0, 1.0)));
        }
        let shields = self.shield + self.extra_shield;
        if shields > 0 {
            tags.push((format!("SHIELD x{shields}"), SKYBLUE));
        }
        let mut tx = 335.0;
        for (t, c) in tags {
            draw_text(&t, tx, y + 18.0, 16.0, c);
            tx += measure_text(&t, None, 16, 1.0).width + 14.0;
        }

        for (p, _, life, c) in &self.particles {
            draw_spark(*p, 2.0 + life * 4.0, Color::new(c.r, c.g, c.b, life.min(1.0)));
        }
        if self.hurt_flash > 0.0 {
            draw_rectangle(0.0, 0.0, 800.0, 600.0, Color::new(1.0, 0.0, 0.0, 0.18 * self.hurt_flash));
        }

        // buttons
        for (i, label) in BUTTONS.iter().enumerate() {
            let r = Rect::new(40.0 + i as f32 * 185.0, 480.0, 165.0, 50.0);
            let active = i == self.sel && matches!(self.phase, Phase::Menu | Phase::Act | Phase::Item);
            let c = if active { YELLOW } else { ORANGE };
            draw_rectangle_lines(r.x, r.y, r.w, r.h, 3.0, c);
            let w = measure_text(label, None, 28, 1.0).width;
            draw_text(label, r.x + r.w / 2.0 - w / 2.0 + 10.0, r.y + 34.0, 28.0, c);
            if active && matches!(self.phase, Phase::Menu) {
                draw_spark(vec2(r.x + 22.0, r.y + 25.0), 8.0, SKYBLUE);
            }
        }
        draw_text("Z confirm   X back   Shift slow", 40.0, 575.0, 18.0, GRAY);
    }

    fn draw_list(&self, opts: &[String], x: f32, y: f32) {
        // 4 rows of 2 fit in the box; page through longer lists
        let page = self.sub / 8;
        if opts.len() > 8 {
            let pages = opts.len().div_ceil(8);
            draw_text(&format!("PAGE {}/{}", page + 1, pages), x + 560.0, y + 100.0, 18.0, GRAY);
        }
        for (i, o) in opts.iter().enumerate().skip(page * 8).take(8) {
            let col_i = i % 2;
            let row = (i % 8) / 2;
            let px = x + 30.0 + col_i as f32 * 330.0;
            let py = y + row as f32 * 32.0;
            draw_text(o, px, py, 26.0, WHITE);
            if i == self.sub {
                draw_spark(vec2(px - 16.0, py - 8.0), 7.0, SKYBLUE);
            }
        }
    }
}


/// "Glowberry +12" / "Twig Wand ATK+2" / "Moss Cloak DEF+1"
pub fn item_label(it: &ItemCfg) -> String {
    match it.kind {
        1 => format!("{} ATK+{:.0}", it.name, it.atk),
        2 => format!("{} DEF+{:.0}", it.name, it.def),
        3 => format!("{} ({})", it.name, EFFECTS.get(it.effect).and_then(|e| e.split(':').next()).unwrap_or("?")),
        _ if it.effect == 7 || it.effect == 8 => it.name.clone(),
        _ => format!("{} +{:.0}", it.name, it.heal),
    }
}

// ------------------------------------------------- view for the autoplay bot ---

pub enum BotPhase {
    Menu,
    Act,
    Item,
    /// attack timing bar: marker position and bar width
    Fight { x: f32, w: f32 },
    Message,
    Dodge,
    Other,
}

pub struct BotBullet {
    pub pos: Vec2,
    pub vel: Vec2,
    pub size: Vec2,
    pub round: bool,
    pub delay: f32,
    pub curve: f32,
}

pub struct BattleView {
    pub phase: BotPhase,
    pub sel: usize,
    pub sub: usize,
    pub soul: Vec2,
    pub soul_r: f32,
    pub bullets: Vec<BotBullet>,
    pub box_rect: Rect,
    pub ready: bool,
    pub turn: u32,
    pub enemy_hp: f32,
}

impl Battle {
    pub fn bot_view(&self, data: &GameData) -> BattleView {
        let e = enemy_of(data, self.enemy);
        let phase = match &self.phase {
            Phase::Menu => BotPhase::Menu,
            Phase::Act => BotPhase::Act,
            Phase::Item => BotPhase::Item,
            Phase::Fight { x } => BotPhase::Fight { x: *x, w: TEXT_BOX.w - 40.0 },
            Phase::Message { .. } => BotPhase::Message,
            Phase::EnemyTurn { .. } => BotPhase::Dodge,
            Phase::Hit { .. } => BotPhase::Other,
        };
        BattleView {
            phase,
            sel: self.sel,
            sub: self.sub,
            soul: self.soul,
            soul_r: SOUL_R,
            bullets: self
                .bullets
                .iter()
                .map(|b| BotBullet { pos: b.pos, vel: b.vel, size: b.size, round: b.round, delay: b.delay, curve: b.curve })
                .collect(),
            box_rect: self.box_rect,
            ready: self.mercy >= e.mercy_needed,
            turn: self.turn,
            enemy_hp: self.hp,
        }
    }
}
