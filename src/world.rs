//! Top-down overworld: rooms built from text maps, NPCs, shops, save
//! lanterns, visible encounters, Mote the companion, the map with lantern
//! fast travel, and the pocket inventory.

use crate::audio::{sfx, Sfx};
use crate::battle::item_label;
use crate::data::*;
use crate::sprite::draw_enemy_mq;
use crate::text::*;
use crate::{AfterDlg, Game, Pending};
use macroquad::prelude::*;

pub const TILE: f32 = 32.0;
/// Left edge of the HUD text.
pub const OX: f32 = 80.0;
/// The part of the screen the world is drawn in (the HUD sits below it).
pub const VIEW: Rect = Rect { x: 0.0, y: 0.0, w: 800.0, h: 472.0 };
const HALF: f32 = 10.0;

pub fn solid(c: char) -> bool {
    matches!(c, '#' | '~' | 'T' | 'S')
}

pub fn tile_center(x: i32, y: i32) -> Vec2 {
    vec2(x as f32 * TILE + TILE / 2.0, y as f32 * TILE + TILE / 2.0)
}

pub fn tile_of(p: Vec2) -> (i32, i32) {
    ((p.x / TILE).floor() as i32, (p.y / TILE).floor() as i32)
}

/// Stable pseudo-random number in 0..1 for a tile (for decorations).
fn hash(x: i32, y: i32, k: u32) -> f32 {
    let mut h = (x as u32).wrapping_mul(374761393) ^ (y as u32).wrapping_mul(668265263) ^ k.wrapping_mul(2246822519);
    h = (h ^ (h >> 13)).wrapping_mul(1274126177);
    (h ^ (h >> 16)) as f32 / u32::MAX as f32
}

fn mix(a: Color, b: Color, k: f32) -> Color {
    Color::new(a.r + (b.r - a.r) * k, a.g + (b.g - a.g) * k, a.b + (b.b - a.b) * k, a.a + (b.a - a.a) * k)
}

fn scale(c: Color, k: f32, add: f32) -> Color {
    Color::new((c.r * k + add).min(1.0), (c.g * k + add).min(1.0), (c.b * k + add).min(1.0), c.a)
}

/// A wandering creature's live position (one per encounter in the room).
#[derive(Clone)]
pub struct Roam {
    pub pos: Vec2,
    pub home: Vec2,
    pub goal: Vec2,
    pub wait: f32,
}

pub struct ShopUi {
    pub keeper: String,
    pub stock: Vec<usize>,
    pub sel: usize,
}

impl Game {
    pub fn room(&self) -> Option<&RoomCfg> {
        self.data.rooms.get(self.run.room)
    }

    pub fn area_name(&self, room: usize) -> String {
        let n = self.data.rooms.get(room).map_or("", |r| r.name.as_str());
        // generated rooms are "Area Name 7"
        match n.rsplit_once(' ') {
            Some((a, num)) if num.chars().all(|c| c.is_ascii_digit()) => a.to_string(),
            _ => n.to_string(),
        }
    }

    pub fn spawn_in_room(&mut self, room: usize, ch: char) {
        let room = room.min(self.data.rooms.len().saturating_sub(1));
        let r = self.data.rooms.get(room);
        let (x, y) = r.and_then(|r| r.find(ch).or(r.find('P'))).unwrap_or((1, 1));
        let mut p = tile_center(x, y);
        // Lanterns are solid, so stand next to one.
        if ch == 'S' {
            if let Some(r) = r {
                for (dx, dy) in [(0, 1), (1, 0), (-1, 0), (0, -1)] {
                    if !solid(r.tile(x + dx, y + dy)) {
                        p = tile_center(x + dx, y + dy);
                        break;
                    }
                }
            }
        }
        self.arrive(room, p);
    }

    /// Walks in through a doorway: arrive at `p` (pixels) in `room`.
    pub fn spawn_at(&mut self, room: usize, p: Vec2) {
        let room = room.min(self.data.rooms.len().saturating_sub(1));
        let center = tile_center(tile_of(p).0, tile_of(p).1);
        self.arrive(room, center);
        if !self.blocked(p) {
            self.run.x = p.x;
            self.run.y = p.y;
        }
    }

    fn arrive(&mut self, room: usize, p: Vec2) {
        let old_area = self.area_name(self.run.room);
        let first = !self.run.visited.contains(&room);
        self.run.room = room;
        self.run.x = p.x;
        self.run.y = p.y;
        self.door_lock = true;
        self.mote_trail.clear();
        self.ignore_enc = None;
        if !self.run.visited.contains(&self.run.room) {
            self.run.visited.push(self.run.room);
        }
        self.roam = self
            .room()
            .map(|r| {
                r.encounters
                    .iter()
                    .map(|e| {
                        let c = tile_center(e.x, e.y);
                        Roam { pos: c, home: c, goal: c, wait: 1.0 }
                    })
                    .collect()
            })
            .unwrap_or_default();
        let new_area = self.area_name(self.run.room);
        if !self.run.splits.iter().any(|(a, _)| *a == new_area) {
            self.run.splits.push((new_area.clone(), self.run.play_time));
        }
        if first || new_area != old_area {
            self.banner = Some((new_area, 3.0));
        }
    }

    /// Where encounter `i` currently is (creatures wander).
    pub fn enc_pos(&self, i: usize) -> Vec2 {
        if let Some(r) = self.roam.get(i) {
            return r.pos;
        }
        self.room().and_then(|r| r.encounters.get(i)).map_or(Vec2::ZERO, |e| tile_center(e.x, e.y))
    }

    /// Creatures wander near home, and chase you when you get close.
    fn update_roam(&mut self, dt: f32, player: Vec2) {
        let Some(room) = self.room().cloned() else { return };
        if self.roam.len() != room.encounters.len() {
            return;
        }
        let creature_blocked = |p: Vec2| {
            [(-8.0, -8.0), (8.0, -8.0), (-8.0, 8.0), (8.0, 8.0)].iter().any(|(dx, dy)| {
                let (tx, ty) = tile_of(p + vec2(*dx, *dy));
                let c = room.tile(tx, ty);
                let edge = tx <= 0 || ty <= 0 || tx >= room.width() - 1 || ty >= room.height() - 1;
                solid(c) || edge || matches!(c, '<' | '>' | 'H' | 'R' | 'G')
            }) || room.npcs.iter().any(|n| tile_center(n.x, n.y).distance(p) < 26.0)
        };
        for (i, enc) in room.encounters.iter().enumerate() {
            let boss = self.data.enemies.get(enc.enemy).is_some_and(|e| e.is_boss);
            if boss || self.run.cleared.contains(&(self.run.room, i)) || self.ignore_enc == Some((self.run.room, i)) {
                continue;
            }
            let r = &mut self.roam[i];
            let chasing = r.pos.distance(player) < 120.0 && r.home.distance(player) < 200.0;
            let speed = if chasing { 55.0 } else { 28.0 };
            if chasing {
                r.goal = player;
            } else {
                r.wait -= dt;
                if r.wait <= 0.0 || r.pos.distance(r.goal) < 2.0 {
                    if r.wait <= 0.0 {
                        r.wait = macroquad::rand::gen_range(1.5, 3.5);
                        r.goal = r.home + vec2(macroquad::rand::gen_range(-48.0, 48.0), macroquad::rand::gen_range(-48.0, 48.0));
                    }
                }
            }
            let d = r.goal - r.pos;
            if d.length() > 1.0 {
                let step = d.normalize() * speed * dt;
                let mut np = r.pos;
                if !creature_blocked(np + vec2(step.x, 0.0)) {
                    np.x += step.x;
                }
                if !creature_blocked(np + vec2(0.0, step.y)) {
                    np.y += step.y;
                }
                if np == r.pos && !chasing {
                    r.goal = r.home;
                }
                r.pos = np;
            }
        }
    }

