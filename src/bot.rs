//! Autoplay: a bot that plays the whole game with the normal controls (no
//! codes, no admin panel, no cheats), to prove it can be finished.
//!
//!     starlit-hollow --autoplay spare      pacifist: ACT, then SPARE
//!     starlit-hollow --autoplay fight      violent: FIGHT everything
//!     add --turbo 20 to run 20 game steps per frame
//!
//! It walks each room with a path search, rests at every lantern, faces
//! each boss, and dodges bullets by predicting where they'll be. Progress
//! goes to autoplay.log in the data folder.

use crate::battle::{BattleView, BotPhase};
use crate::pad::{BotInput, P};
use crate::world::{solid, tile_center, tile_of};
use crate::{Game, Scene};
use macroquad::math::{vec2, Vec2};
use std::collections::{HashMap, HashSet, VecDeque};
use std::io::Write;

#[derive(Clone, Copy, PartialEq)]
pub enum Mode {
    Spare,
    Fight,
}

pub struct Bot {
    pub mode: Mode,
    /// Some(true) = reached an ending, Some(false) = gave up
    pub done: Option<bool>,
    flip: bool,
    room: usize,
    room_time: f32,
    total: f32,
    rested: Option<usize>,
    shopped: Option<usize>,
    relax: bool,
    deaths: u32,
    battles: u32,
    in_battle: bool,
    last_scene: &'static str,
    furthest: usize,
    /// (turn, enemy hp) last seen in battle
    seen: (u32, f32),
    /// each room's doorways: (tile, the room it leads to)
    links: HashMap<usize, Vec<((i32, i32), usize)>>,
}

fn scene_name(s: &Scene) -> &'static str {
    match s {
        Scene::Title => "title",
        Scene::World => "world",
        Scene::Battle(_) => "battle",
        Scene::GameOver => "gameover",
        Scene::Ending => "ending",
        Scene::Abyss(..) => "abyss",
        Scene::Descent(..) => "descent",
    }
}

pub fn log(msg: &str) {
    eprintln!("[autoplay] {msg}");
    if let Ok(mut f) = std::fs::OpenOptions::new().create(true).append(true).open("autoplay.log") {
        let _ = writeln!(f, "{msg}");
    }
}

impl Bot {
    pub fn new(mode: Mode) -> Self {
        let _ = std::fs::remove_file("autoplay.log");
        log(&format!("start, mode {}", if mode == Mode::Spare { "spare (pacifist)" } else { "fight (violent)" }));
        Self {
            mode,
            done: None,
            flip: false,
            room: usize::MAX,
            links: HashMap::new(),
            room_time: 0.0,
            total: 0.0,
            rested: None,
            shopped: None,
            relax: false,
            deaths: 0,
            battles: 0,
            in_battle: false,
            last_scene: "",
            furthest: 0,
            seen: (0, 0.0),
        }
    }

    /// A confirm press every other step (each press is a fresh button-down).
    fn confirm(&mut self) -> BotInput {
        self.flip = !self.flip;
        if self.flip { BotInput::default().tap(P::A) } else { BotInput::default() }
    }

    fn cancel(&mut self) -> BotInput {
        self.flip = !self.flip;
        if self.flip { BotInput::default().tap(P::B) } else { BotInput::default() }
    }

    fn tap(&mut self, p: P) -> BotInput {
        self.flip = !self.flip;
        if self.flip { BotInput::default().tap(p) } else { BotInput::default() }
    }

