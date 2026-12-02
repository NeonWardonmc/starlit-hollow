//! Turn-based battles: menu (FIGHT / ACT / ITEM / SPARE), a timing bar for
//! attacks, and a dodge-the-bullets box for the enemy's turn.

use crate::audio::{sfx, Sfx};
use crate::data::*;
use crate::sprite::draw_enemy_mq;
use crate::story::{SAMIEL_FINAL_TURN, SAMIEL_LINES, SAMIEL_MENU_TURN, SAMIEL_MERCY_TURN, SAMIEL_OFFER, SAMIEL_STALL};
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
    /// Samiel's blue bones only hurt while you move
    blue: bool,
    /// Samiel's lantern beam: from `pos` along `ang`; size = (length, half width)
    beam: bool,
    ang: f32,
}

impl Bullet {
    fn new(pos: Vec2, vel: Vec2, size: Vec2, round: bool) -> Self {
        Self { pos, vel, size, round, life: 6.0, curve: 0.0, wave: 0.0, bounce: 0, delay: 0.0, age: 0.0, blue: false, beam: false, ang: 0.0 }
    }

    /// Distance from `p` to a beam's center line.
    fn beam_dist(&self, p: Vec2) -> f32 {
        let d = Vec2::from_angle(self.ang);
        let k = (p - self.pos).dot(d).clamp(0.0, self.size.x);
        (self.pos + d * k).distance(p)
    }
}