    /// Whether a side quest's goal has been met.
    fn quest_ready(&self, q: &QuestCfg) -> bool {
        let r = &self.run;
        match q.kind {
            0 => r.inventory.contains(&q.target),
            1 => r.boss_fate.iter().any(|&(e, spared)| e == q.target && spared),
            2 => r.visited.contains(&q.target),
            3 => r.fragments.len() as u32 >= q.count,
            _ => r.notes_read.len() as u32 >= q.count,
        }
    }

    /// What a quest-giver says (and starting or finishing their quest).
    fn talk_quest(&mut self, qi: usize) -> Vec<String> {
        let Some(q) = self.data.quests.get(qi).cloned() else { return vec![] };
        if self.run.quests_done.contains(&qi) {
            return vec!["Thank you again, little star. I won't forget it.".into()];
        }
        if !self.run.quests_started.contains(&qi) {
            self.run.quests_started.push(qi);
            let mut l = q.offer.clone();
            l.push(format!("(New side quest: {}.)", q.name));
            return l;
        }
        if !self.quest_ready(&q) {
            return vec![q.reminder.clone()];
        }
        if q.kind == 0 {
            if let Some(slot) = self.run.inventory.iter().position(|&i| i == q.target) {
                self.run.inventory.remove(slot);
            }
        }
        self.run.quests_done.push(qi);
        self.run.friendship = (self.run.friendship + 5).min(100);
        self.run.gold += q.reward_gold;
        let mut l = q.done.clone();
        l.push(format!("(Side quest complete: {}! You got {:.0} gold.)", q.name, q.reward_gold));
        if let Some(it) = usize::try_from(q.reward_item).ok().and_then(|i| self.data.items.get(i).map(|it| (i, it.name.clone()))) {
            self.run.inventory.push(it.0);
            l.push(format!("(You got the {}!)", it.1));
        }
        sfx(Sfx::LevelUp);
        l
    }

    pub fn blocked(&self, p: Vec2) -> bool {
        if self.cheats.noclip {
            return false;
        }
        let Some(room) = self.room() else { return false };
        for (dx, dy) in [(-HALF, -HALF), (HALF, -HALF), (-HALF, HALF), (HALF, HALF)] {
            let (tx, ty) = tile_of(p + vec2(dx, dy));
            if solid(room.tile(tx, ty)) {
                return true;
            }
        }
        room.npcs.iter().any(|n| {
            let c = tile_center(n.x, n.y);
            (p.x - c.x).abs() < HALF + 12.0 && (p.y - c.y).abs() < HALF + 12.0
        })
    }

    /// Encounter `i` of the current room is beaten, spared, or not here this
    /// run (Samiel only waits for a star that has spared no one).
    pub fn enc_gone(&self, i: usize) -> bool {
        if self.run.cleared.contains(&(self.run.room, i)) {
            return true;
        }
        let samiel = self
            .room()
            .and_then(|r| r.encounters.get(i))
            .and_then(|e| self.data.enemies.get(e.enemy))
            .is_some_and(|e| e.samiel);
        samiel && !crate::story::samiel_waits(&self.run)
    }

    /// A boss in this room that hasn't been beaten or spared yet.
    pub fn boss_here(&self) -> Option<usize> {
        let room = self.room()?;
        room.encounters.iter().enumerate().find_map(|(i, e)| {
            let boss = self.data.enemies.get(e.enemy).is_some_and(|en| en.is_boss);
            (boss && !self.enc_gone(i)).then_some(e.enemy)
        })
    }

    /// Lanterns you can travel to (every lantern in master mode).
    fn travel_list(&self) -> Vec<usize> {
        if self.master {
            return (0..self.data.rooms.len().min(100)).filter(|&i| self.data.rooms[i].map.iter().any(|l| l.contains('S'))).collect();
        }
        self.run.lanterns.clone()
    }

    pub fn near_lantern(&self) -> bool {
        let Some(room) = self.room() else { return false };
        let (tx, ty) = tile_of(vec2(self.run.x, self.run.y));
        (-1..=1).any(|dy| (-1..=1).any(|dx| room.tile(tx + dx, ty + dy) == 'S'))
    }