    pub fn step(&mut self, g: &Game, dt: f32) -> BotInput {
        self.total += dt;
        let name = scene_name(&g.scene);
        if name != self.last_scene {
            self.on_scene(g, name);
            self.last_scene = name;
        }
        if g.trans.is_some() {
            return BotInput::default();
        }
        match &g.scene {
            Scene::Title => {
                if g.time < 0.6 {
                    return BotInput::default();
                }
                let opts = g.title_options();
                // STARLIT_BOT_CONTINUE makes the bot continue the saved game instead
                let pick = if std::env::var("STARLIT_BOT_CONTINUE").is_ok() { "Continue" } else { "New Game" };
                let want = opts.iter().position(|o| *o == pick).unwrap_or(0);
                if g.title_sel != want { self.tap(P::Down) } else { self.confirm() }
            }
            Scene::GameOver | Scene::Abyss(..) | Scene::Descent(..) => self.confirm(),
            Scene::Ending => self.confirm(),
            Scene::Battle(b) => {
                let v = b.bot_view(&g.data);
                if v.turn != self.seen.0 && g.data.enemies.get(b.enemy).is_some_and(|e| e.samiel) {
                    log(&format!("    after attack {}: HP {:.0}", v.turn, g.run.hp));
                }
                self.seen = (v.turn, v.enemy_hp);
                self.battle(g, &v)
            }
            Scene::World => self.world(g, dt),
        }
    }

    fn on_scene(&mut self, g: &Game, name: &'static str) {
        let r = &g.run;
        match name {
            "battle" => {
                self.battles += 1;
                self.in_battle = true;
                if let Scene::Battle(b) = &g.scene {
                    let e = g.data.enemies.get(b.enemy);
                    let boss = e.is_some_and(|e| e.is_boss);
                    if boss {
                        log(&format!(
                            "  BOSS {} (HP {:.0}/{:.0}, LV {}, ATK {:.0}, DEF {:.0})",
                            e.map_or("?", |e| e.name.as_str()),
                            r.hp,
                            r.max_hp(&g.data),
                            r.lv(&g.data),
                            r.atk(&g.data),
                            r.def(&g.data)
                        ));
                    }
                }
            }
            "gameover" => {
                self.deaths += 1;
                log(&format!("  last battle: {} enemy turns survived, enemy HP left {:.0}", self.seen.0, self.seen.1));
                log(&format!("  DIED in room {} ({} deaths so far), reloading the last save", r.room, self.deaths));
                self.room = usize::MAX;
            }
            "ending" => {
                log(&format!(
                    "ENDING reached: {} after {:.0}s of play ({} game-time), {} battles, {} deaths, LV {}, spared {}, defeated {}, shards {}",
                    g.data.endings.get(g.ending.0).map_or("?", |e| e.title.as_str()),
                    self.total,
                    crate::fmt_time(r.play_time),
                    self.battles,
                    self.deaths,
                    r.lv(&g.data),
                    r.spared,
                    r.killed,
                    r.shards
                ));
            }
            "title" if self.last_scene == "ending" => {
                self.done = Some(true);
            }
            "world" if self.in_battle => {
                self.in_battle = false;
                if self.seen.0 >= 5 {
                    log(&format!("  long battle over: {} enemy turns, HP {:.0}/{:.0}", self.seen.0, r.hp, r.max_hp(&g.data)));
                }
            }
            _ => {}
        }
    }

    // ------------------------------------------------------------ world ---