/// Samiel's state: the rules he bends.
#[derive(Default)]
struct SamielState {
    /// Rot: damage still to drain from you, a point at a time
    rot: f32,
    rot_t: f32,
    /// you're steering the spark this frame (blue bones notice)
    moving: bool,
    /// thrown against a wall: direction and time left
    slam: Option<(Vec2, f32)>,
    /// two attack layers at once: emit timers and counts
    t: [f32; 2],
    k: [u32; 2],
    /// his "mercy" is on the table right now
    offer: bool,
    offered: bool,
    /// you took the offer: the trap springs next frame
    trap: bool,
    /// his line before this attack was already shown
    line_shown: bool,
    /// the last verse: how long he has refused to end his turn
    stall: f32,
    asleep: bool,
    /// bones over the menu buttons: x, speed
    menu_bones: Vec<(f32, f32)>,
    menu_t: f32,
    menu_hurt: f32,
    hurt_sfx: f32,
    /// you already cheated back once this fight
    cheated: bool,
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
    sam: SamielState,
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
            sam: SamielState::default(),
        }
    }

    /// Marrow caught the admin panel: clear the field and show his warning.
    pub fn caught(&mut self, text: &str) {
        self.bullets.clear();
        self.shake = 1.0;
        self.phase = msg(text, After::Menu);
    }

    /// Testing: jump ahead to the enemy's n-th attack.
    #[cfg(debug_assertions)]
    pub fn skip_to_turn(&mut self, n: u32) {
        self.turn = n;
        self.sam.offered = n > SAMIEL_MERCY_TURN;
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
            Phase::EnemyTurn { .. } if enemy_of(data, self.enemy).samiel => Rect::new(400.0 - 130.0, 335.0 - 75.0, 260.0, 150.0),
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

        if e.samiel {
            if let Some(o) = self.samiel_frame(dt, data, run, cheats) {
                return Some(o);
            }
        }

        let phase = std::mem::replace(&mut self.phase, Phase::Menu);
        self.phase = match phase {
            Phase::Menu => self.menu(run, &e),
            Phase::Act => self.act_menu(&e, data, run),
            Phase::Item => self.item_menu(data, run),
            Phase::Fight { mut x } => {
                let w = TEXT_BOX.w - 40.0;
                x += data.battle.bar_speed * dt;
                if confirm() && e.samiel && !self.sam.asleep {
                    // he simply steps aside
                    sfx(Sfx::Move);
                    Phase::Hit { dmg: 0.0, t: 0.0 }
                } else if confirm() {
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
                    let text = if e.samiel {
                        format!("The hit lands. This time, Samiel doesn't move.\n\"...Heh. Guess that's one more mark.\"\nYou got {} XP.", e.xp)
                    } else if e.demon {
                        "Abaddon staggers. For the first time in an age, his fire goes out.\n\"...A million. You broke the unbreakable. Go, star, before I remember how to burn.\"".to_string()
                    } else if e.abyss {
                        "Marrow's bones crack apart... and slowly knit back together.\n\"A hundred thousand. ...You broke me, star.\"".to_string()
                    } else {
                        format!("{} scattered into stardust.\nYou got {} XP and {} gold.", e.name, e.xp, e.gold)
                    };
                    msg(text, After::End)
                } else {
                    self.enter_enemy_turn(data)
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
                if e.samiel && self.turn > SAMIEL_FINAL_TURN {
                    // the last verse: he never ends his turn... until he dozes off
                    self.sam.stall += dt;
                    if self.sam.stall > 27.0 {
                        self.sam.asleep = true;
                        self.bullets.clear();
                        self.phase = msg("Samiel has fallen asleep.\nThe box loosens around you, and you slip out.", After::Menu);
                        return None;
                    }
                    self.phase = Phase::EnemyTurn { t, dur };
                    return None;
                }
                if e.samiel {
                    if t > 0.4 && t < dur - 0.3 {
                        self.samiel_spawn(dt, data);
                    }
                } else if t > 0.4 && t < dur - 0.3 {
                    self.spawn(dt, &e, data);
                    if e.abyss {
                        self.abyss_extra(dt, &e);
                    }
                }
                self.update_bullets(dt);
                if e.samiel {
                    // being thrown can't be steered, so it can't be punished either
                    if self.check_hits() && self.invuln <= 0.0 && self.sam.slam.is_none() {
                        if self.shield > 0 {
                            self.shield -= 1;
                            self.invuln = 0.5;
                            sfx(Sfx::Equip);
                            self.burst(self.soul, 10, SKYBLUE);
                        } else {
                            // a point a frame, straight through your armor, and the Rot sets in
                            self.invuln = 1.0 / 30.0;
                            let unit = rot_unit(run, data);
                            if !cheats.god {
                                run.hp -= unit * SAMIEL_HIT;
                                self.sam.rot = (self.sam.rot + unit * 2.0).min(80.0 * unit);
                            }
                            self.hits_taken += 1;
                            self.hurt_flash = (self.hurt_flash + 0.3).min(0.6);
                            if self.sam.hurt_sfx <= 0.0 {
                                self.sam.hurt_sfx = 0.12;
                                sfx(Sfx::Hurt);
                            }
                        }
                        if run.hp <= 0.0 {
                            run.hp = 0.0;
                            return Some(Outcome::Died);
                        }
                    }
                } else if self.check_hits() && self.invuln <= 0.0 {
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
                    self.sam.slam = None;
                    self.turn += 1;
                    if e.samiel && self.turn == SAMIEL_FINAL_TURN + 1 {
                        // no menu: straight on into his "special attack"
                        self.sam.line_shown = true;
                        self.phase = msg("[Samiel] ...huff... Okay. Okay.\nHere it comes. My special attack.", After::EnemyTurn);
                        return None;
                    }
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
            After::EnemyTurn => self.enter_enemy_turn(data),
            After::End => return self.pending.take(),
        };
        None
    }

    /// The enemy's turn, but Samiel says his piece first (and can't attack asleep).
    fn enter_enemy_turn(&mut self, data: &GameData) -> Phase {
        if enemy_of(data, self.enemy).samiel {
            if self.sam.asleep {
                return msg("Samiel snores softly. The tally-staff slips a little in his hand.", After::Menu);
            }
            if !self.sam.line_shown {
                self.sam.line_shown = true;
                let i = (self.turn as usize).min(SAMIEL_LINES.len() - 1);
                return msg(SAMIEL_LINES[i], After::EnemyTurn);
            }
        }
        self.start_enemy_turn(data)
    }

    fn menu(&mut self, run: &RunState, e: &EnemyCfg) -> Phase {
        // Samiel's "mercy", halfway through
        if e.samiel && self.turn == SAMIEL_MERCY_TURN && !self.sam.offered && !self.sam.asleep {
            self.sam.offered = true;
            self.sam.offer = true;
            return msg(SAMIEL_OFFER, After::Menu);
        }
        // bosses get serious halfway through
        if e.is_boss && !e.abyss && !e.samiel && !self.phase2 && (self.hp < e.max_hp * 0.5 || self.mercy >= e.mercy_needed * 0.5) {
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
        if e.samiel && self.sam.offer {
            self.sam.offer = false;
            if self.sel == 3 {
                // it was never mercy
                self.sam.trap = true;
                self.sam.line_shown = true;
                return msg("[Samiel] ...You'd really trust me? After all those marks?\nBones burst up from the floor all around you!", After::EnemyTurn);
            }
        }
        if e.samiel && self.sam.asleep && self.sel == 3 {
            sfx(Sfx::Spare);
            self.pending = Some(Outcome::Spared { gold: 0.0 });
            return msg("You leave Samiel to his sleep, and walk on.", After::End);
        }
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

    fn act_menu(&mut self, e: &EnemyCfg, data: &GameData, run: &mut RunState) -> Phase {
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
        if e.samiel && a.name == "Cheat" {
            return self.samiel_cheat(&a.text, data, run);
        }
        let was_ready = self.mercy >= e.mercy_needed;
        self.mercy += a.mercy + self.perks[2];
        let mut text = a.text.replace("{name}", &e.name);
        if !was_ready && self.mercy >= e.mercy_needed {
            text.push_str(&format!("\n{} seems ready to be spared.", e.name));
        }
        msg(text, After::EnemyTurn)
    }

    /// Cheating right back at Samiel: it works once.
    fn samiel_cheat(&mut self, said: &str, data: &GameData, run: &mut RunState) -> Phase {
        if self.sam.cheated {
            sfx(Sfx::Back);
            return msg(
                format!("{said}
You reach for the same trick again.
[Samiel] Heh. Nope. Once was funny."),
                After::EnemyTurn,
            );
        }
        self.sam.cheated = true;
        run.hp = run.max_hp(data);
        self.sam.rot = 0.0;
        self.extra_shield += 5;
        sfx(Sfx::Equip);
        self.burst(self.soul, 24, SKYBLUE);
        msg(
            format!("{said}
You bend the rules right back. HP fully restored, the Rot is gone, and 5 shields surround you.
[Samiel] ...Huh. Okay. Didn't know you could do that."),
            After::EnemyTurn,
        )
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
        if enemy_of(data, self.enemy).samiel {
            self.sam.line_shown = false;
            self.sam.t = [0.3, 0.6];
            self.sam.k = [0, 0];
            self.sam.slam = None;
            self.soul = vec2(400.0, 335.0 + 30.0);
            let dur = match self.turn {
                t if t > SAMIEL_FINAL_TURN => f32::INFINITY,
                SAMIEL_FINAL_TURN => 30.0,
                _ => 7.5,
            };
            return Phase::EnemyTurn { t: 0.0, dur };
        }
        Phase::EnemyTurn { t: 0.0, dur: data.battle.enemy_turn_secs + if boss { 2.0 } else { 0.0 } }
    }

    fn move_soul(&mut self, dt: f32, data: &GameData) {
        if let Some((dir, left)) = self.sam.slam {
            // thrown: no steering until you hit the wall
            self.soul += dir * 1100.0 * dt;
            self.sam.slam = if left - dt > 0.0 { Some((dir, left - dt)) } else { None };
            self.sam.moving = false;
            let b = self.box_rect;
            let m = SOUL_R + 4.0;
            self.soul.x = self.soul.x.clamp(b.x + m, b.x + b.w - m);
            self.soul.y = self.soul.y.clamp(b.y + m, b.y + b.h - m);
            return;
        }
        self.sam.moving = move_dir().length() > 0.1;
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
        self.bullets.iter().filter(|bl| bl.delay <= 0.0 && (!bl.blue || self.sam.moving)).any(|bl| {
            if bl.beam {
                bl.beam_dist(self.soul) < bl.size.y + SOUL_R - 1.0
            } else if bl.round {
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
        let ready = self.mercy >= e.mercy_needed || self.sam.offer || self.sam.asleep;
        // slide in from above when the battle opens
        let enter = (1.0 - self.time * 3.0).max(0.0);
        let mut pos = vec2(400.0, 138.0 - enter * enter * 200.0);
        if let (true, Phase::Hit { dmg, t }) = (e.samiel, &self.phase) {
            // Samiel steps aside, then strolls back
            if *dmg <= 0.0 && !self.sam.asleep {
                pos.x -= (t.min(0.8) / 0.8 * PI).sin() * 90.0;
            }
        }
        // keep big creatures inside the space above the box
        let fit = (50.0 / e.size.max(1.0)).min(1.0);
        if self.phase2 {
            // a furious red glow once a boss gets serious
            for k in 0..4 {
                let a = 0.10 + 0.06 * (self.time * 6.0 + k as f32).sin();
                draw_circle(pos.x, pos.y, 70.0 + k as f32 * 12.0 + (self.time * 4.0).sin() * 4.0, Color::new(1.0, 0.15, 0.1, a.max(0.0)));
            }
        }
        draw_enemy_mq(&e, pos + if matches!(self.phase, Phase::Hit { .. }) && !e.samiel { shake } else { Vec2::ZERO }, self.time, fit, flash);
        if self.sam.asleep {
            for k in 0..3 {
                let f = (self.time * 0.6 + k as f32 / 3.0).fract();
                let p = pos + vec2(45.0 + f * 30.0, -60.0 - f * 50.0);
                draw_text("z", p.x, p.y, 18.0 + f * 14.0, Color::new(0.8, 0.85, 1.0, 1.0 - f));
            }
        }
        if e.samiel && self.turn > SAMIEL_FINAL_TURN && !self.sam.asleep && matches!(self.phase, Phase::EnemyTurn { .. }) {
            // the last verse, one line at a time
            let i = ((self.sam.stall / 3.4) as usize).min(SAMIEL_STALL.len() - 1);
            let r = Rect::new(470.0, 50.0, 300.0, 64.0);
            draw_rectangle(r.x, r.y, r.w, r.h, WHITE);
            draw_triangle(vec2(r.x, r.y + 40.0), vec2(r.x - 22.0, r.y + 52.0), vec2(r.x, r.y + 54.0), WHITE);
            draw_wrapped(SAMIEL_STALL[i], r.x + 12.0, r.y + 26.0, r.w - 24.0, 20, BLACK, usize::MAX);
        }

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
                if self.sam.asleep {
                    flavor = "Samiel is asleep. Now's your chance.".into();
                } else if self.sam.offer {
                    flavor = "Samiel is offering mercy.".into();
                } else if ready {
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
                let c = if e.samiel { WHITE } else { col(e.color) };
                for bl in self.bullets.iter().filter(|bl| bl.beam) {
                    self.draw_beam(bl, b);
                }
                for bl in self.bullets.iter().filter(|bl| !bl.beam) {
                    // only show bullets that overlap the dodge box
                    let br = if bl.round {
                        Rect::new(bl.pos.x - bl.size.x, bl.pos.y - bl.size.x, bl.size.x * 2.0, bl.size.x * 2.0)
                    } else {
                        Rect::new(bl.pos.x, bl.pos.y, bl.size.x, bl.size.y)
                    };
                    if !br.overlaps(&b) {
                        continue;
                    }
                    if bl.delay > 0.0 && e.samiel {
                        // bones about to burst up from a wall
                        let a = 0.15 + 0.2 * (self.time * 24.0).sin().abs();
                        draw_rectangle(bl.pos.x, bl.pos.y, bl.size.x, bl.size.y, Color::new(1.0, 1.0, 1.0, a));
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
                    } else if e.samiel {
                        // only the part inside the box
                        let x0 = bl.pos.x.max(b.x);
                        let y0 = bl.pos.y.max(b.y);
                        let x1 = (bl.pos.x + bl.size.x).min(b.x + b.w);
                        let y1 = (bl.pos.y + bl.size.y).min(b.y + b.h);
                        if x1 > x0 && y1 > y0 {
                            draw_bone(vec2(x0, y0), vec2(x1 - x0, y1 - y0), if bl.blue { Color::new(0.35, 0.75, 1.0, 1.0) } else { WHITE });
                        }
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
        let hp_w = (run.hp / max.max(1.0)).clamp(0.0, 1.0) * bw;
        draw_rectangle(335.0, y - 18.0, hp_w, 22.0, YELLOW);
        let rot = self.sam.rot.min(run.hp - 1.0).max(0.0);
        let rot_col = Color::new(0.85, 0.3, 1.0, 1.0);
        if rot > 0.0 {
            let rw = (rot / max.max(1.0)).clamp(0.0, 1.0) * bw;
            draw_rectangle(335.0 + hp_w - rw, y - 18.0, rw, 22.0, rot_col);
        }
        let hp_col = if rot > 0.0 { rot_col } else { WHITE };
        draw_text(&format!("{:.0} / {:.0}", run.hp.max(0.0), max), 345.0 + bw, y, 24.0, hp_col);
        if cheats.god {
            draw_text("GOD", 720.0, y, 20.0, GOLD);
        }
        // status effects and shields, under the HP bar
        let mut tags: Vec<(String, Color)> = vec![];
        if self.poison > 0.0 {
            tags.push(("POISONED".into(), Color::new(0.5, 1.0, 0.3, 1.0)));
        }
        if self.sam.rot > 0.0 {
            tags.push(("ROT".into(), Color::new(0.85, 0.3, 1.0, 1.0)));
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
        // Samiel's bones, crawling over the buttons
        for (x, _) in &self.sam.menu_bones {
            draw_bone(vec2(x - 5.0, 474.0), vec2(10.0, 62.0), WHITE);
        }
        draw_text("Z confirm   X back   Shift slow", 40.0, 575.0, 18.0, GRAY);
    }

    /// One of Samiel's pale lanterns, and its beam once it opens.
    fn draw_beam(&self, bl: &Bullet, b: Rect) {
        let dir = Vec2::from_angle(bl.ang);
        let end = bl.pos + dir * bl.size.x;
        let warn = bl.delay > 0.0;
        if warn {
            let a = 0.25 + 0.25 * (self.time * 26.0).sin().abs();
            draw_line(bl.pos.x, bl.pos.y, end.x, end.y, 1.5, Color::new(0.75, 0.9, 1.0, a));
        } else {
            let fade = (bl.life / 0.3).clamp(0.0, 1.0);
            let w = bl.size.y * 2.0 * (0.6 + 0.4 * fade);
            draw_line(bl.pos.x, bl.pos.y, end.x, end.y, w + 8.0, Color::new(0.5, 0.8, 1.0, 0.35 * fade));
            draw_line(bl.pos.x, bl.pos.y, end.x, end.y, w, Color::new(1.0, 1.0, 1.0, fade));
        }
        // the lantern: a little iron cage with a cold light inside
        let grow = if warn { 1.0 - (bl.delay / 0.7).clamp(0.0, 1.0) * 0.5 } else { 1.0 };
        let p = bl.pos;
        let side = vec2(-dir.y, dir.x);
        let (hw, hh) = (11.0 * grow, 14.0 * grow);
        let corners = [p + dir * hh + side * hw, p + dir * hh - side * hw, p - dir * hh - side * hw, p - dir * hh + side * hw];
        draw_triangle(corners[0], corners[1], corners[2], Color::new(0.25, 0.27, 0.32, 1.0));
        draw_triangle(corners[0], corners[2], corners[3], Color::new(0.25, 0.27, 0.32, 1.0));
        for i in 0..4 {
            let (a, c) = (corners[i], corners[(i + 1) % 4]);
            draw_line(a.x, a.y, c.x, c.y, 2.0, Color::new(0.6, 0.62, 0.7, 1.0));
        }
        let glow = if warn { 0.5 + 0.5 * (self.time * 18.0).sin().abs() } else { 1.0 };
        draw_circle(p.x, p.y, 7.0 * grow, Color::new(0.6, 0.85, 1.0, 0.4 * glow));
        draw_circle(p.x, p.y, 4.0 * grow, Color::new(0.95, 1.0, 1.0, glow));
        let _ = b;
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

/// The spark's position over menu button `i`.
fn button_spark(i: usize) -> Vec2 {
    vec2(40.0 + i as f32 * 185.0 + 22.0, 505.0)
}

/// How many points one frame of contact costs (Samiel was made 100x meaner).
const SAMIEL_HIT: f32 = 5.0;
/// All of his attacks move this much faster than they used to.
const SAMIEL_SPEED: f32 = 1.3;

/// One point of Samiel's damage, scaled so the fight is just as tense at any LV.
fn rot_unit(run: &RunState, data: &GameData) -> f32 {
    (run.max_hp(data) / 92.0).max(1.0).round()
}

/// Which two attacks Samiel layers on each turn (0 = none).
fn samiel_attacks(turn: u32) -> [u8; 2] {
    const PLAN: [[u8; 2]; 48] = [
        // the old ten
        [1, 0], [2, 0], [3, 0], [4, 0], [5, 0], [6, 0], [7, 0], [8, 0], [9, 0], [10, 0],
        // thirty new ones, alone at first...
        [11, 0], [12, 0], [13, 0], [14, 0], [15, 0], [16, 0], [17, 0], [18, 0], [19, 0], [20, 0],
        [21, 0], [22, 0], [23, 0], [24, 0], [25, 0],
        // ...then with company
        [26, 6], [27, 2], [28, 0], [29, 37], [30, 0], [31, 18], [32, 4], [33, 0], [34, 13], [35, 7],
        [36, 0], [37, 8], [38, 19], [39, 27], [40, 0],
        // the gauntlet
        [11, 29], [22, 35], [33, 4], [24, 14], [38, 31], [30, 23], [12, 16], [40, 40],
    ];
    PLAN.get(turn as usize).copied().unwrap_or([0, 0])
}

impl Battle {
    /// Every frame of a Samiel fight: the Rot drains, the trap springs, and in
    /// the second half bones crawl over your buttons.
    fn samiel_frame(&mut self, dt: f32, data: &GameData, run: &mut RunState, cheats: &Cheats) -> Option<Outcome> {
        let unit = rot_unit(run, data);
        self.sam.hurt_sfx -= dt;
        if self.sam.trap {
            self.sam.trap = false;
            if !cheats.god {
                run.hp = run.hp.min(unit);
            }
            self.sam.rot = 0.0;
            self.shake = 1.0;
            self.hurt_flash = 1.0;
            sfx(Sfx::Hurt);
            self.burst(vec2(400.0, 505.0), 30, WHITE);
        }
        // Rot never finishes you off by itself, but it drains fast when it's piled up
        if self.sam.rot > 0.0 {
            self.sam.rot_t -= dt;
            while self.sam.rot_t <= 0.0 && self.sam.rot > 0.0 {
                self.sam.rot_t += 1.0 / (3.0 + self.sam.rot / unit * 0.7);
                self.sam.rot = (self.sam.rot - unit).max(0.0);
                run.hp = (run.hp - unit).max(1.0_f32.min(run.hp));
            }
        } else {
            self.sam.rot_t = 0.3;
        }
        let bones_on = matches!(self.phase, Phase::Menu) && self.turn >= SAMIEL_MENU_TURN && !self.sam.asleep;
        if !bones_on {
            self.sam.menu_bones.clear();
            self.sam.menu_t = 0.6;
            return None;
        }
        self.sam.menu_t -= dt;
        if self.sam.menu_t <= 0.0 {
            self.sam.menu_t += gen_range(0.7, 1.2);
            let v = gen_range(170.0, 260.0);
            self.sam.menu_bones.push(if gen_range(0, 2) == 0 { (-10.0, v) } else { (810.0, -v) });
        }
        for b in &mut self.sam.menu_bones {
            b.0 += b.1 * dt;
        }
        self.sam.menu_bones.retain(|b| b.0 > -40.0 && b.0 < 840.0);
        let spark = button_spark(self.sel);
        self.sam.menu_hurt -= dt;
        if self.sam.menu_hurt <= 0.0 && self.sam.menu_bones.iter().any(|b| (b.0 - spark.x).abs() < 10.0) {
            self.sam.menu_hurt = 1.0 / 15.0;
            if !cheats.god {
                run.hp = (run.hp - unit * 3.0).max(1.0_f32.min(run.hp));
            }
            self.hurt_flash = (self.hurt_flash + 0.3).min(0.6);
            if self.sam.hurt_sfx <= 0.0 {
                self.sam.hurt_sfx = 0.12;
                sfx(Sfx::Hurt);
            }
        }
        None
    }

    /// Samiel's attacks: up to two layers at once, plus the scripted finale.
    fn samiel_spawn(&mut self, dt: f32, data: &GameData) {
        let hard = if self.turn >= SAMIEL_MENU_TURN { 1.15 } else { 1.0 };
        let spd = data.battle.difficulty.max(0.05) * hard * SAMIEL_SPEED;
        let plan = if self.turn == SAMIEL_FINAL_TURN {
            self.pattern_t += dt;
            // thirty seconds, everything in turn
            const FINALE: [[u8; 2]; 6] = [[5, 23], [29, 18], [30, 27], [38, 6], [22, 9], [40, 10]];
            FINALE[((self.pattern_t / 5.0) as usize).min(5)]
        } else {
            self.pattern_t += dt;
            samiel_attacks(self.turn)
        };
        let fast = if self.turn == SAMIEL_FINAL_TURN { 0.6 } else { 1.0 };
        for slot in 0..2 {
            let id = plan[slot];
            if id == 0 {
                continue;
            }
            self.sam.t[slot] -= dt;
            while self.sam.t[slot] <= 0.0 {
                self.sam.t[slot] += samiel_interval(id) * fast / data.battle.difficulty.max(0.2).sqrt() / 1.2;
                let k = self.sam.k[slot];
                self.sam.k[slot] += 1;
                self.samiel_emit(id, k, spd);
            }
        }
    }

    fn bone(&mut self, pos: Vec2, size: Vec2, vel: Vec2, blue: bool) {
        let mut bl = Bullet::new(pos, vel, size, false);
        bl.blue = blue;
        self.bullets.push(bl);
    }

    /// A pale lantern opens at `from` and burns a beam along `ang`.
    fn lantern(&mut self, from: Vec2, ang: f32, half: f32, warn: f32) {
        // long enough to cross the box and a little past it
        let len = from.distance(self.box_rect.center()) * 2.0;
        let mut bl = Bullet::new(from, Vec2::ZERO, vec2(len, half), false);
        bl.beam = true;
        bl.ang = ang;
        bl.delay = warn;
        bl.life = warn + 0.3;
        self.bullets.push(bl);
    }

    /// A lantern somewhere around the box, aimed at the spark.
    fn lantern_at_soul(&mut self, a: f32, warn: f32) {
        let b = self.box_rect;
        let from = b.center() + Vec2::from_angle(a) * (b.w.max(b.h) * 0.5 + 60.0);
        let ang = (self.soul - from).to_angle();
        self.lantern(from, ang, 13.0, warn);
    }

    /// Fling the spark against a wall, where bones burst up a moment later.
    fn slam(&mut self, side: u32) {
        let b = self.box_rect;
        let th = 20.0;
        let (dir, pos, size) = match side % 4 {
            0 => (vec2(0.0, 1.0), vec2(b.x, b.y + b.h - th), vec2(b.w, th)),
            1 => (vec2(0.0, -1.0), vec2(b.x, b.y), vec2(b.w, th)),
            2 => (vec2(-1.0, 0.0), vec2(b.x, b.y), vec2(th, b.h)),
            _ => (vec2(1.0, 0.0), vec2(b.x + b.w - th, b.y), vec2(th, b.h)),
        };
        self.sam.slam = Some((dir, 0.18));
        self.shake = 0.6;
        sfx(Sfx::Door);
        let mut bl = Bullet::new(pos, Vec2::ZERO, size, false);
        bl.delay = 0.5;
        bl.life = 0.5 + 0.35;
        self.bullets.push(bl);
    }

    fn samiel_emit(&mut self, id: u8, k: u32, spd: f32) {
        let b = self.box_rect;
        let c = b.center();
        match id {
            // the opener: slams and lanterns, no warm-up
            1 => match k % 4 {
                0 => self.slam(0),
                1 => {
                    self.lantern_at_soul(PI, 0.6);
                    self.lantern_at_soul(-PI / 2.0, 0.6);
                }
                2 => self.slam(gen_range(0, 4)),
                _ => {
                    for _ in 0..3 {
                        self.lantern_at_soul(gen_range(0.0, TAU), 0.65);
                    }
                }
            },
            // a channel between bones from the floor and ceiling, snaking along
            2 => {
                let gap = 50.0;
                let gc = c.y + (k as f32 * 0.55).sin() * (b.h / 2.0 - gap / 2.0 - 8.0);
                let v = vec2(-170.0 * spd, 0.0);
                let x = b.x + b.w + 2.0;
                self.bone(vec2(x, b.y), vec2(10.0, (gc - gap / 2.0 - b.y).max(0.0)), v, false);
                self.bone(vec2(x, gc + gap / 2.0), vec2(10.0, (b.y + b.h - gc - gap / 2.0).max(0.0)), v, false);
            }
            // blue walls (stand still!) with a low white bone now and then
            3 => {
                let from_left = (k / 3) % 2 == 0;
                let x = if from_left { b.x - 14.0 } else { b.x + b.w + 2.0 };
                let v = vec2(if from_left { 160.0 } else { -160.0 } * spd, 0.0);
                if k % 3 == 2 {
                    let h = b.h * 0.38;
                    self.bone(vec2(x, b.y + b.h - h), vec2(12.0, h), v, false);
                } else {
                    self.bone(vec2(x, b.y), vec2(12.0, b.h), v, true);
                }
            }
            // lanterns, one after another, all looking at you
            4 => self.lantern_at_soul(gen_range(0.0, TAU), 0.6),
            // slam after slam, with a lantern waiting on the far side
            5 => {
                let side = gen_range(0, 4);
                self.slam(side);
                if k >= 1 {
                    // from the side, across the way you'll escape the bones
                    let flank = if side < 2 { if gen_range(0, 2) == 0 { 0.0 } else { PI } } else if gen_range(0, 2) == 0 { PI / 2.0 } else { -PI / 2.0 };
                    self.lantern_at_soul(flank, 0.75);
                }
            }
            // bone rain
            6 => {
                let x = gen_range(b.x, b.x + b.w - 6.0);
                self.bone(vec2(x, b.y - 20.0), vec2(6.0, 18.0), vec2(0.0, 190.0 * spd), false);
            }
            // the beat: blue, then white with a gap, from alternating sides
            7 => {
                let from_left = k % 2 == 0;
                let x = if from_left { b.x - 14.0 } else { b.x + b.w + 2.0 };
                let v = vec2(if from_left { 200.0 } else { -200.0 } * spd, 0.0);
                if (k / 2) % 2 == 0 {
                    self.bone(vec2(x, b.y), vec2(12.0, b.h), v, true);
                } else {
                    let gap = 46.0;
                    let gy = gen_range(b.y + 6.0, b.y + b.h - gap - 6.0);
                    self.bone(vec2(x, b.y), vec2(12.0, gy - b.y), v, false);
                    self.bone(vec2(x, gy + gap), vec2(12.0, b.y + b.h - gy - gap), v, false);
                }
            }
            // a cross of lanterns through the spark
            8 => {
                let s = self.soul;
                self.lantern(vec2(b.x - 60.0, s.y), 0.0, 12.0, 0.65);
                self.lantern(vec2(s.x, b.y - 60.0), PI / 2.0, 12.0, 0.65);
            }
            // a ring of bone-shards closing in, with one gap
            9 => {
                let n = 18;
                let gap = gen_range(0, n);
                let rad = b.w.max(b.h) * 0.75;
                for i in 0..n {
                    if (i + n - gap) % n < 3 {
                        continue;
                    }
                    let dir = Vec2::from_angle(i as f32 / n as f32 * TAU);
                    self.push_round(c + dir * rad, -dir * 85.0 * spd, 5.0);
                }
            }
            // lanterns circling the box, each burning straight through the middle
            10 => {
                let a = self.pattern_t * 1.5;
                let rad = b.w.max(b.h) * 0.5 + 60.0;
                self.lantern(c + Vec2::from_angle(a) * rad, a + PI, 10.0, 0.6);
            }
            // ---------------------------------------------- the thirty new ones
            // a channel from the left this time, fast
            11 => {
                let gap = 46.0;
                let gc = c.y + (k as f32 * 0.7).cos() * (b.h / 2.0 - gap / 2.0 - 8.0);
                let v = vec2(210.0 * spd, 0.0);
                let x = b.x - 12.0;
                self.bone(vec2(x, b.y), vec2(10.0, (gc - gap / 2.0 - b.y).max(0.0)), v, false);
                self.bone(vec2(x, gc + gap / 2.0), vec2(10.0, (b.y + b.h - gc - gap / 2.0).max(0.0)), v, false);
            }
            // pincer: walls from both sides, gaps at different heights
            12 => {
                let gap = 44.0;
                for (x, vx) in [(b.x - 12.0, 150.0), (b.x + b.w + 2.0, -150.0)] {
                    let gy = gen_range(b.y + 6.0, b.y + b.h - gap - 6.0);
                    let v = vec2(vx * spd, 0.0);
                    self.bone(vec2(x, b.y), vec2(10.0, gy - b.y), v, false);
                    self.bone(vec2(x, gy + gap), vec2(10.0, b.y + b.h - gy - gap), v, false);
                }
            }
            // columns: a pale warning, then a pillar of bone
            13 => {
                let w = 26.0;
                let x = if k % 3 == 0 { (self.soul.x - w / 2.0).clamp(b.x, b.x + b.w - w) } else { gen_range(b.x, b.x + b.w - w) };
                self.delayed(vec2(x, b.y), vec2(w, b.h), 0.5, 0.3);
            }
            // rows: the same, sideways
            14 => {
                let h = 24.0;
                let y = if k % 3 == 0 { (self.soul.y - h / 2.0).clamp(b.y, b.y + b.h - h) } else { gen_range(b.y, b.y + b.h - h) };
                self.delayed(vec2(b.x, y), vec2(b.w, h), 0.5, 0.3);
            }
            // blue rain with white drops hidden in it
            15 => {
                let x = gen_range(b.x, b.x + b.w - 6.0);
                self.bone(vec2(x, b.y - 20.0), vec2(6.0, 18.0), vec2(0.0, 170.0 * spd), k % 4 != 0);
            }
            // two parallel lanterns, then one straight down the lane between them
            16 => {
                let s = self.soul;
                if k % 2 == 0 {
                    self.lantern(vec2(b.x - 60.0, s.y - 34.0), 0.0, 11.0, 0.6);
                    self.lantern(vec2(b.x - 60.0, s.y + 34.0), 0.0, 11.0, 0.6);
                } else {
                    self.lantern(vec2(s.x, b.y - 60.0), PI / 2.0, 11.0, 0.7);
                }
            }
            // the cage: lanterns burn along the box edges, closing in
            17 => {
                let inset = 14.0 + (k % 4) as f32 * 14.0;
                match k % 2 {
                    0 => {
                        self.lantern(vec2(b.x - 60.0, b.y + inset), 0.0, 10.0, 0.65);
                        self.lantern(vec2(b.x + b.w + 60.0, b.y + b.h - inset), PI, 10.0, 0.65);
                    }
                    _ => {
                        self.lantern(vec2(b.x + inset, b.y - 60.0), PI / 2.0, 10.0, 0.65);
                        self.lantern(vec2(b.x + b.w - inset, b.y + b.h + 60.0), -PI / 2.0, 10.0, 0.65);
                    }
                }
            }
            // a fan of shards flung down from his staff
            18 => {
                let from = vec2(c.x, b.y - 30.0);
                let aim = (self.soul - from).to_angle();
                for i in -2..=2 {
                    let a = aim + i as f32 * 0.22;
                    self.push_round(from, Vec2::from_angle(a) * 150.0 * spd, 4.5);
                }
            }
            // shards that ricochet off the walls
            19 => {
                let a = gen_range(0.5, 2.6);
                let mut bl = Bullet::new(vec2(gen_range(b.x + 12.0, b.x + b.w - 12.0), b.y + 8.0), Vec2::from_angle(a) * 140.0 * spd, vec2(5.0, 5.0), true);
                bl.bounce = 4;
                bl.life = 5.0;
                self.bullets.push(bl);
            }
            // wobbling shards from the right
            20 => {
                let mut bl = Bullet::new(vec2(b.x + b.w + 8.0, gen_range(b.y + 10.0, b.y + b.h - 10.0)), vec2(-120.0 * spd, 0.0), vec2(5.0, 5.0), true);
                bl.wave = gen_range(80.0, 120.0) * if k % 2 == 0 { 1.0 } else { -1.0 };
                self.bullets.push(bl);
            }
            // spirals of shards from all four corners
            21 => {
                let corners = [vec2(b.x, b.y), vec2(b.x + b.w, b.y), vec2(b.x + b.w, b.y + b.h), vec2(b.x, b.y + b.h)];
                let cpos = corners[(k % 4) as usize];
                let a = (c - cpos).to_angle() + (self.pattern_t * 3.0).sin() * 0.6;
                self.push_round(cpos, Vec2::from_angle(a) * 120.0 * spd, 4.5);
            }
            // blue walls closing from both sides, then a white wall with a gap
            22 => {
                if k % 3 == 2 {
                    let gap = 46.0;
                    let gy = gen_range(b.y + 6.0, b.y + b.h - gap - 6.0);
                    let v = vec2(-190.0 * spd, 0.0);
                    let x = b.x + b.w + 2.0;
                    self.bone(vec2(x, b.y), vec2(12.0, gy - b.y), v, false);
                    self.bone(vec2(x, gy + gap), vec2(12.0, b.y + b.h - gy - gap), v, false);
                } else {
                    self.bone(vec2(b.x - 14.0, b.y), vec2(12.0, b.h), vec2(170.0 * spd, 0.0), true);
                    self.bone(vec2(b.x + b.w + 2.0, b.y), vec2(12.0, b.h), vec2(-170.0 * spd, 0.0), true);
                }
            }
            // slam, then a burst of rain on top of you
            23 => {
                if k % 2 == 0 {
                    self.slam(gen_range(0, 4));
                } else {
                    for _ in 0..6 {
                        let x = gen_range(b.x, b.x + b.w - 6.0);
                        self.bone(vec2(x, b.y - gen_range(20.0, 90.0)), vec2(6.0, 18.0), vec2(0.0, 200.0 * spd), false);
                    }
                }
            }
            // two lanterns turning opposite each other, fast
            24 => {
                let a = self.pattern_t * 2.4;
                let rad = b.w.max(b.h) * 0.5 + 60.0;
                for off in [0.0, PI] {
                    self.lantern(c + Vec2::from_angle(a + off) * rad, a + off + PI, 9.0, 0.55);
                }
            }
            // falling gates: floors of bone dropping down, the gap drifting
            25 => {
                let gap = 54.0;
                let gx = b.x + 8.0 + ((k as f32 * 0.8).sin() * 0.5 + 0.5) * (b.w - gap - 16.0);
                let v = vec2(0.0, 120.0 * spd);
                let y = b.y - 12.0;
                self.bone(vec2(b.x, y), vec2(gx - b.x, 10.0), v, false);
                self.bone(vec2(gx + gap, y), vec2(b.x + b.w - gx - gap, 10.0), v, false);
            }
            // gates from above and walls from the left, taking turns
            26 => {
                let gap = 50.0;
                if k % 2 == 0 {
                    let gx = gen_range(b.x + 6.0, b.x + b.w - gap - 6.0);
                    let v = vec2(0.0, 130.0 * spd);
                    self.bone(vec2(b.x, b.y - 12.0), vec2(gx - b.x, 10.0), v, false);
                    self.bone(vec2(gx + gap, b.y - 12.0), vec2(b.x + b.w - gx - gap, 10.0), v, false);
                } else {
                    let gy = gen_range(b.y + 6.0, b.y + b.h - gap - 6.0);
                    let v = vec2(150.0 * spd, 0.0);
                    self.bone(vec2(b.x - 12.0, b.y), vec2(10.0, gy - b.y), v, false);
                    self.bone(vec2(b.x - 12.0, gy + gap), vec2(10.0, b.y + b.h - gy - gap), v, false);
                }
            }
            // hunting shards from every side
            27 => {
                let a = gen_range(0.0, TAU);
                let pos = c + Vec2::from_angle(a) * b.w.max(b.h) * 0.7;
                let vel = (self.soul - pos).normalize_or_zero() * 190.0 * spd;
                self.push_round(pos, vel, 5.0);
            }
            // blue flood: a blue wall sweeps across, then one sweeps down
            28 => {
                if k % 2 == 0 {
                    self.bone(vec2(b.x - 14.0, b.y), vec2(12.0, b.h), vec2(230.0 * spd, 0.0), true);
                } else {
                    self.bone(vec2(b.x, b.y - 14.0), vec2(b.w, 12.0), vec2(0.0, 160.0 * spd), true);
                }
            }
            // a grid of lanterns: three down, then three across
            29 => {
                if k % 2 == 0 {
                    let off = gen_range(0.0, b.w / 3.0);
                    for i in 0..3 {
                        let x = b.x + off + i as f32 * b.w / 3.0;
                        self.lantern(vec2(x, b.y - 60.0), PI / 2.0, 10.0, 0.7);
                    }
                } else {
                    let off = gen_range(0.0, b.h / 3.0);
                    for i in 0..3 {
                        let y = b.y + off + i as f32 * b.h / 3.0;
                        self.lantern(vec2(b.x - 60.0, y), 0.0, 10.0, 0.7);
                    }
                }
            }
            // a star of five lanterns through the middle
            30 => {
                let base = self.pattern_t * 0.5 + k as f32 * 0.3;
                let rad = b.w.max(b.h) * 0.5 + 60.0;
                for i in 0..5 {
                    let a = base + i as f32 * TAU / 5.0;
                    self.lantern(c + Vec2::from_angle(a) * rad, a + PI, 9.0, 0.9);
                }
            }
            // slammed into one wall, then straight into the other
            31 => {
                let side = (k / 2) % 2 * 2 + k % 2;
                self.slam(side);
            }
            // a ring of shards closing on wherever you stand, one gap
            32 => {
                let n = 14;
                let gap = gen_range(0, n);
                for i in 0..n {
                    if (i + n - gap) % n < 3 {
                        continue;
                    }
                    let dir = Vec2::from_angle(i as f32 / n as f32 * TAU);
                    self.push_round(self.soul + dir * 95.0, -dir * 70.0 * spd, 4.5);
                }
            }
            // stairs: floor bones climbing higher, ceiling bones dropping lower
            33 => {
                let step = (k % 5) as f32 / 4.0;
                let v = vec2(-180.0 * spd, 0.0);
                let x = b.x + b.w + 2.0;
                let low = 20.0 + step * (b.h - 80.0);
                self.bone(vec2(x, b.y + b.h - low), vec2(10.0, low), v, false);
                self.bone(vec2(x, b.y), vec2(10.0, (b.h - low - 56.0).max(0.0)), v, false);
            }
            // a whirlpool of curving shards
            34 => {
                let n = 8;
                let off = gen_range(0.0, TAU);
                let rad = b.w.max(b.h) * 0.75;
                let dir = if k % 2 == 0 { 1.0 } else { -1.0 };
                for i in 0..n {
                    let a = off + i as f32 / n as f32 * TAU;
                    let inward = -Vec2::from_angle(a) * 60.0 * spd;
                    let tangent = Vec2::from_angle(a + PI / 2.0) * 70.0 * spd * dir;
                    let mut bl = Bullet::new(c + Vec2::from_angle(a) * rad, inward + tangent, vec2(4.5, 4.5), true);
                    bl.curve = 0.6 * dir;
                    self.bullets.push(bl);
                }
            }
            // snap shots: lanterns with almost no warning
            35 => self.lantern_at_soul(gen_range(0.0, TAU), 0.42),
            // two channels at once, from both sides
            36 => {
                let gap = 52.0;
                for (x, vx, ph) in [(b.x - 12.0, 160.0, 0.0), (b.x + b.w + 2.0, -160.0, 1.6)] {
                    let gc = c.y + (k as f32 * 0.6 + ph).sin() * (b.h / 2.0 - gap / 2.0 - 8.0);
                    let v = vec2(vx * spd, 0.0);
                    self.bone(vec2(x, b.y), vec2(10.0, (gc - gap / 2.0 - b.y).max(0.0)), v, false);
                    self.bone(vec2(x, gc + gap / 2.0), vec2(10.0, (b.y + b.h - gc - gap / 2.0).max(0.0)), v, false);
                }
            }
            // sideways rain: little bones from both walls
            37 => {
                let y = gen_range(b.y + 4.0, b.y + b.h - 10.0);
                if k % 2 == 0 {
                    self.bone(vec2(b.x - 20.0, y), vec2(18.0, 6.0), vec2(190.0 * spd, 0.0), false);
                } else {
                    self.bone(vec2(b.x + b.w + 2.0, y), vec2(18.0, 6.0), vec2(-190.0 * spd, 0.0), false);
                }
            }
            // a sweep: lantern after lantern marching across the box
            38 => {
                let n = 7;
                let i = k % n;
                let fwd = (k / n) % 2 == 0;
                let f = if fwd { i } else { n - 1 - i } as f32 / (n - 1) as f32;
                let x = b.x + 12.0 + f * (b.w - 24.0);
                self.lantern(vec2(x, b.y - 60.0), PI / 2.0, 12.0, 0.55);
            }
            // blue from the left and white with a gap from the right, crossing
            39 => {
                let gap = 48.0;
                self.bone(vec2(b.x - 14.0, b.y), vec2(12.0, b.h), vec2(150.0 * spd, 0.0), true);
                let gy = gen_range(b.y + 6.0, b.y + b.h - gap - 6.0);
                let v = vec2(-150.0 * spd, 0.0);
                let x = b.x + b.w + 2.0;
                self.bone(vec2(x, b.y), vec2(12.0, gy - b.y), v, false);
                self.bone(vec2(x, gy + gap), vec2(12.0, b.y + b.h - gy - gap), v, false);
            }
            // anything at all
            40 => {
                let pick = gen_range(1, 40) as u8;
                self.samiel_emit(pick, k, spd);
            }
            _ => {}
        }
    }

    /// A pale warning, then a slab of bone that bursts up for a moment.
    fn delayed(&mut self, pos: Vec2, size: Vec2, warn: f32, hold: f32) {
        let mut bl = Bullet::new(pos, Vec2::ZERO, size, false);
        bl.delay = warn;
        bl.life = warn + hold;
        self.bullets.push(bl);
    }
}

fn samiel_interval(id: u8) -> f32 {
    match id {
        1 => 0.75,
        2 => 0.42,
        3 => 1.0,
        4 => 0.6,
        5 => 0.85,
        6 => 0.11,
        7 => 0.55,
        8 => 0.95,
        9 => 1.25,
        10 => 0.32,
        11 => 0.38,
        12 => 1.1,
        13 => 0.5,
        14 => 0.5,
        15 => 0.09,
        16 => 0.8,
        17 => 0.9,
        18 => 0.7,
        19 => 0.45,
        20 => 0.3,
        21 => 0.07,
        22 => 0.9,
        23 => 0.7,
        24 => 0.28,
        25 => 0.6,
        26 => 0.7,
        27 => 0.3,
        28 => 1.0,
        29 => 1.1,
        30 => 1.6,
        31 => 0.5,
        32 => 1.4,
        33 => 0.4,
        34 => 1.2,
        35 => 0.5,
        36 => 0.5,
        37 => 0.13,
        38 => 0.18,
        39 => 1.2,
        40 => 0.35,
        _ => 1.0,
    }
}

/// A bone: a bar with rounded knobs at both ends.
fn draw_bone(pos: Vec2, size: Vec2, c: Color) {
    draw_rectangle(pos.x, pos.y, size.x, size.y, c);
    let r = size.x.min(size.y) * 0.62;
    if size.x.max(size.y) < r * 4.0 {
        return;
    }
    if size.y >= size.x {
        for y in [pos.y + r, pos.y + size.y - r] {
            draw_circle(pos.x + size.x * 0.25, y, r, c);
            draw_circle(pos.x + size.x * 0.75, y, r, c);
        }
    } else {
        for x in [pos.x + r, pos.x + size.x - r] {
            draw_circle(x, pos.y + size.y * 0.25, r, c);
            draw_circle(x, pos.y + size.y * 0.75, r, c);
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
    /// only hurts while moving
    pub blue: bool,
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
                .flat_map(|b| {
                    if b.beam {
                        let d = Vec2::from_angle(b.ang);
                        (0..(b.size.x / 10.0) as usize)
                            .map(|i| BotBullet { pos: b.pos + d * (i as f32 * 10.0), vel: Vec2::ZERO, size: vec2(b.size.y, b.size.y), round: true, delay: b.delay, curve: 0.0, blue: false })
                            .collect::<Vec<_>>()
                    } else {
                        vec![BotBullet { pos: b.pos, vel: b.vel, size: b.size, round: b.round, delay: b.delay, curve: b.curve, blue: b.blue }]
                    }
                })
                .collect(),
            box_rect: self.box_rect,
            ready: self.mercy >= e.mercy_needed,
            turn: self.turn,
            enemy_hp: self.hp,
        }
    }
}