    pub fn update_world(&mut self, dt: f32) {
        self.run.play_time += dt;
        if let Some(d) = &mut self.dialogue {
            if d.update(dt, self.data.battle.text_speed) {
                self.dialogue = None;
                match self.after_dialogue.take() {
                    Some(AfterDlg::Shop(keeper, stock)) => self.shop = Some(ShopUi { keeper, stock, sel: 0 }),
                    Some(AfterDlg::Battle(e, src)) => self.begin(Pending::Battle(e, src)),
                    None => {}
                }
            }
            return;
        }
        if self.shop.is_some() {
            self.update_shop();
            return;
        }
        if self.map_open {
            self.update_map();
            return;
        }
        if self.inv_open {
            self.update_inventory();
            return;
        }
        // first visit story scenes
        if let Some((i, b)) = self.data.story.iter().enumerate().find(|(i, b)| b.room == self.run.room && !self.run.beats.contains(i)) {
            let lines = b.lines.clone();
            self.run.beats.push(i);
            if !(self.run.mote_left && lines.iter().any(|l| l.starts_with("[Mote]"))) {
                self.dialogue = Some(Dialogue::scene(lines));
                return;
            }
        }
        if pressed_items() {
            self.inv_open = true;
            self.inv_sel = 0;
            sfx(Sfx::Select);
            return;
        }
        if pressed_map() {
            self.open_map();
            return;
        }
        if pressed_code() {
            self.open_entry(crate::EntryKind::Code);
            return;
        }

        // movement
        let dir = move_dir();
        let run_mul = if run_held() { 1.6 } else { 1.0 };
        let step = dir * self.data.player.walk_speed * run_mul * (1.0 + self.run.speed_bonus) * dt;
        let pos = vec2(self.run.x, self.run.y);
        let mut np = pos;
        if !self.blocked(np + vec2(step.x, 0.0)) {
            np.x += step.x;
        }
        if !self.blocked(np + vec2(0.0, step.y)) {
            np.y += step.y;
        }
        let Some(room) = self.room().cloned() else { return };
        let (tx, ty) = tile_of(np);
        self.update_roam(dt, np);

        // A boss blocks the way forward.
        if matches!(room.tile(tx, ty), '>' | 'G') && self.boss_here().is_some() && !self.cheats.noclip {
            if self.toast.is_none() {
                self.toast("Something powerful blocks the way...");
                sfx(Sfx::Deny);
            }
            np = pos;
        }
        self.run.x = np.x;
        self.run.y = np.y;
        if dir != Vec2::ZERO {
            self.facing = dir;
            self.walk_t += dt;
            self.mote_trail.push_back(np);
            if self.mote_trail.len() > 18 {
                self.mote_trail.pop_front();
            }
        }
        let (tx, ty) = tile_of(np);

        // doorways: walk through a gap in the outer wall into the next room
        if !self.door_lock {
            if let Some(&(_, (to, x, y))) = crate::content::doorways(&self.data.rooms, self.run.room).iter().find(|(t, _)| *t == (tx, ty)) {
                // arrive one step inside, facing the same way
                let (w, h) = (room.width(), room.height());
                let out = if tx == 0 {
                    (-1, 0)
                } else if tx == w - 1 {
                    (1, 0)
                } else if ty == 0 {
                    (0, -1)
                } else if ty == h - 1 {
                    (0, 1)
                } else {
                    (0, 0)
                };
                // keep your place across the doorway, so you come out lined up
                let off = np - tile_center(tx, ty);
                let side = if out.0 != 0 { vec2(0.0, off.y) } else { vec2(off.x, 0.0) };
                self.begin(Pending::Enter(to, tile_center(x + out.0, y + out.1) + side));
                return;
            }
        }
        let edge = tx <= 0 || ty <= 0 || tx >= room.width() - 1 || ty >= room.height() - 1;

        // doors
        match room.tile(tx, ty) {
            '>' if !self.door_lock && self.run.room + 1 < self.data.rooms.len() => {
                self.begin(Pending::Room(self.run.room + 1, 'P'));
                return;
            }
            '<' if !self.door_lock && self.run.room > 0 => {
                self.begin(Pending::Room(self.run.room - 1, '>'));
                return;
            }
            // a shimmering wall leads to a hidden room, and back
            'H' if !self.door_lock && room.secret_to.is_some_and(|r| r < self.data.rooms.len()) => {
                self.begin(Pending::Room(room.secret_to.unwrap_or(0), 'P'));
                return;
            }
            'R' if !self.door_lock && room.hidden_from.is_some_and(|r| r < self.data.rooms.len()) => {
                self.begin(Pending::Room(room.hidden_from.unwrap_or(0), 'H'));
                return;
            }
            '>' | '<' | 'H' | 'R' => {}
            _ if edge => {}
            _ => self.door_lock = false,
        }

        // star fragments
        if room.tile(tx, ty) == '*' && !self.run.fragments.contains(&(self.run.room, tx, ty)) {
            self.run.fragments.push((self.run.room, tx, ty));
            let total = crate::content::fragment_count(&self.data);
            self.toast(format!("Star fragment found! ({} / {total})", self.run.fragments.len()));
            sfx(Sfx::Spare);
        }

        // encounters
        if !self.cheats.no_encounters {
            if let Some((r, i)) = self.ignore_enc {
                if r != self.run.room || self.enc_pos(i).distance(np) > 60.0 {
                    self.ignore_enc = None;
                }
            }
            for (i, enc) in room.encounters.iter().enumerate() {
                if self.enc_gone(i) || self.ignore_enc == Some((self.run.room, i)) {
                    continue;
                }
                if np.distance(self.enc_pos(i)) < 26.0 {
                    let src = Some((self.run.room, i));
                    let intro = self.data.enemies.get(enc.enemy).map(|e| e.intro.clone()).unwrap_or_default();
                    let intro: Vec<String> = if self.run.mote_left {
                        intro.into_iter().filter(|l| !l.starts_with("[Mote]")).collect()
                    } else {
                        intro
                    };
                    if intro.is_empty() {
                        self.begin(Pending::Battle(enc.enemy, src));
                    } else {
                        // step back so the scene doesn't retrigger
                        self.run.x = pos.x;
                        self.run.y = pos.y;
                        self.dialogue = Some(Dialogue::scene(intro));
                        self.after_dialogue = Some(AfterDlg::Battle(enc.enemy, src));
                    }
                    return;
                }
            }
        }

        // interact
        if confirm() {
            let probe = np + self.facing * 22.0;
            if let Some((i, n)) = room.npcs.iter().enumerate().find(|(_, n)| tile_center(n.x, n.y).distance(probe) < 30.0) {
                let mut lines = n.lines.clone();
                let key = (self.run.room, i);
                if n.note && !self.run.notes_read.contains(&self.run.room) {
                    self.run.notes_read.push(self.run.room);
                }
                if let Some(qi) = n.quest {
                    lines = self.talk_quest(qi);
                }
                if n.gives_item >= 0 && !self.run.given.contains(&key) {
                    if let Some(it) = self.data.items.get(n.gives_item as usize) {
                        lines.push(format!("(You got the {}!)", it.name));
                        self.run.inventory.push(n.gives_item as usize);
                        self.run.given.push(key);
                    }
                }
                if !n.shop.is_empty() {
                    self.after_dialogue = Some(AfterDlg::Shop(n.name.clone(), n.shop.clone()));
                }
                self.dialogue = Some(Dialogue::new(n.name.clone(), lines));
                sfx(Sfx::Select);
                return;
            }
            if self.near_lantern() {
                self.run.hp = self.run.max_hp(&self.data);
                if !self.run.lanterns.contains(&self.run.room) {
                    self.run.lanterns.push(self.run.room);
                }
                self.save_game();
                sfx(Sfx::Save);
                let mut lines = vec![format!(
                    "The lantern's warm light washes over you. HP restored, game saved. ({}, {})",
                    room.name,
                    crate::fmt_time(self.run.play_time)
                )];
                if self.run.lanterns.len() > 1 {
                    lines.push("(Press M by a lantern to travel to any lantern you've lit.)".into());
                }
                self.dialogue = Some(Dialogue::new("", lines));
            }
        }
    }

    fn update_inventory(&mut self) {
        let n = self.run.inventory.len();
        if cancel() || pressed_items() {
            self.inv_open = false;
            sfx(Sfx::Back);
            return;
        }
        if n == 0 {
            return;
        }
        self.inv_sel = self.inv_sel.min(n - 1);
        if pressed_up() {
            self.inv_sel = (self.inv_sel + n - 1) % n;
            sfx(Sfx::Move);
        }
        if pressed_down() {
            self.inv_sel = (self.inv_sel + 1) % n;
            sfx(Sfx::Move);
        }
        if confirm() {
            let text = self.run.use_item(self.inv_sel, &self.data);
            self.inv_open = false;
            self.dialogue = Some(Dialogue::new("", vec![text]));
        }
    }

    fn update_shop(&mut self) {
        let Some(shop) = &mut self.shop else { return };
        let n = shop.stock.len();
        if cancel() || n == 0 {
            self.shop = None;
            sfx(Sfx::Back);
            return;
        }
        if pressed_up() {
            shop.sel = (shop.sel + n - 1) % n;
            sfx(Sfx::Move);
        }
        if pressed_down() {
            shop.sel = (shop.sel + 1) % n;
            sfx(Sfx::Move);
        }
        if confirm() {
            let id = shop.stock[shop.sel];
            let Some(it) = self.data.items.get(id).cloned() else { return };
            if self.run.gold >= it.price {
                self.run.gold -= it.price;
                self.run.inventory.push(id);
                self.run.bought += 1;
                sfx(Sfx::Buy);
                self.toast(format!("Bought the {}!", it.name));
            } else {
                sfx(Sfx::Deny);
                self.toast("Not enough gold.");
            }
        }
    }

    fn open_map(&mut self) {
        self.map_open = true;
        sfx(Sfx::Select);
        let mut l = self.travel_list();
        l.sort_unstable();
        self.map_sel = l.iter().position(|&r| r == self.run.room).unwrap_or(0);
    }