    fn world(&mut self, g: &Game, dt: f32) -> BotInput {
        if g.run.room != self.room {
            self.room = g.run.room;
            self.room_time = 0.0;
            self.relax = false;
            if g.run.room > self.furthest || g.run.room % 10 == 0 {
                self.furthest = self.furthest.max(g.run.room);
                log(&format!(
                    "room {:>2} {:<24} HP {:.0}/{:.0} LV {} gold {:.0} shards {} t={:.0}s",
                    g.run.room,
                    g.room().map_or("?", |r| r.name.as_str()),
                    g.run.hp,
                    g.run.max_hp(&g.data),
                    g.run.lv(&g.data),
                    g.run.gold,
                    g.run.shards,
                    self.total
                ));
            }
        }
        self.room_time += dt;
        if self.room_time > 60.0 {
            self.relax = true;
        }
        if self.room_time > 300.0 {
            log(&format!("STUCK in room {} at ({:.0},{:.0}); giving up", g.run.room, g.run.x, g.run.y));
            self.done = Some(false);
            return BotInput::default();
        }
        if g.dialogue.is_some() {
            return self.confirm();
        }
        // shopping: buy the best affordable upgrade, then leave
        if let Some(shop) = &g.shop {
            return match self.upgrade(g, &shop.stock) {
                Some(i) if shop.sel != i => self.tap(if shop.sel < i { P::Down } else { P::Up }),
                Some(_) => self.confirm(),
                None => {
                    self.shopped = Some(g.run.room);
                    self.cancel()
                }
            };
        }
        // equip better gear from the items menu
        if g.inv_open {
            return match self.equip_slot(g) {
                Some(s) if g.inv_sel != s => self.tap(if g.inv_sel < s { P::Down } else { P::Up }),
                Some(_) => self.confirm(),
                None => self.cancel(),
            };
        }
        if g.shop.is_some() || g.map_open {
            return self.cancel();
        }
        if self.equip_slot(g).is_some() {
            return self.tap(P::X);
        }
        let Some(room) = g.room() else { return BotInput::default() };
        let pos = vec2(g.run.x, g.run.y);
        let here = tile_of(pos);
        let max = g.run.max_hp(&g.data);

        // visit the shopkeeper when there's something worth buying
        let keeper = room.npcs.iter().find(|n| !n.shop.is_empty());
        if let Some(k) = keeper {
            if self.shopped != Some(g.run.room) && self.room_time < 40.0 && self.upgrade(g, &k.shop).is_some() {
                let spots: Vec<(i32, i32)> = [(0, 1), (1, 0), (-1, 0), (0, -1)]
                    .iter()
                    .map(|(dx, dy)| (k.x + dx, k.y + dy))
                    .filter(|&(x, y)| !solid(room.tile(x, y)))
                    .collect();
                if spots.contains(&here) && pos.distance(tile_center(here.0, here.1)) < 12.0 {
                    // face the shopkeeper and talk
                    let to = vec2((k.x - here.0) as f32, (k.y - here.1) as f32);
                    let mut inp = self.tap(P::A);
                    inp.dir = to * 0.3;
                    return inp;
                }
                if let Some(path) = self.path(g, here, &spots, true) {
                    return self.walk(pos, here, &path);
                }
            }
        }

        // what to walk to
        let lantern = room.find('S');
        let want_rest = lantern.is_some()
            && self.rested != Some(g.run.room)
            && (!g.run.lanterns.contains(&g.run.room) || g.run.hp < max * 0.8);
        let boss = g.boss_here().and_then(|b| room.encounters.iter().position(|e| e.enemy == b)).map(|i| &room.encounters[i]);
        let mut targets: Vec<(i32, i32)> = vec![];
        if want_rest {
            let (sx, sy) = lantern.unwrap_or((0, 0));
            for (dx, dy) in [(0, 1), (1, 0), (-1, 0), (0, -1)] {
                if !solid(room.tile(sx + dx, sy + dy)) {
                    targets.push((sx + dx, sy + dy));
                }
            }
        } else if let Some(b) = boss {
            targets.push((b.x, b.y));
        } else if let Some(prey) = self.prey(g) {
            // the violent bot fights every creature it can find before moving on
            targets.push(prey);
        } else {
            // the doorway toward the next room we haven't been to yet
            let goal = g.run.visited.iter().filter(|&&r| r < 100).max().map_or(1, |r| r + 1).min(99);
            if let Some(next) = self.next_room(g, g.run.room, goal) {
                for (t, to) in self.doors(g, g.run.room).clone() {
                    if to == next {
                        targets.push(t);
                    }
                }
            }
        }

        // resting: stand next to the lantern and press A
        if want_rest && targets.contains(&here) {
            let c = tile_center(here.0, here.1);
            if pos.distance(c) < 3.0 {
                self.rested = Some(g.run.room);
                return BotInput::default().tap(P::A);
            }
        }

        // the pacifist bot walks around fights; the violent one takes them all on
        let avoid = self.mode == Mode::Spare && !self.relax;
        let path = self.path(g, here, &targets, avoid).or_else(|| self.path(g, here, &targets, false));
        let Some(path) = path else {
            if want_rest {
                // can't reach the lantern; skip it
                self.rested = Some(g.run.room);
            }
            return BotInput::default();
        };
        self.walk(pos, here, &path)
    }

    fn doors(&mut self, g: &Game, room: usize) -> &Vec<((i32, i32), usize)> {
        self.links.entry(room).or_insert_with(|| {
            crate::content::doorways(&g.data.rooms, room).into_iter().map(|(t, (to, _, _))| (t, to)).collect()
        })
    }

    /// The first room on the way from `from` to `goal`, walking through doorways.
    fn next_room(&mut self, g: &Game, from: usize, goal: usize) -> Option<usize> {
        if from == goal {
            return None;
        }
        let mut prev = HashMap::from([(from, from)]);
        let mut q = VecDeque::from([from]);
        while let Some(r) = q.pop_front() {
            if r == goal {
                let mut c = r;
                while prev[&c] != from {
                    c = prev[&c];
                }
                return Some(c);
            }
            let next: Vec<usize> = self.doors(g, r).iter().map(|&(_, to)| to).collect();
            for to in next {
                if let std::collections::hash_map::Entry::Vacant(e) = prev.entry(to) {
                    e.insert(r);
                    q.push_back(to);
                }
            }
        }
        None
    }

    /// Where the nearest creature still in this room is (violent runs only).
    fn prey(&self, g: &Game) -> Option<(i32, i32)> {
        if self.mode != Mode::Fight || self.relax {
            return None;
        }
        let room = g.room()?;
        let here = vec2(g.run.x, g.run.y);
        (0..room.encounters.len())
            .filter(|&i| !g.enc_gone(i) && !g.data.enemies.get(room.encounters[i].enemy).is_some_and(|e| e.is_boss))
            .map(|i| g.enc_pos(i))
            .min_by(|a, b| a.distance(here).total_cmp(&b.distance(here)))
            .map(tile_of)
    }

    /// Steers along a tile path.
    fn walk(&self, pos: Vec2, here: (i32, i32), path: &[(i32, i32)]) -> BotInput {
        let next = if path.len() > 1 { path[1] } else { path[0] };
        let cur_c = tile_center(here.0, here.1);
        let goal = tile_center(next.0, next.1);
        // re-center before turning so we don't clip corners
        let step = vec2((next.0 - here.0) as f32, (next.1 - here.1) as f32);
        let off = pos - cur_c;
        let perp = if step.x != 0.0 { off.y } else { off.x };
        let aim = if path.len() > 1 && perp.abs() > 3.0 { cur_c } else { goal };
        let d = aim - pos;
        let mut inp = BotInput::default();
        if d.length() > 0.5 {
            inp.dir = d.normalize();
        }
        inp.hold |= 1 << P::Run as u32;
        inp
    }

    /// Breadth-first search over tiles to the nearest target.
    fn path(&self, g: &Game, from: (i32, i32), targets: &[(i32, i32)], avoid_fights: bool) -> Option<Vec<(i32, i32)>> {
        let room = g.room()?;
        let w = room.map.iter().map(|r| r.chars().count()).max().unwrap_or(0) as i32;
        let h = room.map.len() as i32;
        let mut blocked: HashSet<(i32, i32)> = room.npcs.iter().map(|n| (n.x, n.y)).collect();
        if avoid_fights {
            // creatures wander, so steer around where they are right now
            for (i, e) in room.encounters.iter().enumerate() {
                let at = tile_of(g.enc_pos(i));
                if !g.enc_gone(i) && !targets.contains(&(e.x, e.y)) {
                    blocked.insert(at);
                    for (dx, dy) in [(1, 0), (-1, 0), (0, 1), (0, -1)] {
                        if !targets.contains(&(at.0 + dx, at.1 + dy)) && (at.0 + dx, at.1 + dy) != from {
                            blocked.insert((at.0 + dx, at.1 + dy));
                        }
                    }
                }
            }
        }
        let goals: HashSet<(i32, i32)> = targets.iter().copied().collect();
        // walking onto a doorway takes you out of the room
        let exits: HashSet<(i32, i32)> = crate::content::doorways(&g.data.rooms, g.run.room).into_iter().map(|(t, _)| t).collect();
        let gate_shut = g.boss_here().is_some();
        let mut prev = std::collections::HashMap::new();
        let mut q = VecDeque::from([from]);
        prev.insert(from, from);
        while let Some(p) = q.pop_front() {
            if goals.contains(&p) {
                let mut out = vec![p];
                let mut c = p;
                while c != from {
                    c = prev[&c];
                    out.push(c);
                }
                out.reverse();
                return Some(out);
            }
            for (dx, dy) in [(1, 0), (-1, 0), (0, 1), (0, -1)] {
                let n = (p.0 + dx, p.1 + dy);
                if n.0 < 0 || n.1 < 0 || n.0 >= w || n.1 >= h || prev.contains_key(&n) {
                    continue;
                }
                let c = room.tile(n.0, n.1);
                // don't step onto a door unless it's where we're going
                if solid(c) || blocked.contains(&n) || ((c == '<' || exits.contains(&n)) && !goals.contains(&n)) || (c == 'G' && gate_shut) {
                    continue;
                }
                prev.insert(n, p);
                q.push_back(n);
            }
        }
        None
    }