    fn update_map(&mut self) {
        if cancel() || pressed_map() {
            self.map_open = false;
            sfx(Sfx::Back);
            return;
        }
        if !self.near_lantern() && !self.master {
            return;
        }
        let mut l = self.travel_list();
        l.sort_unstable();
        let n = l.len();
        if n == 0 {
            return;
        }
        if pressed_left() || pressed_up() {
            self.map_sel = (self.map_sel + n - 1) % n;
            sfx(Sfx::Move);
        }
        if pressed_right() || pressed_down() {
            self.map_sel = (self.map_sel + 1) % n;
            sfx(Sfx::Move);
        }
        if confirm() {
            let target = l[self.map_sel.min(n - 1)];
            self.map_open = false;
            if target != self.run.room {
                self.begin(Pending::Travel(target));
            }
        }
    }

    // ------------------------------------------------------------- draw ---

    /// Where the room's top-left corner is drawn on screen. A room that fits
    /// is centred; a bigger one scrolls to follow you, stopping at its walls.
    pub fn view_origin(&self) -> Vec2 {
        if let Some(o) = self.export_origin {
            return o;
        }
        let Some(room) = self.room() else { return vec2(VIEW.x, VIEW.y) };
        let size = vec2(room.width() as f32, room.height() as f32) * TILE;
        let axis = |start: f32, view: f32, size: f32, p: f32| {
            if size <= view { (start + (view - size) / 2.0).floor() } else { (start + view / 2.0 - p).clamp(start + view - size, start).floor() }
        };
        vec2(axis(VIEW.x, VIEW.w, size.x, self.run.x), axis(VIEW.y, VIEW.h, size.y, self.run.y))
    }

    pub fn draw_world(&self) {
        let Some(room) = self.room() else {
            center_text("No rooms! Add one in the admin panel (F1).", 300.0, 26, WHITE);
            return;
        };
        let t = self.time;
        let floor = col(room.floor_color);
        let wall = scale(floor, 1.5, 0.1);
        let boss_gate = self.boss_here().is_some();
        let o = self.view_origin();
        let (rw, rh) = (room.width() as f32 * TILE, room.height() as f32 * TILE);
        let (w, h) = (room.width(), room.height());
        // what's on screen (all of it when exporting pictures of the rooms)
        let view = if self.export_origin.is_some() { Rect::new(o.x, o.y, rw, rh) } else { VIEW };

        for (y, row) in room.map.iter().enumerate() {
            for (x, ch) in row.chars().enumerate() {
                let (xi, yi) = (x as i32, y as i32);
                let px = o.x + x as f32 * TILE;
                let py = o.y + y as f32 * TILE;
                // only what's on screen
                if px > view.x + view.w || py > view.y + view.h || px + TILE < view.x || py + TILE < view.y - TILE {
                    continue;
                }
                let doorway = (xi == 0 || yi == 0 || xi == w - 1 || yi == h - 1) && !solid(ch) && !matches!(ch, 'H' | 'R' | '<' | '>');
                let checker = if (x + y) % 2 == 0 { floor } else { scale(floor, 1.12, 0.01) };
                let ground = |checker: Color| {
                    draw_rectangle(px, py, TILE, TILE, checker);
                    for k in 0..3 {
                        if hash(xi, yi, k) < 0.45 {
                            let sx = px + 4.0 + hash(xi, yi, k + 10) * 24.0;
                            let sy = py + 4.0 + hash(xi, yi, k + 20) * 24.0;
                            draw_rectangle(sx, sy, 2.0, 2.0, scale(checker, 1.45, 0.03));
                        }
                    }
                };
                match ch {
                    '#' => {
                        let below_open = room.tile(xi, yi + 1) != '#';
                        draw_rectangle(px, py, TILE, TILE, wall);
                        // bricks
                        let line = scale(wall, 0.7, 0.0);
                        for r in 0..2 {
                            let by = py + r as f32 * 16.0;
                            draw_line(px, by, px + TILE, by, 1.0, line);
                            let off = if (r + y) % 2 == 0 { 8.0 } else { 24.0 };
                            draw_line(px + off, by, px + off, by + 16.0, 1.0, line);
                        }
                        draw_rectangle(px, py, TILE, 3.0, scale(wall, 1.25, 0.05));
                        if below_open {
                            draw_rectangle(px, py + TILE - 9.0, TILE, 9.0, scale(wall, 0.55, 0.0));
                            draw_rectangle(px, py + TILE, TILE, 5.0, Color::new(0.0, 0.0, 0.0, 0.3));
                        }
                    }
                    // in the Underworld, water is a lake of fire
                    '~' if room.underworld => {
                        let w = 0.75 + 0.25 * (t * 2.2 + x as f32 * 0.9 + y as f32 * 0.6).sin();
                        draw_rectangle(px, py, TILE, TILE, Color::new(0.85 * w, 0.22 * w, 0.02, 1.0));
                        for k in 0..2 {
                            let bx = px + 6.0 + hash(xi, yi, k) * 20.0;
                            let ph = (t * 1.3 + hash(xi, yi, k + 5) * 6.0).fract();
                            let r = 2.0 + ph * 4.0;
                            draw_circle(bx, py + 22.0 - ph * 12.0, r, Color::new(1.0, 0.75, 0.2, 0.7 * (1.0 - ph)));
                        }
                        draw_line(px + 4.0, py + 10.0 + (t * 3.0 + x as f32).sin() * 2.0, px + 20.0, py + 10.0, 2.0, Color::new(1.0, 0.85, 0.3, 0.5));
                    }
                    '~' => {
                        let w = 0.5 + 0.1 * ((t * 2.0 + x as f32 * 0.7 + y as f32 * 0.4).sin());
                        draw_rectangle(px, py, TILE, TILE, Color::new(0.08, 0.22 * w + 0.1, 0.5 * w + 0.2, 1.0));
                        for k in 0..2 {
                            let wy = py + 9.0 + k as f32 * 13.0 + (t * 2.5 + x as f32 + k as f32).sin() * 2.0;
                            let wx = px + 4.0 + hash(xi, yi, k) * 12.0;
                            draw_line(wx, wy, wx + 10.0, wy, 2.0, Color::new(0.6, 0.85, 1.0, 0.4));
                        }
                        // foam at the shore
                        for (dx, dy, rx, ry, rw, rh) in [(0, -1, 0.0, 0.0, TILE, 3.0), (0, 1, 0.0, TILE - 3.0, TILE, 3.0), (-1, 0, 0.0, 0.0, 3.0, TILE), (1, 0, TILE - 3.0, 0.0, 3.0, TILE)] {
                            if room.tile(xi + dx, yi + dy) != '~' {
                                draw_rectangle(px + rx, py + ry, rw, rh, Color::new(0.8, 0.95, 1.0, 0.35 + 0.15 * (t * 3.0 + x as f32).sin()));
                            }
                        }
                        if hash(xi, yi, 7) < 0.15 {
                            let a = (t * 1.5 + hash(xi, yi, 8) * 6.0).sin().max(0.0);
                            draw_spark(vec2(px + 16.0, py + 16.0), 3.0, Color::new(1.0, 1.0, 0.8, a));
                        }
                    }
                    'T' => {
                        ground(checker);
                        let sway = (t * 1.3 + x as f32).sin() * 1.5;
                        draw_ellipse(px + 16.0, py + 29.0, 12.0, 4.0, 0.0, Color::new(0.0, 0.0, 0.0, 0.3));
                        draw_rectangle(px + 13.0, py + 16.0, 6.0, 13.0, Color::new(0.35, 0.22, 0.15, 1.0));
                        let leaf = mix(Color::new(0.15, 0.42, 0.3, 1.0), floor, 0.15);
                        draw_circle(px + 16.0 + sway, py + 12.0, 13.0, scale(leaf, 0.75, 0.0));
                        draw_circle(px + 13.0 + sway, py + 9.0, 9.0, leaf);
                        draw_circle(px + 11.0 + sway, py + 7.0, 4.0, scale(leaf, 1.4, 0.05));
                    }
                    'S' => {
                        ground(checker);
                        let g = 0.18 + 0.1 * (t * 3.0).sin();
                        draw_circle(px + 16.0, py + 16.0, 30.0, Color::new(1.0, 0.85, 0.4, g * 0.4));
                        draw_circle(px + 16.0, py + 16.0, 18.0, Color::new(1.0, 0.85, 0.4, g));
                        draw_rectangle(px + 14.0, py + 18.0, 4.0, 13.0, Color::new(0.3, 0.25, 0.2, 1.0));
                        draw_rectangle(px + 9.0, py + 4.0, 14.0, 15.0, Color::new(0.25, 0.2, 0.15, 1.0));
                        let c = vec2(px + 16.0, py + 11.5);
                        let r = 5.5 + (t * 4.0).sin();
                        draw_spark(c, r, Color::new(1.0, 0.9, 0.5, 1.0));
                        draw_spark(c, r * 0.45, WHITE);
                        if self.run.lanterns.contains(&self.run.room) {
                            draw_rectangle(px + 9.0, py + 2.0, 14.0, 2.0, GOLD);
                        }
                    }
                    ',' => {
                        ground(checker);
                        let gc = mix(Color::new(0.3, 0.6, 0.35, 1.0), floor, 0.2);
                        for (k, (gx, gy)) in [(7.0, 12.0), (19.0, 24.0), (25.0, 11.0)].iter().enumerate() {
                            let s = (t * 2.0 + x as f32 * 0.8 + k as f32).sin() * 1.5;
                            draw_line(px + gx, py + gy, px + gx - 2.0 + s, py + gy - 6.0, 1.5, gc);
                            draw_line(px + gx, py + gy, px + gx + 2.0 + s, py + gy - 6.0, 1.5, gc);
                            draw_line(px + gx, py + gy, px + gx + s, py + gy - 7.0, 1.5, scale(gc, 1.3, 0.0));
                        }
                    }
                    '>' | '<' => {
                        ground(checker);
                        let locked = ch == '>' && boss_gate;
                        let glow = if locked { Color::new(1.0, 0.3, 0.3, 1.0) } else { Color::new(1.0, 0.9, 0.6, 1.0) };
                        let a = 0.35 + 0.25 * (t * 3.0).sin();
                        draw_rectangle(px, py, TILE, TILE, Color::new(glow.r, glow.g, glow.b, a * 0.4));
                        let dirx = if ch == '>' { 1.0 } else { -1.0 };
                        for k in 0..2 {
                            let ox = px + 16.0 + dirx * ((t * 2.0 + k as f32 * 0.5).fract() * 10.0 - 5.0);
                            draw_triangle(
                                vec2(ox + dirx * 6.0, py + 16.0),
                                vec2(ox - dirx * 3.0, py + 9.0),
                                vec2(ox - dirx * 3.0, py + 23.0),
                                Color::new(glow.r, glow.g, glow.b, 0.5 + a),
                            );
                        }
                        if locked {
                            for k in 0..3 {
                                draw_rectangle(px + 6.0 + k as f32 * 9.0, py, 3.0, TILE, Color::new(0.6, 0.15, 0.2, 0.9));
                            }
                        }
                    }
                    // a hidden passage: looks like wall, but shimmers
                    'H' => {
                        draw_rectangle(px, py, TILE, TILE, wall);
                        let a = 0.12 + 0.1 * (t * 2.5 + x as f32).sin().abs();
                        draw_rectangle(px + 2.0, py + 2.0, TILE - 4.0, TILE - 4.0, Color::new(1.0, 0.95, 0.7, a));
                        for k in 0..3 {
                            let sy = py + ((t * 18.0 + k as f32 * 11.0) % TILE);
                            draw_line(px + 6.0 + k as f32 * 9.0, sy, px + 8.0 + k as f32 * 9.0, sy - 4.0, 1.0, Color::new(1.0, 1.0, 0.9, 0.4));
                        }
                    }
                    // the way back out of a hidden room
                    'R' => {
                        ground(checker);
                        let a = 0.4 + 0.3 * (t * 3.0).sin();
                        draw_rectangle(px, py, TILE, TILE, Color::new(0.6, 0.4, 1.0, a * 0.5));
                        draw_spark(vec2(px + 16.0, py + 16.0), 9.0 + (t * 4.0).sin() * 2.0, Color::new(0.85, 0.7, 1.0, 0.9));
                    }
                    // a star fragment, until it's picked up
                    '*' => {
                        ground(checker);
                        if !self.run.fragments.contains(&(self.run.room, xi, yi)) {
                            let c = vec2(px + 16.0, py + 16.0 + (t * 3.0 + x as f32).sin() * 2.0);
                            draw_circle(c.x, c.y, 10.0, Color::new(1.0, 0.95, 0.6, 0.18));
                            draw_spark(c, 6.0 + (t * 5.0).sin(), Color::new(1.0, 0.95, 0.6, 1.0));
                            draw_spark(c, 2.5, WHITE);
                        }
                    }
                    // the gate onward: barred while the area's boss stands
                    'G' => {
                        ground(checker);
                        if boss_gate {
                            for k in 0..3 {
                                draw_rectangle(px + 6.0 + k as f32 * 9.0, py, 3.0, TILE, Color::new(0.6, 0.15, 0.2, 0.9));
                            }
                            draw_rectangle(px, py + 12.0, TILE, 3.0, Color::new(0.5, 0.12, 0.16, 0.9));
                        }
                    }
                    _ => ground(checker),
                }
                if doorway {
                    // the passage fades into the dark beyond the wall
                    let (dx, dy) = if xi == 0 {
                        (-1.0, 0.0)
                    } else if xi == w - 1 {
                        (1.0, 0.0)
                    } else if yi == 0 {
                        (0.0, -1.0)
                    } else {
                        (0.0, 1.0)
                    };
                    for k in 0..4 {
                        let f = k as f32 / 4.0;
                        let a = 0.15 + f * 0.6;
                        let (sx, sy, sw, sh) = if dx != 0.0 {
                            let x0 = if dx > 0.0 { px + f * TILE } else { px + TILE - (f + 0.25) * TILE };
                            (x0, py, TILE / 4.0, TILE)
                        } else {
                            let y0 = if dy > 0.0 { py + f * TILE } else { py + TILE - (f + 0.25) * TILE };
                            (px, y0, TILE, TILE / 4.0)
                        };
                        draw_rectangle(sx, sy, sw, sh, Color::new(0.0, 0.0, 0.0, a));
                    }
                }
            }
        }

        // embers rising from the fire
        if room.underworld {
            for i in 0..(60.0 * rw * rh / (640.0 * 448.0)) as i32 {
                let fi = i as f32;
                let x = o.x + (hash(i, 7, 1) * rw + (t * 0.8 + fi).sin() * 10.0).rem_euclid(rw);
                let y = o.y + (hash(i, 7, 2) * rh - t * (30.0 + fi % 7.0 * 9.0)).rem_euclid(rh);
                let c = if i % 3 == 0 { Color::new(1.0, 0.85, 0.3, 0.9) } else { Color::new(1.0, 0.35, 0.05, 0.8) };
                draw_rectangle(x, y, 2.0, 4.0, c);
            }
        }
        // ambient floating motes
        let tint = scale(floor, 3.0, 0.35);
        for i in 0..(24.0 * rw * rh / (640.0 * 448.0)).max(8.0) as i32 {
            let fi = i as f32;
            let x = o.x + (hash(i, self.run.room as i32, 1) * rw + (t * 0.3 + fi).sin() * 12.0).rem_euclid(rw);
            let y = o.y + (hash(i, self.run.room as i32, 2) * rh - t * (6.0 + fi % 5.0)).rem_euclid(rh);
            let a = 0.25 + 0.25 * (t * 2.0 + fi).sin();
            draw_circle(x, y, 1.5, Color::new(tint.r, tint.g, tint.b, a));
        }

        let ppos = vec2(self.run.x, self.run.y);

        for (i, enc) in room.encounters.iter().enumerate() {
            if self.enc_gone(i) {
                continue;
            }
            if let Some(e) = self.data.enemies.get(enc.enemy) {
                let c = self.enc_pos(i) + o;
                let s = 13.0 / e.size.max(1.0);
                draw_enemy_mq(e, c, t + i as f32, s * if e.is_boss { 1.7 } else { 1.0 }, false);
            }
        }

        for n in &room.npcs {
            let c = tile_center(n.x, n.y) + o;
            if n.note {
                // a scrap of old paper on the floor
                draw_rectangle(c.x - 9.0, c.y - 6.0, 18.0, 13.0, Color::new(0.9, 0.85, 0.7, 1.0));
                for k in 0..3 {
                    draw_line(c.x - 6.0, c.y - 2.0 + k as f32 * 3.5, c.x + 6.0, c.y - 2.0 + k as f32 * 3.5, 1.0, Color::new(0.4, 0.35, 0.3, 1.0));
                }
                if !self.run.notes_read.contains(&self.run.room) {
                    draw_spark(vec2(c.x, c.y - 16.0 + (t * 3.0).sin() * 2.0), 4.0, Color::new(0.8, 0.6, 1.0, 1.0));
                }
                continue;
            }
            let nc = col(n.color);
            let bob = (t * 2.0 + n.x as f32).sin() * 1.0;
            draw_ellipse(c.x, c.y + 15.0, 11.0, 3.5, 0.0, Color::new(0.0, 0.0, 0.0, 0.3));
            draw_triangle(vec2(c.x, c.y - 10.0 + bob), vec2(c.x - 12.0, c.y + 15.0), vec2(c.x + 12.0, c.y + 15.0), nc);
            draw_circle(c.x, c.y - 9.0 + bob, 8.0, Color::new(0.95, 0.88, 0.78, 1.0));
            let blink = (t * 0.8 + n.x as f32).rem_euclid(3.5) < 0.12;
            for s in [-3.0, 3.0] {
                if blink {
                    draw_line(c.x + s - 1.5, c.y - 10.0 + bob, c.x + s + 1.5, c.y - 10.0 + bob, 1.0, BLACK);
                } else {
                    draw_circle(c.x + s, c.y - 10.0 + bob, 1.5, BLACK);
                }
            }
            if let Some(qi) = n.quest {
                let done = self.run.quests_done.contains(&qi);
                let started = self.run.quests_started.contains(&qi);
                let ready = started && !done && self.data.quests.get(qi).is_some_and(|q| self.quest_ready(q));
                let mark = if !started { Some(("!", YELLOW)) } else if ready { Some(("?", GREEN)) } else { None };
                if let Some((m, mc)) = mark {
                    draw_text(m, c.x - 4.0, c.y - 30.0 + (t * 4.0).sin() * 2.0, 26.0, mc);
                }
            }
            if !n.shop.is_empty() {
                // a little stall awning
                draw_rectangle(c.x - 16.0, c.y - 26.0 + bob, 32.0, 5.0, Color::new(0.9, 0.35, 0.3, 1.0));
                draw_text("$", c.x + 10.0, c.y - 28.0, 16.0, GOLD);
            }
            if tile_center(n.x, n.y).distance(ppos) < 60.0 {
                let w = measure_text(&n.name, None, 18, 1.0).width;
                draw_text(&n.name, c.x - w / 2.0, c.y - 30.0, 18.0, YELLOW);
            }
        }

        // warm light around the player
        let p = ppos + o;
        for k in 0..4 {
            draw_circle(p.x, p.y, 40.0 + k as f32 * 18.0, Color::new(1.0, 0.9, 0.6, 0.025));
        }

        // Mote trails behind you
        if !self.run.mote_left && self.run.beats.contains(&0) {
            let target = self.mote_trail.front().copied().unwrap_or(ppos - self.facing * 24.0);
            let m = target + o + vec2((t * 2.3).sin() * 6.0, -18.0 + (t * 3.1).cos() * 4.0);
            draw_mote(m, t, 1.3);
        }

        self.draw_player(p);

        // the outer darkness presses in from every side, with a red glow
        if room.underworld {
            // over the part of the room you can see
            let vx = o.x.max(view.x);
            let vy = o.y.max(view.y);
            let vw = (o.x + rw).min(view.x + view.w) - vx;
            let vh = (o.y + rh).min(view.y + view.h) - vy;
            draw_rectangle(vx, vy, vw, vh, Color::new(0.4, 0.0, 0.0, 0.12 + 0.04 * (t * 1.5).sin()));
            for k in 0..14 {
                let i = k as f32 * 5.0;
                draw_rectangle_lines(vx + i, vy + i, vw - 2.0 * i, vh - 2.0 * i, 6.0, Color::new(0.0, 0.0, 0.0, 0.5 - k as f32 * 0.035));
            }
        }

        if self.export_origin.is_some() {
            return;
        }
        // the HUD gets its own strip below the world
        draw_rectangle(0.0, VIEW.y + VIEW.h, 800.0, 600.0 - VIEW.h, BLACK);
        self.draw_hud(room);
        if self.inv_open {
            self.draw_inventory();
        }
        if self.shop.is_some() {
            self.draw_shop();
        }
        if self.map_open {
            self.draw_map();
        }
    }