    /// Best thing to buy from `stock` right now (index into stock).
    fn upgrade(&self, g: &Game, stock: &[usize]) -> Option<usize> {
        let d = &g.data;
        let r = &g.run;
        let have = |kind: usize| {
            let eq = if kind == 1 { r.weapon } else { r.armor };
            let stat = |i: usize| if kind == 1 { d.items[i].atk } else { d.items[i].def };
            r.inventory
                .iter()
                .copied()
                .chain(eq)
                .filter(|&i| d.items.get(i).is_some_and(|it| it.kind == kind))
                .map(stat)
                .fold(0.0f32, f32::max)
        };
        let foods = r.inventory.iter().filter(|&&i| d.items.get(i).is_some_and(|it| it.kind == 0 && it.heal > 0.0)).count();
        let mut best: Option<(f32, usize)> = None;
        for (si, &id) in stock.iter().enumerate() {
            let Some(it) = d.items.get(id) else { continue };
            if it.price > r.gold {
                continue;
            }
            let value = match it.kind {
                1 if it.atk > have(1) => it.atk * if self.mode == Mode::Fight { 3.0 } else { 1.0 },
                2 if it.def > have(2) => it.def * 3.0,
                0 if foods < 4 && it.heal > 0.0 => 0.5 + it.heal / 100.0,
                _ => continue,
            };
            if best.is_none_or(|(v, _)| value > v) {
                best = Some((value, si));
            }
        }
        best.map(|(_, i)| i)
    }

    /// Inventory slot of gear better than what's equipped.
    fn equip_slot(&self, g: &Game) -> Option<usize> {
        let d = &g.data;
        let r = &g.run;
        let cur = |kind: usize| {
            let eq = if kind == 1 { r.weapon } else { r.armor };
            eq.and_then(|i| d.items.get(i)).map_or(0.0, |it| if kind == 1 { it.atk } else { it.def })
        };
        r.inventory.iter().position(|&i| {
            d.items.get(i).is_some_and(|it| {
                (it.kind == 1 && it.atk > cur(1)) || (it.kind == 2 && it.def > cur(2)) || (it.kind == 3 && r.accessory.is_none())
            })
        })
    }

    // ----------------------------------------------------------- battle ---