    fn draw_player(&self, p: Vec2) {
        let t = self.time;
        let moving = move_dir() != Vec2::ZERO && self.dialogue.is_none() && !self.inv_open && !self.map_open;
        let step = if moving { (self.walk_t * 12.0).sin() } else { 0.0 };
        let bob = step.abs() * 2.0;
        let p = p - vec2(0.0, bob);
        let f = self.facing;
        draw_ellipse(p.x, p.y + 15.0 + bob, 10.0, 3.5, 0.0, Color::new(0.0, 0.0, 0.0, 0.35));
        // feet
        let foot = Color::new(0.12, 0.25, 0.3, 1.0);
        draw_rectangle(p.x - 7.0, p.y + 10.0 + step.max(0.0) * 3.0, 5.0, 5.0, foot);
        draw_rectangle(p.x + 2.0, p.y + 10.0 + (-step).max(0.0) * 3.0, 5.0, 5.0, foot);
        // cloak, swaying as you walk
        let sway = step * 2.0 - f.x * 2.0;
        let cloak = Color::new(0.2, 0.55, 0.65, 1.0);
        draw_triangle(vec2(p.x, p.y - 12.0), vec2(p.x - 11.0 + sway, p.y + 12.0), vec2(p.x + 11.0 + sway, p.y + 12.0), cloak);
        draw_triangle(vec2(p.x, p.y - 8.0), vec2(p.x - 6.0 + sway, p.y + 12.0), vec2(p.x + 6.0 + sway, p.y + 12.0), scale(cloak, 1.2, 0.03));
        // hood and face (no face when walking away)
        draw_circle(p.x, p.y - 8.0, 8.5, Color::new(0.15, 0.4, 0.5, 1.0));
        if f.y > -0.5 {
            let fc = vec2(p.x + f.x * 3.0, p.y - 7.0 + f.y.max(0.0) * 1.5);
            draw_circle(fc.x, fc.y, 5.2, Color::new(0.97, 0.9, 0.8, 1.0));
            let blink = (t * 0.6).rem_euclid(4.0) < 0.1;
            for s in [-2.0, 2.0] {
                if blink {
                    draw_line(fc.x + s - 1.0, fc.y, fc.x + s + 1.0, fc.y, 1.0, BLACK);
                } else {
                    draw_circle(fc.x + s + f.x, fc.y, 1.0, BLACK);
                }
            }
        }
        // the star you carry inside
        let shine = 1.0 + self.run.shards as f32 * 0.12;
        draw_circle(p.x, p.y + 3.0, 7.0 * shine, Color::new(1.0, 0.95, 0.6, 0.18));
        draw_spark(vec2(p.x, p.y + 3.0), (4.0 + (t * 5.0).sin()) * shine, Color::new(1.0, 0.95, 0.6, 1.0));
        if self.cheats.show_hitbox {
            draw_rectangle_lines(p.x - HALF, p.y + bob - HALF, HALF * 2.0, HALF * 2.0, 1.0, RED);
        }
    }

    fn draw_hud(&self, room: &RoomCfg) {
        let max = self.run.max_hp(&self.data);
        let y = 498.0;
        draw_text(&format!("{}  LV {}", self.data.player.name, self.run.lv(&self.data)), OX, y, 24.0, WHITE);
        draw_text("HP", OX + 150.0, y, 20.0, WHITE);
        let bw = 120.0;
        draw_rectangle(OX + 180.0, y - 15.0, bw, 16.0, Color::new(0.5, 0.1, 0.1, 1.0));
        draw_rectangle(OX + 180.0, y - 15.0, bw * (self.run.hp / max.max(1.0)).clamp(0.0, 1.0), 16.0, YELLOW);
        draw_text(&format!("{:.0}/{:.0}", self.run.hp, max), OX + 306.0, y, 20.0, WHITE);
        draw_text(&format!("{:.0} G", self.run.gold), OX + 390.0, y, 22.0, GOLD);
        draw_spark(vec2(OX + 470.0, y - 7.0), 7.0, Color::new(1.0, 0.95, 0.6, 1.0));
        draw_text(&format!("{}/9", self.run.shards), OX + 482.0, y, 22.0, Color::new(1.0, 0.95, 0.6, 1.0));
        draw_text(&room.name, OX, y + 26.0, 20.0, LIGHTGRAY);
        draw_text("Arrows move  Shift run  Z talk  C items  M map  I code  F1 admin", OX, 556.0, 18.0, GRAY);
        let mut tags = vec![];
        if self.cheats.god {
            tags.push("GOD");
        }
        if self.cheats.noclip {
            tags.push("NOCLIP");
        }
        if self.cheats.no_encounters {
            tags.push("NO-ENC");
        }
        if !tags.is_empty() {
            draw_text(&tags.join(" "), OX + 470.0, y + 26.0, 18.0, GOLD);
        }
        if let Some((name, left)) = &self.banner {
            let a = left.min(1.0);
            let w = measure_text(name, None, 34, 1.0).width;
            draw_rectangle(400.0 - w / 2.0 - 30.0, 60.0, w + 60.0, 50.0, Color::new(0.0, 0.0, 0.0, 0.6 * a));
            draw_text(name, 400.0 - w / 2.0, 96.0, 34.0, Color::new(1.0, 0.92, 0.6, a));
        }
    }

    fn draw_inventory(&self) {
        let r = Rect::new(420.0, 40.0, 350.0, 420.0);
        draw_box(r);
        draw_text("ITEMS", r.x + 20.0, r.y + 34.0, 26.0, YELLOW);
        if self.run.inventory.is_empty() {
            draw_text("(empty)", r.x + 30.0, r.y + 74.0, 22.0, GRAY);
        }
        let first = self.inv_sel.saturating_sub(7);
        for (i, &id) in self.run.inventory.iter().enumerate().skip(first).take(9) {
            let name = self.data.items.get(id).map(item_label).unwrap_or("???".into());
            let y = r.y + 70.0 + (i - first) as f32 * 26.0;
            draw_text(&name, r.x + 40.0, y, 21.0, WHITE);
            if i == self.inv_sel {
                draw_spark(vec2(r.x + 24.0, y - 7.0), 6.0, SKYBLUE);
            }
        }
        let gear = |o: Option<usize>| o.and_then(|i| self.data.items.get(i)).map_or("-".to_string(), |it| it.name.clone());
        let by = r.y + r.h - 86.0;
        draw_line(r.x + 10.0, by - 22.0, r.x + r.w - 10.0, by - 22.0, 1.0, GRAY);
        draw_text(&format!("Weapon: {}", gear(self.run.weapon)), r.x + 20.0, by, 19.0, LIGHTGRAY);
        draw_text(&format!("Armor:  {}", gear(self.run.armor)), r.x + 20.0, by + 20.0, 19.0, LIGHTGRAY);
        draw_text(&format!("Extra:  {}", gear(self.run.accessory)), r.x + 20.0, by + 40.0, 19.0, LIGHTGRAY);
        draw_text(
            &format!("ATK {:.0}  DEF {:.0}", self.run.atk(&self.data), self.run.def(&self.data)),
            r.x + 20.0,
            by + 62.0,
            19.0,
            GOLD,
        );
        if !self.run.mote_left {
            let hearts = (self.run.friendship.clamp(0, 100) + 19) / 20;
            let txt = format!("Mote {}", "<3 ".repeat(hearts as usize));
            draw_text(&txt, r.x + 170.0, by + 62.0, 19.0, Color::new(1.0, 0.6, 0.7, 1.0));
        }
    }

    fn draw_shop(&self) {
        let Some(shop) = &self.shop else { return };
        let r = Rect::new(150.0, 60.0, 500.0, 330.0);
        draw_box(r);
        draw_text(&format!("{}'S STALL", shop.keeper.to_uppercase()), r.x + 20.0, r.y + 36.0, 28.0, YELLOW);
        draw_text(&format!("{:.0} G", self.run.gold), r.x + r.w - 110.0, r.y + 36.0, 26.0, GOLD);
        for (i, &id) in shop.stock.iter().enumerate() {
            let Some(it) = self.data.items.get(id) else { continue };
            let y = r.y + 80.0 + i as f32 * 34.0;
            let afford = self.run.gold >= it.price;
            draw_text(&item_label(it), r.x + 44.0, y, 24.0, if afford { WHITE } else { GRAY });
            draw_text(&format!("{:.0} G", it.price), r.x + r.w - 100.0, y, 24.0, if afford { GOLD } else { GRAY });
            if i == shop.sel {
                draw_spark(vec2(r.x + 26.0, y - 8.0), 7.0, SKYBLUE);
            }
        }
        if let Some(it) = shop.stock.get(shop.sel).and_then(|&i| self.data.items.get(i)) {
            draw_wrapped(&it.desc, r.x + 20.0, r.y + r.h - 50.0, r.w - 40.0, 20, LIGHTGRAY, usize::MAX);
        }
        draw_text("Z buy   X leave", r.x + 20.0, r.y + r.h - 12.0, 18.0, GRAY);
    }