    fn battle(&mut self, g: &Game, v: &BattleView) -> BotInput {
        let run = &g.run;
        let e = match &g.scene {
            Scene::Battle(b) => g.data.enemies.get(b.enemy).cloned().unwrap_or_default(),
            _ => return BotInput::default(),
        };
        let low = run.hp < run.max_hp(&g.data) * 0.4;
        let food = run
            .inventory
            .iter()
            .enumerate()
            .filter(|&(_, &id)| g.data.items.get(id).is_some_and(|it| it.kind == 0 && it.heal > 0.0))
            .max_by(|a, b| {
                let h = |id: usize| g.data.items[id].heal;
                h(*a.1).total_cmp(&h(*b.1))
            })
            .map(|(slot, _)| slot);
        match v.phase {
            BotPhase::Menu => {
                let want = if low && food.is_some() {
                    2
                } else if self.mode == Mode::Spare && v.ready {
                    3
                } else if self.mode == Mode::Spare {
                    1
                } else {
                    0
                };
                if v.sel != want { self.tap(P::Right) } else { self.confirm() }
            }
            BotPhase::Act => {
                // the act that adds the most mercy (slot 0 is Check)
                let best = e
                    .acts
                    .iter()
                    .enumerate()
                    .max_by(|a, b| a.1.mercy.total_cmp(&b.1.mercy))
                    .map_or(0, |(i, _)| i + 1);
                self.nav(v.sub, best)
            }
            BotPhase::Item => match food {
                Some(slot) => self.nav(v.sub, slot),
                None => self.cancel(),
            },
            BotPhase::Fight { x, w } => {
                if (x - w / 2.0).abs() < 12.0 {
                    BotInput::default().tap(P::A)
                } else {
                    BotInput::default()
                }
            }
            BotPhase::Message => self.confirm(),
            BotPhase::Dodge => BotInput { dir: dodge(v), ..Default::default() },
            BotPhase::Other => BotInput::default(),
        }
    }

    /// Moves the cursor in a two-column list to `want`, then confirms.
    fn nav(&mut self, sub: usize, want: usize) -> BotInput {
        if sub == want {
            return self.confirm();
        }
        let p = if want >= sub + 2 {
            P::Down
        } else if want + 2 <= sub {
            P::Up
        } else if want > sub {
            P::Right
        } else {
            P::Left
        };
        self.tap(p)
    }
}

/// Picks the move (8 directions at two speeds, or staying put) that keeps
/// the most room from every bullet over the next third of a second.
fn dodge(v: &BattleView) -> Vec2 {
    let b = v.box_rect;
    let m = v.soul_r + 4.0;
    let center = b.center();
    let speed = 150.0;
    let mut best = (f32::MIN, Vec2::ZERO);
    let mut cands = vec![Vec2::ZERO];
    for i in 0..8 {
        let d = Vec2::from_angle(i as f32 * std::f32::consts::TAU / 8.0);
        cands.push(d);
        cands.push(d * 0.45);
    }
    for c in cands {
        let mut worst = f32::MAX;
        let mut p = v.soul;
        for k in 1..=8 {
            let t = k as f32 * 0.04;
            p = v.soul + c * speed * t;
            p.x = p.x.clamp(b.x + m, b.x + b.w - m);
            p.y = p.y.clamp(b.y + m, b.y + b.h - m);
            for bl in &v.bullets {
                // blue bones can't hurt a spark that holds still
                if bl.blue && c == Vec2::ZERO {
                    continue;
                }
                let mut vel = bl.vel;
                if bl.curve != 0.0 {
                    vel = Vec2::from_angle(bl.curve * t * 0.5).rotate(vel);
                }
                let bp = bl.pos + vel * t;
                let clear = if bl.round {
                    // a lantern's warning line can be crossed until it fires
                    if bl.delay - t > 0.15 {
                        continue;
                    }
                    bp.distance(p) - bl.size.x - v.soul_r
                } else {
                    // react to a warning as soon as it shows, like a player would
                    if bl.delay - t > 0.6 {
                        continue;
                    }
                    let dx = (bp.x - p.x).max(0.0).max(p.x - (bp.x + bl.size.x));
                    let dy = (bp.y - p.y).max(0.0).max(p.y - (bp.y + bl.size.y));
                    vec2(dx, dy).length() - v.soul_r
                };
                // near-term danger matters more than far-off danger
                worst = worst.min(clear + k as f32 * 1.2);
            }
        }
        let score = worst.min(40.0) - p.distance(center) * 0.03;
        if score > best.0 {
            best = (score, c);
        }
    }
    best.1
}