    fn draw_map(&self) {
        let n = self.data.rooms.len();
        let r = Rect::new(40.0, 20.0, 720.0, 520.0);
        draw_rectangle(0.0, 0.0, 800.0, 600.0, Color::new(0.0, 0.0, 0.0, 0.6));
        draw_box(r);
        let here = self.data.rooms.get(self.run.room);
        let under = here.is_some_and(|h| h.underworld);
        let title = if under { "MAP OF THE UNDERWORLD" } else { "MAP OF THE HOLLOW" };
        draw_text(title, r.x + 20.0, r.y + 32.0, 26.0, YELLOW);
        let mut lanterns = self.travel_list();
        lanterns.sort_unstable();
        let can_travel = (self.near_lantern() || self.master) && !lanterns.is_empty();
        let sel_room = lanterns.get(self.map_sel.min(lanterns.len().saturating_sub(1))).copied();
        let t = self.time;

        // the rooms of this layer you've walked through, where they really are
        let shown: Vec<usize> = (0..n)
            .filter(|&i| {
                let rm = &self.data.rooms[i];
                rm.pos.is_some() && rm.underworld == under && (self.run.visited.contains(&i) || self.master)
            })
            .collect();
        let area = Rect::new(r.x + 16.0, r.y + 46.0, r.w - 32.0, r.h - 130.0);
        if shown.is_empty() {
            center_text("You haven't mapped anything here yet.", area.y + area.h / 2.0, 20, GRAY);
        } else {
            let (mut x0, mut y0, mut x1, mut y1) = (i32::MAX, i32::MAX, i32::MIN, i32::MIN);
            for &i in &shown {
                let rm = &self.data.rooms[i];
                let [px, py] = rm.pos.unwrap_or_default();
                x0 = x0.min(px);
                y0 = y0.min(py);
                x1 = x1.max(px + rm.width() as i32);
                y1 = y1.max(py + rm.height() as i32);
            }
            // never zoomed in so far that a single room fills the map
            let (bw, bh) = ((x1 - x0).max(60) as f32, (y1 - y0).max(42) as f32);
            let k = (area.w / bw).min(area.h / bh);
            let ox = area.x + (area.w - (x1 - x0) as f32 * k) / 2.0 - x0 as f32 * k;
            let oy = area.y + (area.h - (y1 - y0) as f32 * k) / 2.0 - y0 as f32 * k;
            for &i in &shown {
                let rm = &self.data.rooms[i];
                let [px, py] = rm.pos.unwrap_or_default();
                let fill = scale(col(rm.floor_color), 2.4, 0.16);
                for (y, line) in rm.map.iter().enumerate() {
                    // one rectangle per run of floor along the row
                    let cs: Vec<char> = line.chars().collect();
                    let mut x = 0;
                    while x < cs.len() {
                        if solid(cs[x]) && cs[x] != 'S' {
                            x += 1;
                            continue;
                        }
                        let s0 = x;
                        while x < cs.len() && (!solid(cs[x]) || cs[x] == 'S') {
                            x += 1;
                        }
                        draw_rectangle(
                            ox + (px + s0 as i32) as f32 * k,
                            oy + (py + y as i32) as f32 * k,
                            (x - s0) as f32 * k,
                            k.max(1.0),
                            fill,
                        );
                    }
                }
                let cx = |tx: f32| ox + (px as f32 + tx) * k;
                let cy = |ty: f32| oy + (py as f32 + ty) * k;
                let (w, h) = (rm.width() as f32, rm.height() as f32);
                let boss = rm.encounters.iter().enumerate().find(|(_, e)| self.data.enemies.get(e.enemy).is_some_and(|en| en.is_boss));
                if let Some((bi, e)) = boss {
                    let done = self.run.cleared.contains(&(i, bi));
                    let (bx, by) = (cx(e.x as f32 + 0.5), cy(e.y as f32 + 0.5));
                    draw_text(if done { "v" } else { "!" }, bx - 4.0, by + 6.0, 18.0, if done { GREEN } else { RED });
                }
                for (y, line) in rm.map.iter().enumerate() {
                    if let Some(x) = line.chars().position(|c| c == 'S') {
                        let lit = self.run.lanterns.contains(&i);
                        let c = if lit { Color::new(1.0, 0.9, 0.4, 1.0) } else { Color::new(0.5, 0.45, 0.3, 1.0) };
                        draw_spark(vec2(cx(x as f32 + 0.5), cy(y as f32 + 0.5)), 5.0, c);
                    }
                }
                if rm.npcs.iter().any(|n| !n.shop.is_empty()) {
                    draw_text("$", cx(w / 2.0) - 4.0, cy(h / 2.0) + 6.0, 16.0, GOLD);
                }
                if can_travel && Some(i) == sel_room {
                    draw_rectangle_lines(cx(0.0) - 2.0, cy(0.0) - 2.0, w * k + 4.0, h * k + 4.0, 2.0, SKYBLUE);
                }
            }
            // you are here
            if here.is_some_and(|h| h.pos.is_some()) && (t * 3.0) as i32 % 2 == 0 {
                let [px, py] = here.and_then(|h| h.pos).unwrap_or_default();
                let p = vec2(ox + px as f32 * k + self.run.x / TILE * k, oy + py as f32 * k + self.run.y / TILE * k);
                draw_circle(p.x, p.y, 4.0, YELLOW);
                draw_circle_lines(p.x, p.y, 6.0, 1.5, BLACK);
            }
        }
        if here.is_some_and(|h| h.pos.is_none()) {
            draw_text("You're somewhere off the map.", area.x, area.y + area.h - 6.0, 18.0, Color::new(0.8, 0.6, 1.0, 1.0));
        }
        let foot = r.y + r.h - 18.0;
        if let Some(h) = here {
            draw_text(&h.name, r.x + 20.0, foot - 54.0, 20.0, LIGHTGRAY);
        }
        if can_travel {
            let name = sel_room.and_then(|i| self.data.rooms.get(i)).map_or("", |r| r.name.as_str());
            draw_text(&format!("Travel to: {name}"), r.x + 20.0, foot - 28.0, 22.0, SKYBLUE);
            draw_text("Arrows pick a lit lantern   Z travel   M/X close", r.x + 20.0, foot, 18.0, GRAY);
        } else {
            draw_text("Stand next to a lantern to travel.   M/X close", r.x + 20.0, foot, 18.0, GRAY);
        }
        let seen = format!("Rooms seen {}/{}   Lanterns lit {}   Shards {}/9", self.run.visited.len(), n, self.run.lanterns.len(), self.run.shards);
        let w = measure_text(&seen, None, 18, 1.0).width;
        draw_text(&seen, r.x + r.w - 20.0 - w, r.y + 32.0, 18.0, LIGHTGRAY);
    }
}
