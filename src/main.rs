mod achievements;
mod admin;
mod audio;
mod battle;
mod bot;
mod codes;
mod content;
mod data;
mod discord;
mod link;
mod menus;
mod pad;
mod patterns;
mod security;
mod settings;
mod sprite;
mod story;
mod text;
mod updates;
mod world;

use battle::{Battle, Outcome};
use data::*;
use macroquad::prelude::*;
use std::collections::VecDeque;
use std::path::Path;
use text::*;

fn conf() -> Conf {
    Conf {
        window_title: format!("Starlit Hollow {}", discord::BETA_TAG),
        window_width: 800,
        window_height: 600,
        window_resizable: false,
        // Macs draw with Metal, Apple's own graphics system (OpenGL is deprecated there)
        platform: macroquad::miniquad::conf::Platform {
            apple_gfx_api: if cfg!(target_os = "macos") {
                macroquad::miniquad::conf::AppleGfxApi::Metal
            } else {
                macroquad::miniquad::conf::AppleGfxApi::OpenGl
            },
            ..Default::default()
        },
        ..Default::default()
    }
}

pub enum Scene {
    Title,
    World,
    Battle(Box<Battle>),
    GameOver,
    Ending,
    /// The secret code's black-screen scene: (time, stage)
    Abyss(f32, u8),
    /// Falling into the Underworld after Marrow drops the key
    Descent(f32),
}

/// Something that happens after a short screen transition.
pub enum Pending {
    Room(usize, char),
    /// through a doorway into a room, arriving at this spot (pixels)
    Enter(usize, Vec2),
    Travel(usize),
    Battle(usize, Option<(usize, usize)>),
}

/// Something that happens once the current dialogue closes.
pub enum AfterDlg {
    Shop(String, Vec<usize>),
    Battle(usize, Option<(usize, usize)>),
}

pub struct Game {
    pub data: GameData,
    pub run: RunState,
    pub records: Records,
    pub scene: Scene,
    pub dialogue: Option<Dialogue>,
    pub cheats: Cheats,
    pub link: link::AdminHost,
    pub toast: Option<(String, f32)>,
    pub title_sel: usize,
    pub inv_open: bool,
    pub inv_sel: usize,
    pub door_lock: bool,
    pub facing: Vec2,
    pub walk_t: f32,
    pub time: f32,
    pub quit: bool,
    pub presence: discord::Presence,
    pub after_dialogue: Option<AfterDlg>,
    pub shop: Option<world::ShopUi>,
    pub map_open: bool,
    pub map_sel: usize,
    /// the map screen's picture of the world (rebuilt when the map opens)
    /// draw the room at this spot instead of following the player (map export)
    pub export_origin: Option<Vec2>,
    pub mote_trail: VecDeque<Vec2>,
    pub banner: Option<(String, f32)>,
    /// (elapsed, duration, what happens at the end)
    pub trans: Option<(f32, f32, Pending)>,
    pub fade: f32,
    /// ending number, current line, characters shown
    pub ending: (usize, usize, f32),
    /// An open text box: secret code or admin password.
    pub entry: Option<(EntryKind, String)>,
    pub admin_unlocked: bool,
    pub pw_fails: u32,
    pub pw_locked_until: f32,
    /// Stats at the start of Marrow's fight; restored if he catches cheating.
    pub abyss_base: Option<RunState>,
    /// The admin panel was used (or opened) during the abyss.
    pub abyss_tamper: bool,
    /// Marrow has caught you and is waiting for the panel to close.
    pub marrow_holding: bool,
    /// Secret code: Marrow can't see the admin panel or cheats (this session).
    pub marrow_blind: bool,
    /// The master code: no limits at all (this session).
    pub master: bool,
    pub settings: settings::Settings,
    pub settings_ui: Option<menus::SettingsUi>,
    pub ach_open: bool,
    pub ach_page: usize,
    pub updates: updates::Checker,
    /// live positions of the current room's wandering creatures
    pub roam: Vec<world::Roam>,
    /// an encounter you fled from, ignored until you walk away
    pub ignore_enc: Option<(usize, usize)>,
    /// extra lines for the Neutral ending
    pub ending_extra: Vec<String>,
    /// on-screen keyboard cursor (row, column)
    pub kb_sel: (usize, usize),
    /// music chosen from the admin panel, instead of the scene's own
    pub music_override: Option<audio::Track>,
    /// a white screen flash (admin event)
    pub fx_flash: f32,
}

/// The on-screen keyboard for typing codes with a controller. The last row
/// is DEL, PASTE and OK.
const KB_ROWS: [&str; 5] = ["ABCDEFGHIJ", "KLMNOPQRST", "UVWXYZ0123", "456789-#$@", "!%&*_.?+ /"];
const KB_KEYS: [&str; 3] = ["DEL", "PASTE", "OK"];

#[derive(Clone, Copy, PartialEq)]
pub enum EntryKind {
    Code,
    Password,
}

impl Game {
    fn new() -> Self {
        let settings = settings::load();
        let (mut data, err) = GameData::load_or_create();
        // Older game.json files don't have the secret ending yet.
        let built_in = story::endings();
        while data.endings.len() < built_in.len() {
            data.endings.push(built_in[data.endings.len()].clone());
        }
        let run = RunState::new(&data);
        let mut g = Self {
            records: load_json(RECORDS_FILE).unwrap_or_default(),
            run,
            data,
            scene: Scene::Title,
            dialogue: None,
            cheats: Cheats::default(),
            link: link::AdminHost::new(),
            toast: None,
            title_sel: 0,
            inv_open: false,
            inv_sel: 0,
            door_lock: false,
            facing: vec2(0.0, 1.0),
            walk_t: 0.0,
            time: 0.0,
            quit: false,
            presence: discord::Presence::start(),
            after_dialogue: None,
            shop: None,
            map_open: false,
            map_sel: 0,
            export_origin: None,
            mote_trail: VecDeque::new(),
            banner: None,
            trans: None,
            fade: 1.0,
            ending: (0, 0, 0.0),
            entry: None,
            admin_unlocked: false,
            pw_fails: 0,
            pw_locked_until: 0.0,
            abyss_base: None,
            abyss_tamper: false,
            marrow_holding: false,
            marrow_blind: false,
            master: false,
            updates: updates::Checker::start(settings.check_updates),
            settings,
            settings_ui: None,
            ach_open: false,
            ach_page: 0,
            roam: vec![],
            ignore_enc: None,
            ending_extra: vec![],
            kb_sel: (0, 0),
            music_override: None,
            fx_flash: 0.0,
        };
        if let Some(e) = err {
            g.toast(e);
        }
        g
    }

    pub fn toast(&mut self, s: impl Into<String>) {
        self.toast = Some((s.into(), 3.0));
    }

    fn close_menus(&mut self) {
        self.inv_open = false;
        self.map_open = false;
        self.shop = None;
        self.after_dialogue = None;
        self.trans = None;
    }

    pub fn new_game(&mut self) {
        self.run = RunState::new(&self.data);
        self.close_menus();
        self.spawn_in_room(0, 'P');
        self.scene = Scene::World;
        self.fade = 1.0;
        self.dialogue = if self.data.intro_lines.is_empty() {
            None
        } else {
            Some(Dialogue::scene(self.data.intro_lines.clone()))
        };
    }

    /// Starts a short transition; `p` happens when the screen is dark.
    pub fn begin(&mut self, p: Pending) {
        let dur = match p {
            Pending::Battle(..) => {
                audio::sfx(audio::Sfx::Encounter);
                0.55
            }
            Pending::Travel(_) => 0.6,
            Pending::Room(..) => {
                audio::sfx(audio::Sfx::Door);
                0.22
            }
            // a quick blink between rooms, like walking around a corner
            Pending::Enter(..) => 0.16,
        };
        self.trans = Some((0.0, dur, p));
    }

    fn run_pending(&mut self, p: Pending) {
        let doorway = matches!(p, Pending::Enter(..));
        match p {
            Pending::Room(r, ch) => self.spawn_in_room(r, ch),
            Pending::Enter(r, p) => self.spawn_at(r, p),
            Pending::Travel(r) => {
                self.spawn_in_room(r, 'S');
                audio::sfx(audio::Sfx::Save);
            }
            // the Demon King's fight is watched, like Marrow's
            Pending::Battle(e, src) if self.data.enemies.get(e).is_some_and(|x| x.abyss) => self.begin_watched_fight(e, src, false),
            Pending::Battle(e, src) => self.start_battle(e, src),
        }
        self.fade = if doorway { 0.5 } else { 1.0 };
    }

    pub fn load_game(&mut self) -> bool {
        match load_json::<RunState>(SAVE_FILE) {
            Some(r) => {
                self.run = r;
                if self.run.room >= self.data.rooms.len() {
                    self.spawn_in_room(0, 'P');
                } else {
                    // you save beside a lantern; if the room has changed shape
                    // since (an older save, or an edited world), go back to it
                    let room = &self.data.rooms[self.run.room];
                    let (tx, ty) = world::tile_of(vec2(self.run.x, self.run.y));
                    let by_lantern = [(0, 1), (1, 0), (-1, 0), (0, -1)].iter().any(|(dx, dy)| room.tile(tx + dx, ty + dy) == 'S');
                    let has_lantern = room.find('S').is_some();
                    if self.blocked(vec2(self.run.x, self.run.y)) || (has_lantern && !by_lantern) {
                        self.spawn_in_room(self.run.room, if has_lantern { 'S' } else { 'P' });
                        self.banner = None;
                    }
                }
                self.scene = Scene::World;
                self.dialogue = None;
                self.close_menus();
                self.door_lock = true;
                self.mote_trail.clear();
                self.fade = 1.0;
                true
            }
            None => false,
        }
    }

    pub fn save_game(&mut self) {
        match save_json(SAVE_FILE, &self.run) {
            Ok(()) => self.toast("Game saved."),
            Err(e) => self.toast(format!("Save failed: {e}")),
        }
    }

    pub fn start_battle(&mut self, enemy: usize, source: Option<(usize, usize)>) {
        self.dialogue = None;
        self.close_menus();
        let mut b = Battle::new(enemy, source, &self.data);
        b.mercy = self.run.mercy_bonus;
        self.scene = Scene::Battle(Box::new(b));
    }

    fn finish_battle(&mut self, o: Outcome) {
        let (source, e, hits) = match &self.scene {
            Scene::Battle(b) => (b.source, self.data.enemies.get(b.enemy).cloned().unwrap_or_default(), b.hits_taken),
            _ => (None, EnemyCfg::default(), 0),
        };
        let greed = 1.0 + self.run.perk(&self.data, 5);
        let killed = match o {
            Outcome::Died => {
                self.scene = Scene::GameOver;
                return;
            }
            Outcome::Fled => {
                // walk away; the creature stays put until you come back
                self.ignore_enc = source;
                self.scene = Scene::World;
                self.fade = 1.0;
                self.toast("You got away!");
                return;
            }
            Outcome::Won { xp, gold } => {
                self.run.killed += 1;
                self.run.gold += (gold * greed).round();
                self.run.friendship = (self.run.friendship - if e.is_boss { 8 } else { 3 }).max(0);
                if self.run.add_xp(xp, &self.data) {
                    self.toast(format!("Your LV increased to {}!", self.run.lv(&self.data)));
                    audio::sfx(audio::Sfx::LevelUp);
                }
                true
            }
            Outcome::Spared { gold } => {
                self.run.spared += 1;
                self.run.gold += (gold * greed).round();
                self.run.friendship = (self.run.friendship + if e.is_boss { 4 } else { 2 }).min(100);
                // kindness makes your light grow too, so peaceful runs level up
                if self.run.add_xp(e.xp, &self.data) {
                    self.toast(format!("Your LV increased to {}!", self.run.lv(&self.data)));
                    audio::sfx(audio::Sfx::LevelUp);
                }
                false
            }
        };
        if let Some(s) = source {
            if !self.run.cleared.contains(&s) {
                self.run.cleared.push(s);
            }
        }
        if e.demon {
            self.abyss_base = None;
            self.records.underworld_done = true;
            let _ = save_json(RECORDS_FILE, &self.records);
            self.unlock("end_underworld");
            self.finish_run(Some(8));
            return;
        }
        if e.abyss {
            self.abyss_base = None;
            // a one in a million chance that Marrow drops the key to the Underworld
            if self.run.key_guaranteed || one_in_a_million() {
                self.run.key_guaranteed = false;
                self.unlock("keybearer");
                self.scene = Scene::Descent(0.0);
                self.dialogue = Some(Dialogue::scene(story::DESCENT.iter().map(|s| s.to_string()).collect()));
                return;
            }
            self.finish_run(Some(3));
            return;
        }
        if e.samiel {
            // no shard and no ending: the count goes on, and so do you
            if killed {
                self.unlock("samiel");
            } else {
                self.unlock("samiel_sleep");
            }
            self.scene = Scene::World;
            self.fade = 1.0;
            let lines = if killed { e.after_kill.clone() } else { vec![e.spare_text.clone()] };
            self.dialogue = Some(Dialogue::scene(lines));
            return;
        }
        if e.is_boss && hits == 0 && source.is_some() {
            self.unlock("untouched");
        }
        if e.ends_game && source.is_some() {
            self.finish_run(None);
            return;
        }
        self.scene = Scene::World;
        self.fade = 1.0;
        if e.is_boss && source.is_some() {
            let idx = match &source {
                Some((room, i)) => self.data.rooms.get(*room).and_then(|r| r.encounters.get(*i)).map(|en| en.enemy),
                None => None,
            };
            if e.superboss {
                // superbosses give a unique accessory instead of a shard
                if let Some(i) = idx {
                    if !self.run.supers.contains(&i) {
                        self.run.supers.push(i);
                        self.run.superbosses += 1;
                    }
                    let n = self.data.enemies.iter().enumerate().filter(|(_, x)| x.superboss).position(|(j, _)| j == i);
                    if let Some(item) = n.map(|n| 35 + n).filter(|&it| it < self.data.items.len()) {
                        self.run.inventory.push(item);
                    }
                }
            } else {
                self.run.shards += 1;
                self.run.hp += 5.0;
                if let Some(i) = idx {
                    self.run.boss_fate.retain(|(x, _)| *x != i);
                    self.run.boss_fate.push((i, !killed));
                }
            }
            if killed {
                self.run.bosses_killed += 1;
            } else {
                self.run.bosses_spared += 1;
            }
            let mut lines = if killed { e.after_kill.clone() } else { e.after_spare.clone() };
            if self.run.mote_left {
                lines.retain(|l| !l.starts_with("[Mote]"));
            } else if killed && self.run.spared == 0 && self.run.killed >= 15 {
                // Cruelty drives Mote away.
                lines.extend(story::MOTE_LEAVES.iter().map(|s| s.to_string()));
                self.run.mote_left = true;
            }
            if !lines.is_empty() {
                self.dialogue = Some(Dialogue::scene(lines));
            }
        }
    }

    /// `forced` picks the ending (secret codes); otherwise the run decides.
    fn finish_run(&mut self, forced: Option<usize>) {
        let which = forced
            .unwrap_or_else(|| story::ending_for_run(&self.run, &self.data))
            .min(self.data.endings.len().saturating_sub(1));
        // the Neutral ending remembers what happened to each boss
        self.ending_extra.clear();
        if which == 1 {
            let area_bosses: Vec<usize> = self
                .data
                .enemies
                .iter()
                .enumerate()
                .filter(|(_, e)| e.is_boss && !e.superboss && !e.ends_game && !e.abyss && !e.samiel)
                .map(|(i, _)| i)
                .collect();
            for (n, i) in area_bosses.iter().enumerate().take(story::BOSS_EPILOGUE.len()) {
                if let Some((_, spared)) = self.run.boss_fate.iter().find(|(x, _)| x == i) {
                    let (s, k) = story::BOSS_EPILOGUE[n];
                    self.ending_extra.push(if *spared { s } else { k }.to_string());
                }
            }
        }
        let r = &mut self.records;
        r.runs_won += 1;
        r.best_time = Some(r.best_time.map_or(self.run.play_time, |t| t.min(self.run.play_time)));
        r.best_spared = r.best_spared.max(self.run.spared);
        if self.run.killed == 0 {
            r.peaceful_wins += 1;
        }
        if !r.endings.contains(&which) {
            r.endings.push(which);
        }
        let _ = save_json(RECORDS_FILE, &self.records);
        let ach = ["end_pacifist", "end_neutral", "end_violent", "end_secret", "end_true", "end_two", "end_stay", "end_trials"];
        if let Some(a) = ach.get(which) {
            self.unlock(a);
        }
        if self.run.play_time < 20.0 * 60.0 && which != 3 && forced.is_none() {
            self.unlock("speedy");
        }
        self.ending = (which, 0, 0.0);
        self.fade = 1.0;
        self.scene = Scene::Ending;
    }

    /// The current ending's lines, including the Neutral ending's epilogue.
    fn ending_lines(&self) -> Vec<String> {
        let mut v = self.data.endings.get(self.ending.0).map(|e| e.lines.clone()).unwrap_or_default();
        if !self.ending_extra.is_empty() {
            let last = v.pop();
            v.extend(self.ending_extra.iter().cloned());
            v.extend(last);
        }
        v
    }

    fn update(&mut self, dt: f32) {
        self.time += dt;
        self.fade = (self.fade - dt * 3.0).max(0.0);
        self.fx_flash = (self.fx_flash - dt * 2.0).max(0.0);
        self.check_achievements();
        if let Some((_, t)) = &mut self.banner {
            *t -= dt;
            if *t <= 0.0 {
                self.banner = None;
            }
        }
        if let Some((t, dur, _)) = &mut self.trans {
            *t += dt;
            if *t >= *dur {
                if let Some((_, _, p)) = self.trans.take() {
                    self.run_pending(p);
                }
            }
            return;
        }
        // Marrow sees the admin panel and cheats: the fight starts over
        if self.in_abyss_fight() && !self.marrow_blind {
            let caught = self.link.connected() || self.abyss_tamper || self.cheats.god || self.cheats.one_hit;
            if caught {
                if !self.marrow_holding || self.abyss_tamper {
                    if let Scene::Battle(b) = &self.scene {
                        let (enemy, source) = (b.enemy, b.source);
                        self.begin_watched_fight(enemy, source, true);
                    }
                }
                self.marrow_holding = true;
                if self.link.connected() {
                    // frozen on his warning until the panel is closed
                    return;
                }
            } else {
                self.marrow_holding = false;
            }
        }
        let mut outcome = None;
        if let Scene::Battle(b) = &mut self.scene {
            self.run.play_time += dt;
            outcome = b.update(dt, &self.data, &mut self.run, &self.cheats);
        }
        if let Some(o) = outcome {
            self.finish_battle(o);
            return;
        }
        match self.scene {
            Scene::Title => self.update_title(),
            Scene::World => self.update_world(dt),
            Scene::GameOver => {
                if confirm() {
                    if !self.load_game() {
                        self.new_game();
                    }
                } else if cancel() {
                    self.scene = Scene::Title;
                }
            }
            Scene::Ending => self.update_ending(dt),
            Scene::Abyss(..) => self.update_abyss(dt),
            Scene::Descent(..) => self.update_descent(dt),
            Scene::Battle(_) => {}
        }
    }

    fn update_presence(&mut self) {
        let lv = self.run.lv(&self.data);
        let details = if self.link.paused() {
            "Tinkering in the admin panel".to_string()
        } else {
            match &self.scene {
                Scene::Abyss(..) => "Somewhere in the dark...".to_string(),
                Scene::Descent(..) => "Falling...".to_string(),
                Scene::Title => "On the title screen".to_string(),
                Scene::World => match self.room() {
                    Some(r) => format!("Exploring {}", r.name),
                    None => "Lost in the void".to_string(),
                },
                Scene::Battle(b) => {
                    let name = self.data.enemies.get(b.enemy).map_or("something", |e| e.name.as_str());
                    if b.is_boss(&self.data) {
                        format!("Facing {name}")
                    } else {
                        format!("In a battle with {name}")
                    }
                }
                Scene::GameOver => "Light flickered out...".to_string(),
                Scene::Ending => "Carried the last lantern".to_string(),
            }
        };
        let state = match self.scene {
            Scene::Title => discord::BETA_TAG.to_string(),
            _ => format!("LV {lv} Â· {}", discord::BETA_TAG),
        };
        let app_id = std::env::var("STARLIT_DISCORD_ID").unwrap_or_else(|_| self.data.discord_app_id.clone());
        self.presence.set(discord::Status { app_id, details, state });
    }

    pub fn title_options(&self) -> Vec<&'static str> {
        let mut v = vec![];
        if Path::new(SAVE_FILE).exists() {
            v.push("Continue");
        }
        v.extend(["New Game", "Settings", "Achievements", "Quit"]);
        v
    }

    fn update_title(&mut self) {
        // Windows can deliver a stray key event as the window opens; ignore it.
        if self.time < 0.5 {
            return;
        }
        self.updates.poll();
        if self.ach_open {
            let pages = achievements::ALL.len().div_ceil(14);
            if pressed_right() {
                self.ach_page = (self.ach_page + 1) % pages;
            }
            if pressed_left() {
                self.ach_page = (self.ach_page + pages - 1) % pages;
            }
            if cancel() || confirm() || is_key_pressed(KeyCode::Escape) {
                self.ach_open = false;
                audio::sfx(audio::Sfx::Back);
            }
            return;
        }
        if self.updates.newer.is_some() && is_key_pressed(KeyCode::U) {
            self.updates.update_now();
        }
        if self.updates.poll_update() {
            // the installer takes it from here, and starts the new version
            std::process::exit(0);
        }
        let opts = self.title_options();
        let n = opts.len();
        self.title_sel = self.title_sel.min(n - 1);
        if pressed_up() {
            self.title_sel = (self.title_sel + n - 1) % n;
            audio::sfx(audio::Sfx::Move);
        }
        if pressed_down() {
            self.title_sel = (self.title_sel + 1) % n;
            audio::sfx(audio::Sfx::Move);
        }
        if confirm() {
            audio::sfx(audio::Sfx::Select);
            match opts[self.title_sel] {
                "Continue" => {
                    if !self.load_game() {
                        self.toast("Save file is unreadable.");
                    }
                }
                "New Game" => self.new_game(),
                "Settings" => self.open_settings(),
                "Achievements" => {
                    self.ach_open = true;
                    self.ach_page = 0;
                }
                _ => self.quit = true,
            }
        }
    }

    fn draw(&self) {
        clear_background(BLACK);
        match &self.scene {
            Scene::Title => self.draw_title(),
            Scene::World => self.draw_world(),
            Scene::Battle(b) => b.draw(&self.data, &self.run, &self.cheats),
            Scene::GameOver => {
                center_text("YOUR LIGHT FLICKERED OUT", 220.0, 44, RED);
                center_text("...but it isn't gone yet.", 280.0, 26, WHITE);
                center_text("Z: try again from your last save      X: title", 360.0, 22, GRAY);
            }
            Scene::Ending => self.draw_ending(),
            Scene::Abyss(t, stage) => self.draw_abyss(*t, *stage),
            Scene::Descent(t) => self.draw_descent(*t),
        }
        if let Some(d) = &self.dialogue {
            if matches!(self.scene, Scene::World | Scene::Abyss(..) | Scene::Descent(..)) {
                d.draw(self.time);
            }
        }
        self.draw_transition();
        if self.fx_flash > 0.0 {
            draw_rectangle(0.0, 0.0, 800.0, 600.0, Color::new(1.0, 1.0, 1.0, self.fx_flash.min(1.0)));
        }
    }

    /// Scripted events sent from the admin panel.
    fn run_event(&mut self, ev: link::GameEvent) {
        use link::GameEvent::*;
        let status = match ev {
            Dialogue(lines) => {
                if matches!(self.scene, Scene::World) && !lines.is_empty() {
                    self.dialogue = Some(text::Dialogue::scene(lines));
                    "Cutscene playing.".to_string()
                } else {
                    "Cutscenes play while exploring.".to_string()
                }
            }
            Toast(t) => {
                self.toast(t);
                "Message shown.".into()
            }
            SpawnHere(enemy) => self.spawn_near_player(enemy),
            Music(i) => {
                self.music_override = usize::try_from(i).ok().map(audio::Track::from_index);
                if i < 0 { "Music back to normal.".into() } else { "Music changed.".into() }
            }
            Flash => {
                self.fx_flash = 1.0;
                "Flash!".into()
            }
        };
        self.link.status = status;
    }

    /// Adds an encounter with `enemy` two tiles from the player.
    fn spawn_near_player(&mut self, enemy: usize) -> String {
        if !matches!(self.scene, Scene::World) || enemy >= self.data.enemies.len() {
            return "Spawning works while exploring.".into();
        }
        let (px, py) = world::tile_of(vec2(self.run.x, self.run.y));
        let room = self.run.room;
        let Some(r) = self.data.rooms.get(room) else { return "No room.".into() };
        let spot = [(2, 0), (-2, 0), (0, 2), (0, -2), (2, 2), (-2, -2), (2, -2), (-2, 2), (1, 0), (0, 1)]
            .iter()
            .map(|(dx, dy)| (px + dx, py + dy))
            .find(|&(x, y)| matches!(r.tile(x, y), '.' | ','));
        let Some((x, y)) = spot else { return "No room to spawn here.".into() };
        self.data.rooms[room].encounters.push(EncounterCfg { x, y, enemy });
        let c = world::tile_center(x, y);
        self.roam.push(world::Roam { pos: c, home: c, goal: c, wait: 1.0 });
        self.link.send_data = true;
        format!("Spawned {} next to you.", self.data.enemies[enemy].name)
    }

    fn draw_transition(&self) {
        if let Some((t, dur, p)) = &self.trans {
            let k = (t / dur).clamp(0.0, 1.0);
            match p {
                Pending::Battle(..) => {
                    // flash, then bars sweep shut over the screen
                    if k < 0.35 && (k * 20.0) as i32 % 2 == 0 {
                        draw_rectangle(0.0, 0.0, 800.0, 600.0, Color::new(1.0, 1.0, 1.0, 0.5));
                    }
                    let c = ((k - 0.3) / 0.7).clamp(0.0, 1.0);
                    for i in 0..12 {
                        let y = i as f32 * 50.0;
                        let w = 800.0 * c;
                        let x = if i % 2 == 0 { 0.0 } else { 800.0 - w };
                        draw_rectangle(x, y, w, 50.0, BLACK);
                    }
                    let p = vec2(self.run.x, self.run.y) + self.view_origin();
                    draw_spark(p, 8.0 + k * 20.0, Color::new(1.0, 0.95, 0.6, 1.0 - c * 0.5));
                }
                Pending::Travel(_) => {
                    draw_rectangle(0.0, 0.0, 800.0, 600.0, Color::new(1.0, 0.95, 0.8, k * 0.3));
                    draw_rectangle(0.0, 0.0, 800.0, 600.0, Color::new(0.0, 0.0, 0.0, k));
                }
                Pending::Room(..) | Pending::Enter(..) => draw_rectangle(0.0, 0.0, 800.0, 600.0, Color::new(0.0, 0.0, 0.0, k)),
            }
        } else if self.fade > 0.0 {
            draw_rectangle(0.0, 0.0, 800.0, 600.0, Color::new(0.0, 0.0, 0.0, self.fade));
        }
    }

    fn music_track(&self) -> Option<audio::Track> {
        if let Some(t) = self.music_override {
            return Some(t);
        }
        Some(match &self.scene {
            Scene::Title => audio::Track::Title,
            Scene::World if self.room().is_some_and(|r| r.underworld) => audio::Track::Underworld,
            Scene::World => audio::Track::Area(self.run.room / 10),
            Scene::Battle(b) => match self.data.enemies.get(b.enemy) {
                Some(e) if e.demon => audio::Track::DemonKing,
                Some(e) if e.samiel => audio::Track::Samiel,
                Some(e) if e.abyss => audio::Track::Marrow,
                Some(e) if e.ends_game => audio::Track::Final,
                Some(e) if e.superboss => audio::Track::Superboss,
                Some(e) if e.is_boss && e.music >= 0 => audio::Track::BossTheme(e.music as usize),
                Some(e) if e.is_boss => audio::Track::Boss,
                _ => audio::Track::Battle,
            },
            Scene::GameOver => audio::Track::GameOver,
            Scene::Ending => audio::Track::Ending,
            Scene::Abyss(_, st) if *st < 2 => return None,
            Scene::Descent(..) => audio::Track::Underworld,
            Scene::Abyss(..) => audio::Track::Marrow,
        })
    }

    fn draw_title(&self) {
        // after escaping the Underworld, the title screen burns forever
        let fire = self.records.underworld_done;
        if fire {
            for k in 0..12 {
                let y = 600.0 - k as f32 * 50.0;
                draw_rectangle(0.0, y - 50.0, 800.0, 50.0, Color::new(0.35 - k as f32 * 0.028, 0.04, 0.0, 1.0));
            }
            for i in 0..120 {
                let x = (i as f32 * 61.3 + (self.time * 0.7 + i as f32).sin() * 8.0) % 800.0;
                let y = 600.0 - ((i as f32 * 47.9 + self.time * (40.0 + (i % 5) as f32 * 15.0)) % 620.0);
                let c = if i % 3 == 0 { Color::new(1.0, 0.85, 0.3, 0.9) } else { Color::new(1.0, 0.35, 0.05, 0.8) };
                draw_rectangle(x, y, 2.0, 5.0, c);
            }
        } else {
            for i in 0..80 {
                let x = (i as f32 * 131.7) % 800.0;
                let y = (i as f32 * 71.3 + self.time * 10.0) % 600.0;
                let a = 0.3 + 0.4 * ((self.time * 1.5 + i as f32).sin()).abs();
                draw_circle(x, y, 1.4, Color::new(0.8, 0.85, 1.0, a));
            }
        }
        let flicker = 0.85 + 0.15 * (self.time * 9.0).sin().abs();
        let title_col = if fire { Color::new(1.0, 0.45 * flicker, 0.1, 1.0) } else { Color::new(1.0, 0.9, 0.55, 1.0) };
        center_text(&self.data.title, 170.0, 64, title_col);
        center_text(if fire { "the fire remembers you" } else { "a tiny lantern-lit adventure" }, 210.0, 22, if fire { ORANGE } else { GRAY });
        center_text(discord::BETA_TAG, 240.0, 20, ORANGE);
        for (i, o) in self.title_options().iter().enumerate() {
            let y = 290.0 + i as f32 * 36.0;
            let c = if i == self.title_sel { YELLOW } else { WHITE };
            center_text(o, y, 30, c);
            if i == self.title_sel {
                let w = measure_text(o, None, 30, 1.0).width;
                draw_spark(vec2(400.0 - w / 2.0 - 24.0, y - 10.0), 8.0, SKYBLUE);
            }
        }
        if let Some(v) = &self.updates.newer {
            let line = match &self.updates.status {
                Some(st) => st.clone(),
                None => format!("Update available: {v}   (press U to update)"),
            };
            center_text(&line, 268.0 - 4.0, 18, GREEN);
        }
        let r = &self.records;
        let best = r.best_time.map_or("--".to_string(), fmt_time);
        center_text(
            &format!(
                "Runs won: {}   Best time: {}   Most spared: {}   Peaceful wins: {}",
                r.runs_won, best, r.best_spared, r.peaceful_wins
            ),
            505.0,
            20,
            LIGHTGRAY,
        );
        center_text("Arrows/WASD move   Z confirm   X back   C items   M map   I code   Esc settings", 560.0, 18, GRAY);
        if self.ach_open {
            self.draw_achievements();
        }
    }

    fn update_ending(&mut self, dt: f32) {
        let lines = self.ending_lines();
        let speed = self.data.battle.text_speed * settings::text_mul();
        let (_, line, shown) = &mut self.ending;
        let Some(l) = lines.get(*line) else {
            if confirm() {
                self.scene = Scene::Title;
                self.fade = 1.0;
            }
            return;
        };
        let total = text::split_speaker(l).1.chars().count() as f32;
        let before = *shown as usize;
        *shown = (*shown + dt * speed * 0.8).min(total);
        if *shown as usize > before {
            audio::sfx(audio::Sfx::Blip);
        }
        if confirm() {
            if *shown < total {
                *shown = total;
            } else {
                *line += 1;
                *shown = 0.0;
            }
        }
    }

    fn draw_ending(&self) {
        let (which, line, shown) = self.ending;
        let t = self.time;
        // the sky: stars rising (pacifist: the whole Hollow lights up below)
        let warm = matches!(which, 0 | 4 | 5 | 7);
        let dark = which == 2;
        let secret = which == 3;
        if secret {
            // the whole sky, in every color
            for i in 0..260 {
                let x = (i as f32 * 61.7) % 800.0;
                let y = (i as f32 * 37.3 + t * (8.0 + (i % 9) as f32 * 3.0)) % 600.0;
                let h = (i as f32 * 0.07 + t * 0.2).fract();
                let (r, g, b) = (
                    0.6 + 0.4 * (h * 6.28).sin(),
                    0.6 + 0.4 * (h * 6.28 + 2.1).sin(),
                    0.6 + 0.4 * (h * 6.28 + 4.2).sin(),
                );
                let a = 0.5 + 0.5 * (t * 3.0 + i as f32).sin().abs();
                draw_spark(vec2(x, y), 1.5 + (i % 4) as f32, Color::new(r, g, b, a));
            }
        }
        for i in 0..120 {
            let x = (i as f32 * 131.7) % 800.0;
            let y = 600.0 - ((i as f32 * 53.3 + t * (12.0 + (i % 7) as f32 * 4.0)) % 640.0);
            let a = if dark { 0.15 } else { 0.4 + 0.4 * ((t * 2.0 + i as f32).sin()).abs() };
            let c = if warm && i % 3 == 0 { Color::new(1.0, 0.85, 0.45, a) } else { Color::new(0.8, 0.85, 1.0, a) };
            draw_circle(x, y, 1.6, c);
        }
        if warm {
            for i in 0..30 {
                let x = 20.0 + i as f32 * 26.0;
                let g = 0.3 + 0.3 * (t * 2.0 + i as f32).sin().abs();
                draw_circle(x, 590.0 - (i % 3) as f32 * 8.0, 6.0, Color::new(1.0, 0.85, 0.4, g));
            }
        } else if which == 1 || which == 6 {
            let g = 0.4 + 0.3 * (t * 3.0).sin().abs();
            draw_circle(400.0, 585.0, 5.0, Color::new(1.0, 0.85, 0.4, g));
        }
        // you, rising
        let rise = (t * 6.0).min(160.0);
        draw_spark(vec2(400.0, 330.0 - rise * 0.5), 10.0 + (t * 3.0).sin() * 2.0, Color::new(1.0, 0.95, 0.6, 1.0));
        let Some(end) = self.data.endings.get(which) else {
            center_text("THE END", 200.0, 48, WHITE);
            center_text("Z: return to title", 560.0, 22, GRAY);
            return;
        };
        center_text(&end.title, 80.0, 44, Color::new(1.0, 0.85, 0.4, 1.0));
        center_text(&format!("{} ending", ENDING_NAMES.get(which).copied().unwrap_or("?")), 112.0, 20, GRAY);
        if let Some(l) = self.ending_lines().get(line) {
            let (speaker, txt) = text::split_speaker(l);
            let r = Rect::new(60.0, 380.0, 680.0, 150.0);
            draw_box(r);
            let mut y = r.y + 36.0;
            if let Some(sp) = speaker {
                draw_text(sp, r.x + 20.0, y, 24.0, YELLOW);
                y += 30.0;
            }
            draw_wrapped(txt, r.x + 20.0, y, r.w - 40.0, 24, WHITE, shown as usize);
        } else {
            let r = &self.run;
            let stats = format!(
                "Time {}    LV {}    Spared {}    Defeated {}    Shards {}/9",
                fmt_time(r.play_time),
                r.lv(&self.data),
                r.spared,
                r.killed,
                r.shards
            );
            center_text("THE END", 420.0, 40, WHITE);
            center_text(&stats, 470.0, 22, LIGHTGRAY);
            let main = self.records.endings.iter().filter(|&&i| i != 3).count();
            let secret = if self.records.endings.contains(&3) { "  + the secret one" } else { "" };
            center_text(&format!("Endings found: {main} / 7{secret}"), 505.0, 20, SKYBLUE);
            center_text("Z: return to title", 560.0, 22, GRAY);
        }
    }

    fn draw_toast(&mut self, dt: f32) {
        if let Some((msg, t)) = &mut self.toast {
            *t -= dt;
            let w = measure_text(msg.as_str(), None, 22, 1.0).width + 30.0;
            draw_rectangle(400.0 - w / 2.0, 8.0, w, 34.0, Color::new(0.0, 0.0, 0.0, 0.8));
            draw_rectangle_lines(400.0 - w / 2.0, 8.0, w, 34.0, 2.0, YELLOW);
            center_text(msg, 32.0, 22, YELLOW);
            if *t <= 0.0 {
                self.toast = None;
            }
        }
    }
}

pub fn fmt_time(t: f32) -> String {
    let s = t as u32;
    format!("{}:{:02}", s / 60, s % 60)
}

impl Game {
    fn handle_admin(&mut self, msg: link::ToGame) {
        use link::ToGame::*;
        // Marrow notices anything the admin panel does during his fight.
        if self.in_abyss() && !self.marrow_blind {
            self.abyss_tamper = true;
        }
        match msg {
            Hello(_) => {}
            Data(d) => self.data = d,
            Run(r) => {
                // Position/room/time stay game-owned so the player doesn't jump.
                let cur = &mut self.run;
                cur.hp = r.hp;
                cur.xp = r.xp;
                cur.gold = r.gold;
                cur.inventory = r.inventory;
                cur.cleared = r.cleared;
                cur.given = r.given;
                cur.spared = r.spared;
                cur.killed = r.killed;
                cur.weapon = r.weapon;
                cur.armor = r.armor;
                cur.accessory = r.accessory;
                cur.friendship = r.friendship;
                cur.lanterns = r.lanterns;
                cur.visited = r.visited;
                cur.shards = r.shards;
                cur.mote_left = r.mote_left;
            }
            Cheats(c) => self.cheats = c,
            Battle(bi) => {
                if let Scene::Battle(b) = &mut self.scene {
                    b.hp = bi.hp;
                    b.mercy = bi.mercy;
                }
            }
            Pause(p) => self.link.pause = p,
            Event(ev) => self.run_event(ev),
            SetPassword(h) => {
                self.link.status = match security::set_hash(&h) {
                    Ok(()) => "Admin password changed.".into(),
                    Err(e) => format!("Couldn't change password: {e}"),
                };
            }
            Req(r) => self.apply_req(r),
        }
    }

    fn apply_req(&mut self, r: link::Req) {
        use link::Req::*;
        let status = match r {
            StartBattle(i) => {
                self.start_battle(i, None);
                self.link.pause = false;
                "Battle started (game unpaused).".to_string()
            }
            Teleport(i) => {
                self.close_menus();
                self.spawn_in_room(i, 'P');
                self.scene = Scene::World;
                self.dialogue = None;
                format!("Teleported to room {i}.")
            }
            SaveData => match self.data.save() {
                Ok(()) => format!("Saved {GAME_FILE}"),
                Err(e) => format!("Save failed: {e}"),
            },
            ReloadData => {
                let (d, err) = GameData::load_or_create();
                self.data = d;
                self.link.send_data = true;
                err.unwrap_or_else(|| "Reloaded game data from disk.".into())
            }
            ResetData => {
                self.data = GameData::default();
                self.link.send_data = true;
                "Defaults restored (not written to disk until you Save).".into()
            }
            RefreshContent => {
                self.data.refresh_content();
                self.link.send_data = true;
                format!(
                    "Loaded {} rooms and {} enemies (not written to disk until you Save).",
                    self.data.rooms.len(),
                    self.data.enemies.len()
                )
            }
            SaveGame => match save_json(SAVE_FILE, &self.run) {
                Ok(()) => "Progress saved.".into(),
                Err(e) => format!("Save failed: {e}"),
            },
            LoadGame => {
                if self.load_game() { "Progress loaded.".into() } else { "No readable save file.".into() }
            }
            DeleteSave => match std::fs::remove_file(SAVE_FILE) {
                Ok(()) => "Save file deleted.".into(),
                Err(e) => format!("Could not delete: {e}"),
            },
            ResetRecords => {
                self.records = Records::default();
                let _ = save_json(RECORDS_FILE, &self.records);
                "Records reset.".into()
            }
            NewGame => {
                self.new_game();
                self.link.pause = false;
                "New game started (game unpaused).".into()
            }
            EndBattle(spare) => {
                if let Scene::Battle(b) = &mut self.scene {
                    b.force_end(&self.data, spare);
                }
                self.link.pause = false;
                "Battle resolved - press Z in the game.".into()
            }
            FullHeal => {
                self.run.hp = self.run.max_hp(&self.data);
                "Healed.".into()
            }
        };
        self.link.status = status;
    }

    fn snapshot(&mut self) -> link::Snapshot {
        let data = if self.link.send_data {
            self.link.send_data = false;
            Some(self.data.clone())
        } else {
            None
        };
        let battle = match &self.scene {
            Scene::Battle(b) => Some(link::BattleInfo { enemy: b.enemy, hp: b.hp, mercy: b.mercy }),
            _ => None,
        };
        let scene = match &self.scene {
            Scene::Title => "Title screen".to_string(),
            Scene::World => format!("Exploring {}", self.room().map_or("?", |r| r.name.as_str())),
            Scene::Battle(_) => "In battle".to_string(),
            Scene::GameOver => "Game over".to_string(),
            Scene::Ending => "Ending".to_string(),
            Scene::Abyss(..) => "The abyss (secret)".to_string(),
            Scene::Descent(..) => "Falling into the Underworld".to_string(),
        };
        let presence = if self.data.discord_app_id.trim().is_empty() {
            "off (no app ID)"
        } else if self.presence.connected {
            "connected"
        } else {
            "waiting for Discord..."
        };
        link::Snapshot {
            data,
            run: self.run.clone(),
            cheats: self.cheats.clone(),
            battle,
            scene,
            presence: presence.into(),
            status: self.link.status.clone(),
            paused: self.link.pause,
            max_hp: self.run.max_hp(&self.data),
            lv: self.run.lv(&self.data),
        }
    }
}

/// True randomness for the abyss key: 1 in 1,000,000.
fn one_in_a_million() -> bool {
    use std::hash::{BuildHasher, Hasher};
    let mut h = std::collections::hash_map::RandomState::new().build_hasher();
    h.write_u128(std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(0, |d| d.as_nanos()));
    h.finish() % 1_000_000 == 0
}

/// Old-TV scanlines and a soft dark edge (a setting).
fn draw_crt() {
    for y in (0..600).step_by(3) {
        draw_rectangle(0.0, y as f32, 800.0, 1.0, Color::new(0.0, 0.0, 0.0, 0.22));
    }
    for k in 0..12 {
        let a = 0.035 * (12 - k) as f32 / 12.0;
        let i = k as f32 * 4.0;
        draw_rectangle_lines(i, i, 800.0 - 2.0 * i, 600.0 - 2.0 * i, 4.0, Color::new(0.0, 0.0, 0.0, a * 3.0));
    }
}

impl Game {
    /// The optional speedrun timer, with the time each area was reached.
    fn draw_timer(&self) {
        if !self.settings.timer || matches!(self.scene, Scene::Title) {
            return;
        }
        let t = self.run.play_time;
        let txt = format!("{}:{:02}:{:02}.{:02}", (t / 3600.0) as u32, (t / 60.0) as u32 % 60, t as u32 % 60, (t.fract() * 100.0) as u32);
        let w = measure_text(&txt, None, 24, 1.0).width;
        draw_rectangle(800.0 - w - 22.0, 2.0, w + 20.0, 28.0, Color::new(0.0, 0.0, 0.0, 0.6));
        draw_text(&txt, 800.0 - w - 12.0, 23.0, 24.0, Color::new(0.6, 1.0, 0.6, 1.0));
        if let Some((area, at)) = self.run.splits.last() {
            let s = format!("{area}  {}", fmt_time(*at));
            let w = measure_text(&s, None, 16, 1.0).width;
            draw_text(&s, 800.0 - w - 12.0, 44.0, 16.0, Color::new(0.6, 0.9, 0.6, 0.9));
        }
    }
}

// ------------------------------------------------------- the abyss (secret) ---

impl Game {
    fn update_abyss(&mut self, dt: f32) {
        let Scene::Abyss(t, stage) = &mut self.scene else { return };
        *t += dt;
        match *stage {
            // pure black, then the figure fades in and speaks
            0 => {
                if *t > 4.0 {
                    *stage = 1;
                    self.dialogue = Some(Dialogue::scene(story::ABYSS_INTRO.iter().map(|s| s.to_string()).collect()));
                }
            }
            1 => {
                let done = self.dialogue.as_mut().is_none_or(|d| d.update(dt, self.data.battle.text_speed));
                if done {
                    self.dialogue = None;
                    if let Scene::Abyss(t, stage) = &mut self.scene {
                        *t = 0.0;
                        *stage = 2;
                    }
                    audio::sfx(audio::Sfx::Encounter);
                }
            }
            // ENDLESS ABYSS: lend the player Marrow's power, then fight
            _ => {
                if *t > 3.2 {
                    let idx = story::abyss_index(&mut self.data);
                    self.begin_watched_fight(idx, None, false);
                    self.fade = 1.0;
                }
            }
        }
    }

    /// Master mode's cheats: can't be hurt, every hit wins, walk through walls.
    fn apply_master_cheats(&mut self) {
        self.cheats.god = true;
        self.cheats.one_hit = true;
        self.cheats.noclip = true;
    }

    fn in_abyss_fight(&self) -> bool {
        matches!(&self.scene, Scene::Battle(b) if self.data.enemies.get(b.enemy).is_some_and(|e| e.abyss))
    }

    fn in_abyss(&self) -> bool {
        matches!(self.scene, Scene::Abyss(..)) || self.in_abyss_fight()
    }

    /// Starts a watched fight (Marrow, or the Demon King, who lends ten
    /// times as much). With `caught`, it starts over: the enemy, your stats
    /// and the cheats all go back to how they were at the start.
    fn begin_watched_fight(&mut self, idx: usize, source: Option<(usize, usize)>, caught: bool) {
        let demon = self.data.enemies.get(idx).is_some_and(|e| e.demon);
        // undo any edits to the enemy
        self.data.enemies[idx] = if demon { story::demon_king() } else { story::abyss_boss() };
        self.link.send_data = true;
        let (hp, atk) = if demon { (100_000.0, 1_000.0) } else { (10_000.0, 100.0) };
        self.cheats = Cheats::default();
        self.abyss_tamper = false;
        match &self.abyss_base {
            Some(base) if caught => {
                let time = self.run.play_time;
                self.run = base.clone();
                self.run.play_time = time;
            }
            _ => {
                let max = self.run.max_hp(&self.data);
                self.run.bonus_hp += hp - max;
                self.run.hp = hp;
                let cur = self.run.atk(&self.data);
                self.run.bonus_atk += atk - cur;
                self.abyss_base = Some(self.run.clone());
            }
        }
        self.start_battle(idx, source);
        if self.master {
            self.apply_master_cheats();
        }
        if caught {
            self.unlock("caught");
            audio::sfx(audio::Sfx::Deny);
            if let Scene::Battle(b) = &mut self.scene {
                b.caught(if demon {
                    "Abaddon's eyes burn straight through your little window.\n\"You think a window can save you from ME?\"\nThe fight begins again. Your power is reset."
                } else {
                    "Marrow's eye flares.\n\"I see the hand behind the curtain. Your little window changes nothing here.\"\nThe fight begins again. Your power is reset."
                });
            }
        }
    }

    /// Falling into the Underworld: the dialogue plays over rising embers,
    /// then you land in its first room (and the game saves there).
    fn update_descent(&mut self, dt: f32) {
        let Scene::Descent(t) = &mut self.scene else { return };
        *t += dt;
        let done = self.dialogue.as_mut().is_none_or(|d| d.update(dt, self.data.battle.text_speed));
        if done {
            self.dialogue = None;
            // older game data might not have the Underworld yet: bring it in
            if !self.data.rooms.iter().any(|r| r.underworld) {
                self.data.refresh_content();
                let _ = self.data.save();
                self.link.send_data = true;
            }
            let first = self.data.rooms.iter().position(|r| r.underworld).unwrap_or(0);
            self.spawn_in_room(first, 'P');
            self.scene = Scene::World;
            self.fade = 1.0;
            self.save_game();
        }
    }

    fn draw_descent(&self, t: f32) {
        clear_background(Color::from_hex(0x000000));
        let heat = (t / 6.0).min(1.0);
        draw_rectangle(0.0, 0.0, 800.0, 600.0, Color::new(0.35 * heat, 0.03 * heat, 0.0, 1.0));
        for i in 0..160 {
            let x = (i as f32 * 53.7) % 800.0;
            let y = 600.0 - ((i as f32 * 37.1 + t * (160.0 + (i % 7) as f32 * 40.0)) % 640.0);
            let c = if i % 3 == 0 { Color::new(1.0, 0.8, 0.2, 0.9) } else { Color::new(1.0, 0.3, 0.05, 0.8) };
            draw_rectangle(x, y, 2.0, 6.0, c);
        }
        draw_spark(vec2(400.0, 200.0 + (t * 2.0).sin() * 6.0), 10.0, Color::new(1.0, 0.95, 0.6, 1.0));
    }

    fn draw_abyss(&self, t: f32, stage: u8) {
        clear_background(Color::from_hex(0x000000));
        let fig = |alpha: f32| {
            if let Some(e) = self.data.enemies.iter().find(|e| e.abyss && !e.demon).cloned().or_else(|| Some(story::abyss_boss())) {
                crate::sprite::draw_enemy_mq(&e, vec2(400.0, 210.0), t, 1.3, false);
                // fade in by covering with black
                draw_rectangle(0.0, 0.0, 800.0, 600.0, Color::new(0.0, 0.0, 0.0, 1.0 - alpha));
            }
        };
        match stage {
            0 => fig(((t - 2.0) / 2.0).clamp(0.0, 1.0)),
            1 => fig(1.0),
            _ => {
                // the abyss opens: rings of violet pour outward
                for k in 0..14 {
                    let r = ((t * 260.0) - k as f32 * 55.0).max(0.0);
                    let a = (1.0 - r / 700.0).clamp(0.0, 1.0) * 0.6;
                    draw_circle_lines(400.0, 300.0, r, 3.0 + k as f32 * 0.3, Color::new(0.55, 0.2, 0.9, a));
                }
                fig(1.0);
                let a = ((t - 0.6) * 2.0).clamp(0.0, 1.0);
                let shake = if t < 2.4 { (t * 50.0).sin() * 3.0 } else { 0.0 };
                center_text("ENDLESS ABYSS", 430.0 + shake, 64, Color::new(0.8, 0.55, 1.0, a));
                center_text("Marrow opens his realm. You feel his power flow into you.", 480.0, 22, Color::new(0.9, 0.9, 1.0, a));
                center_text("HP 10000   ATK 100", 515.0, 24, Color::new(1.0, 0.9, 0.5, a));
                if t > 2.6 {
                    let w = ((t - 2.6) / 0.6).clamp(0.0, 1.0);
                    draw_rectangle(0.0, 0.0, 800.0, 600.0, Color::new(0.0, 0.0, 0.0, w));
                }
            }
        }
    }
}

// ------------------------------------------------- codes & admin password ---

impl Game {
    pub fn open_entry(&mut self, kind: EntryKind) {
        // drop keys typed before the box opened (like the I itself)
        while get_char_pressed().is_some() {}
        self.entry = Some((kind, String::new()));
        audio::sfx(audio::Sfx::Select);
    }

    fn open_admin(&mut self) {
        match self.link.open_window() {
            Ok(true) => self.toast("Opening the admin panel window..."),
            Ok(false) => self.toast("The admin panel is already open."),
            Err(e) => self.toast(format!("Couldn't open admin panel: {e}")),
        }
    }

    fn update_entry(&mut self) {
        let Some((kind, text)) = &mut self.entry else { return };
        let kind = *kind;
        let ctrl = is_key_down(KeyCode::LeftControl) || is_key_down(KeyCode::RightControl);
        let alt = is_key_down(KeyCode::LeftAlt) || is_key_down(KeyCode::RightAlt);
        while let Some(c) = get_char_pressed() {
            // Ctrl+letter is a shortcut, not typing (Ctrl+Alt is AltGr, which types symbols)
            let ok = !c.is_control() && !(ctrl && !alt);
            if ok && text.chars().count() < 100 {
                text.push(if kind == EntryKind::Code { c.to_ascii_uppercase() } else { c });
                audio::sfx(audio::Sfx::Blip);
            }
        }
        let shift = is_key_down(KeyCode::LeftShift) || is_key_down(KeyCode::RightShift);
        if is_key_pressed(KeyCode::Backspace) {
            if ctrl {
                text.clear();
            } else {
                text.pop();
            }
        }
        // Ctrl+V (or Shift+Insert) pastes from the clipboard
        if (ctrl && is_key_pressed(KeyCode::V)) || (shift && is_key_pressed(KeyCode::Insert)) {
            if let Some(clip) = macroquad::miniquad::window::clipboard_get() {
                for c in clip.trim().chars().filter(|c| !c.is_control()) {
                    if text.chars().count() >= 100 {
                        break;
                    }
                    text.push(if kind == EntryKind::Code { c.to_ascii_uppercase() } else { c });
                }
                audio::sfx(audio::Sfx::Select);
            }
        }
        if is_key_pressed(KeyCode::Escape) || pad::pressed(pad::P::B) {
            self.entry = None;
            audio::sfx(audio::Sfx::Back);
            return;
        }
        // on-screen keyboard: D-pad or stick (or arrow keys) to move, A types,
        // X deletes, Y pastes, Start uses the code
        let rows = KB_ROWS.len() + 1;
        let (mut r, mut c) = self.kb_sel;
        let width = |r: usize| if r < KB_ROWS.len() { KB_ROWS[r].len() } else { KB_KEYS.len() };
        let up = pad::pressed(pad::P::Up) || is_key_pressed(KeyCode::Up);
        let down = pad::pressed(pad::P::Down) || is_key_pressed(KeyCode::Down);
        let left = pad::pressed(pad::P::Left) || is_key_pressed(KeyCode::Left);
        let right = pad::pressed(pad::P::Right) || is_key_pressed(KeyCode::Right);
        if up || down || left || right {
            if up {
                r = (r + rows - 1) % rows;
            }
            if down {
                r = (r + 1) % rows;
            }
            if left {
                c = (c + width(r) - 1) % width(r);
            }
            if right {
                c = (c + 1) % width(r);
            }
            c = c.min(width(r) - 1);
            self.kb_sel = (r, c);
            audio::sfx(audio::Sfx::Move);
        }
        let mut submit = is_key_pressed(KeyCode::Enter) || is_key_pressed(KeyCode::KpEnter) || pad::pressed(pad::P::Start);
        let Some((_, text)) = &mut self.entry else { return };
        let paste = |text: &mut String| {
            if let Some(clip) = macroquad::miniquad::window::clipboard_get() {
                for c in clip.trim().chars().filter(|c| !c.is_control()) {
                    if text.chars().count() < 100 {
                        text.push(if kind == EntryKind::Code { c.to_ascii_uppercase() } else { c });
                    }
                }
            }
        };
        if pad::pressed(pad::P::X) {
            text.pop();
        }
        if pad::pressed(pad::P::Y) {
            paste(text);
        }
        if pad::pressed(pad::P::A) {
            let (r, c) = self.kb_sel;
            if r < KB_ROWS.len() {
                if let Some(ch) = KB_ROWS[r].chars().nth(c) {
                    if text.chars().count() < 100 {
                        text.push(ch);
                    }
                }
            } else {
                match c {
                    0 => {
                        text.pop();
                    }
                    1 => paste(text),
                    _ => submit = true,
                }
            }
            audio::sfx(audio::Sfx::Blip);
        }
        if !submit {
            return;
        }
        let typed = std::mem::take(text);
        self.entry = None;
        match kind {
            EntryKind::Password => {
                if security::check(&typed) {
                    self.admin_unlocked = true;
                    self.pw_fails = 0;
                    audio::sfx(audio::Sfx::Save);
                    self.open_admin();
                } else {
                    self.pw_fails += 1;
                    audio::sfx(audio::Sfx::Deny);
                    if self.pw_fails >= 5 {
                        self.pw_fails = 0;
                        self.pw_locked_until = self.time + 30.0;
                        self.toast("Wrong password. Locked for 30 seconds.");
                    } else {
                        self.toast("Wrong password.");
                    }
                }
            }
            EntryKind::Code => self.redeem(&typed),
        }
    }

    fn redeem(&mut self, typed: &str) {
        if codes::is_marrow_blind(typed) {
            self.marrow_blind = !self.marrow_blind;
            self.abyss_tamper = false;
            self.marrow_holding = false;
            if self.marrow_blind {
                self.unlock("blind");
                audio::sfx(audio::Sfx::Spare);
                self.toast("Marrow's eye clouds over. He can't see the admin panel or cheats.");
            } else {
                audio::sfx(audio::Sfx::Back);
                self.toast("Marrow's eye clears. He's watching again.");
            }
            return;
        }
        if codes::is_master_code(typed) {
            self.master = !self.master;
            if self.master {
                self.marrow_blind = true;
                self.admin_unlocked = true;
                self.abyss_tamper = false;
                self.marrow_holding = false;
                self.apply_master_cheats();
                audio::sfx(audio::Sfx::LevelUp);
                self.toast("MASTER MODE: every limit lifted.");
            } else {
                self.marrow_blind = false;
                self.cheats = Cheats::default();
                audio::sfx(audio::Sfx::Back);
                self.toast("Master mode off.");
            }
            return;
        }
        if codes::is_gate_code(typed) || codes::is_demon_code(typed) {
            // older game data might not have the Underworld yet: bring it in
            if !self.data.rooms.iter().any(|r| r.underworld) {
                self.data.refresh_content();
                let _ = self.data.save();
                self.link.send_data = true;
            }
            audio::sfx(audio::Sfx::Encounter);
            if codes::is_gate_code(typed) {
                let first = self.data.rooms.iter().position(|r| r.underworld).unwrap_or(0);
                self.toast("The floor splits open beneath you...");
                self.begin(Pending::Room(first, 'P'));
            } else if let Some(demon) = self.data.enemies.iter().position(|e| e.demon) {
                self.toast("The air turns to fire...");
                self.begin(Pending::Battle(demon, None));
            }
            return;
        }
        if codes::is_samiel_code(typed) {
            // older game data might not have Samiel yet: bring him in
            if !self.data.enemies.iter().any(|e| e.samiel) {
                self.data.refresh_content();
                let _ = self.data.save();
                self.link.send_data = true;
            }
            if let Some(i) = self.data.enemies.iter().position(|e| e.samiel) {
                audio::sfx(audio::Sfx::Encounter);
                self.toast("Somebody's keeping count...");
                self.begin(Pending::Battle(i, None));
            }
            return;
        }
        if codes::is_key_code(typed) {
            self.run.key_guaranteed = true;
            audio::sfx(audio::Sfx::Encounter);
            self.toast("Something stirs far below the abyss...");
            return;
        }
        if codes::is_secret(typed) {
            // the screen goes black, and something answers
            self.dialogue = None;
            self.close_menus();
            self.scene = Scene::Abyss(0.0, 0);
            return;
        }
        let Some(i) = codes::find(typed) else {
            audio::sfx(audio::Sfx::Deny);
            self.toast("Nothing happens. That isn't a code.");
            return;
        };
        let perk = codes::all()[i].perk;
        if !perk.repeatable() && !self.master {
            if self.run.codes_used.contains(&i) {
                audio::sfx(audio::Sfx::Deny);
                self.toast("You've already used that code this run.");
                return;
            }
            self.run.codes_used.push(i);
        }
        use codes::Perk;
        match perk {
            Perk::Win | Perk::Ending(_) => {
                audio::sfx(audio::Sfx::LevelUp);
                self.dialogue = None;
                self.close_menus();
                self.finish_run(if let Perk::Ending(e) = perk { Some(e) } else { None });
                return;
            }
            Perk::Warp(a) => {
                if a * 10 < self.data.rooms.len() {
                    self.begin(Pending::Travel(a * 10));
                }
                return;
            }
            Perk::Fight(n) => {
                match codes::boss_index(n, &self.data) {
                    Some(e) => self.begin(Pending::Battle(e, None)),
                    None => self.toast("That boss doesn't exist any more."),
                }
                return;
            }
            Perk::Cheat(c) => {
                let flag = match c {
                    0 => &mut self.cheats.god,
                    1 => &mut self.cheats.one_hit,
                    2 => &mut self.cheats.no_encounters,
                    3 => &mut self.cheats.noclip,
                    _ => &mut self.cheats.show_hitbox,
                };
                *flag = !*flag;
                let on = *flag;
                audio::sfx(if on { audio::Sfx::Spare } else { audio::Sfx::Back });
                let name = codes::CHEATS.get(c).copied().unwrap_or("cheat");
                self.toast(format!("{name}: {}", if on { "ON" } else { "OFF" }));
                return;
            }
            _ => {}
        }
        codes::apply(perk, &mut self.run, &self.data);
        audio::sfx(audio::Sfx::Spare);
        let what = codes::describe(perk, &self.data);
        self.dialogue = Some(Dialogue::new("", vec![format!("The code glows... {what}!")]));
    }

    fn draw_entry(&self) {
        let Some((kind, text)) = &self.entry else { return };
        draw_rectangle(0.0, 0.0, 800.0, 600.0, Color::new(0.0, 0.0, 0.0, 0.6));
        let r = Rect::new(150.0, 100.0, 500.0, 190.0);
        draw_box(r);
        // the on-screen keyboard, for controllers
        let kb = Rect::new(150.0, 305.0, 500.0, 230.0);
        draw_box(kb);
        for (ri, row) in KB_ROWS.iter().enumerate() {
            for (ci, ch) in row.chars().enumerate() {
                let x = kb.x + 30.0 + ci as f32 * 45.0;
                let y = kb.y + 38.0 + ri as f32 * 32.0;
                let sel = self.kb_sel == (ri, ci);
                if sel {
                    draw_rectangle(x - 9.0, y - 22.0, 34.0, 30.0, Color::new(0.3, 0.3, 0.6, 1.0));
                }
                let label = if ch == ' ' { "spc".to_string() } else { ch.to_string() };
                draw_text(&label, x, y, 26.0, if sel { YELLOW } else { WHITE });
            }
        }
        for (ci, k) in KB_KEYS.iter().enumerate() {
            let x = kb.x + 40.0 + ci as f32 * 150.0;
            let y = kb.y + 38.0 + KB_ROWS.len() as f32 * 32.0 + 8.0;
            let sel = self.kb_sel == (KB_ROWS.len(), ci);
            if sel {
                draw_rectangle(x - 10.0, y - 22.0, 110.0, 30.0, Color::new(0.3, 0.3, 0.6, 1.0));
            }
            draw_text(k, x, y, 24.0, if sel { YELLOW } else { SKYBLUE });
        }
        draw_text("Controller: A type   X delete   Y paste   Start use   B cancel", kb.x + 16.0, kb.y + kb.h - 8.0, 16.0, GRAY);
        let (title, hint) = match kind {
            EntryKind::Code => ("ENTER A SECRET CODE", "Ctrl+V to paste   Enter to use   Esc/B to cancel"),
            EntryKind::Password => ("ADMIN PASSWORD", "Ctrl+V to paste   Enter to unlock   Esc/B to cancel"),
        };
        center_text(title, r.y + 42.0, 30, YELLOW);
        let shown = match kind {
            EntryKind::Code => text.clone(),
            EntryKind::Password => "*".repeat(text.chars().count()),
        };
        let field = Rect::new(r.x + 40.0, r.y + 70.0, r.w - 80.0, 50.0);
        draw_rectangle(field.x, field.y, field.w, field.h, Color::new(0.08, 0.08, 0.14, 1.0));
        draw_rectangle_lines(field.x, field.y, field.w, field.h, 2.0, GRAY);
        let caret = if (self.time * 2.0) as i32 % 2 == 0 { "_" } else { " " };
        // long entries shrink, then scroll so the end stays visible
        let mut line = format!("{shown}{caret}");
        let mut size = 30u16;
        while size > 14 && measure_text(&line, None, size, 1.0).width > field.w - 20.0 {
            size -= 2;
        }
        while line.chars().count() > 1 && measure_text(&line, None, size, 1.0).width > field.w - 20.0 {
            line.remove(0);
        }
        center_text(&line, field.y + 25.0 + size as f32 * 0.35, size, WHITE);
        center_text(hint, r.y + r.h - 24.0, 18, GRAY);
    }
}

/// When installed (not run from the project folder), keep saves and settings
/// in the player's own data folder, since the install folder isn't writable.
fn use_user_data_dir() {
    // STARLIT_HOME=<folder> keeps a run's saves and records separate (testing).
    if let Ok(home) = std::env::var("STARLIT_HOME") {
        if std::fs::create_dir_all(&home).is_ok() {
            let _ = std::env::set_current_dir(&home);
        }
        return;
    }
    if Path::new("Cargo.toml").exists() {
        return;
    }
    if let Some(dir) = user_data_dir() {
        if std::fs::create_dir_all(&dir).is_ok() {
            let _ = std::env::set_current_dir(&dir);
        }
    }
}

/// Where an installed copy keeps saves and settings on each system:
/// Windows %APPDATA%\StarlitHollow, Mac ~/Library/Application Support/StarlitHollow,
/// Linux $XDG_DATA_HOME/StarlitHollow (usually ~/.local/share/StarlitHollow).
fn user_data_dir() -> Option<std::path::PathBuf> {
    let var = |k: &str| std::env::var(k).ok().filter(|v| !v.is_empty()).map(std::path::PathBuf::from);
    let base = if cfg!(windows) {
        var("APPDATA")?
    } else if cfg!(target_os = "macos") {
        var("HOME")?.join("Library").join("Application Support")
    } else {
        var("XDG_DATA_HOME").or_else(|| var("HOME").map(|h| h.join(".local").join("share")))?
    };
    Some(base.join("StarlitHollow"))
}

/// Launched from a shortcut, Windows gives the game its own console window.
/// Close it (but keep it when started from a terminal, which shares it).
#[cfg(windows)]
fn hide_own_console() {
    use std::ffi::c_void;
    unsafe extern "system" {
        fn GetConsoleProcessList(list: *mut u32, count: u32) -> u32;
        fn GetConsoleWindow() -> *mut c_void;
        fn FreeConsole() -> i32;
    }
    #[link(name = "user32")]
    unsafe extern "system" {
        fn ShowWindow(hwnd: *mut c_void, cmd: i32) -> i32;
    }
    let mut ids = [0u32; 4];
    // SAFETY: plain Win32 calls with a valid buffer and its length.
    unsafe {
        if GetConsoleProcessList(ids.as_mut_ptr(), ids.len() as u32) == 1 {
            let w = GetConsoleWindow();
            if !w.is_null() {
                ShowWindow(w, 0);
            }
            FreeConsole();
        }
    }
}

fn main() {
    use_user_data_dir();
    // The admin panel is this same program started in a second window.
    let args: Vec<String> = std::env::args().collect();
    // Prints the hash of a password read from stdin (for setting the default).
    if args.iter().any(|a| a == "--hash-password") {
        let mut s = String::new();
        let _ = std::io::stdin().read_line(&mut s);
        println!("{}", security::hash(s.trim_end_matches(['\r', '\n'])));
        return;
    }
    if let Some(i) = args.iter().position(|a| a == "--admin") {
        let port = args.get(i + 1).and_then(|s| s.parse().ok()).unwrap_or(0);
        let token = args.get(i + 2).cloned().unwrap_or_default();
        admin::run(port, token);
        return;
    }
    // Swap the built-in world into data/game.json, keeping other settings.
    if args.iter().any(|a| a == "--refresh-content") {
        let (mut d, err) = GameData::load_or_create();
        if let Some(e) = err {
            eprintln!("{e}");
            return;
        }
        d.refresh_content();
        match d.save() {
            Ok(()) => println!("Wrote {} rooms and {} enemies to {GAME_FILE}", d.rooms.len(), d.enemies.len()),
            Err(e) => eprintln!("Save failed: {e}"),
        }
        return;
    }
    #[cfg(windows)]
    hide_own_console();
    macroquad::Window::from_config(conf(), game_main());
}

async fn game_main() {
    audio::init();
    let mut g = Game::new();
    // `cargo run -- --battle 2` jumps straight into a fight with enemy #2.
    let args: Vec<String> = std::env::args().collect();
    if let Some(i) = args.iter().position(|a| a == "--battle") {
        let n = args.get(i + 1).and_then(|s| s.parse().ok()).unwrap_or(0);
        g.new_game();
        g.start_battle(n, None);
    }
    // `--abyss` jumps to the secret code's black-screen scene. Development
    // builds only, so released copies still need the real code.
    // `--test-key-drop` starts Marrow's fight with the key guaranteed and
    // one-hit kills on (development builds only), to test the Underworld path.
    #[cfg(debug_assertions)]
    if args.iter().any(|a| a == "--test-key-drop") {
        g.new_game();
        g.dialogue = None;
        g.run.key_guaranteed = true;
        g.marrow_blind = true;
        let idx = story::abyss_index(&mut g.data);
        g.begin_watched_fight(idx, None, false);
        g.cheats.one_hit = true;
    }
    // `--samiel` starts Samiel's fight at LV 20 (development builds only).
    #[cfg(debug_assertions)]
    if args.iter().any(|a| a == "--samiel") {
        g.new_game();
        g.dialogue = None;
        codes::apply(codes::Perk::MaxLevel, &mut g.run, &g.data);
        if let Some(i) = g.data.enemies.iter().position(|e| e.samiel) {
            g.start_battle(i, None);
        }
        // `--god` too: watch the whole fight without dying
        g.cheats.god = args.iter().any(|a| a == "--god");
        // `--samiel-turn N` skips ahead to his N-th attack
        if let Some(n) = args.iter().position(|a| a == "--samiel-turn").and_then(|i| args.get(i + 1)).and_then(|s| s.parse().ok()) {
            if let Scene::Battle(b) = &mut g.scene {
                b.skip_to_turn(n);
            }
        }
    }
    #[cfg(debug_assertions)]
    if args.iter().any(|a| a == "--abyss") {
        g.new_game();
        g.dialogue = None;
        g.scene = Scene::Abyss(0.0, 0);
    }
    // `--export-map <folder>` renders every room to a PNG (2x) and writes the
    // built-in world as JSON, then quits (development builds only).
    #[cfg(debug_assertions)]
    if let Some(i) = args.iter().position(|a| a == "--export-map") {
        let dir = args.get(i + 1).cloned().unwrap_or_else(|| "map-export".into());
        export_map(&mut g, &dir).await;
        return;
    }
    // `--autoplay spare|fight [--turbo N]`: the bot plays the whole game.
    let mut bot = args.iter().position(|a| a == "--autoplay").map(|i| {
        let mode = if args.get(i + 1).is_some_and(|m| m == "fight") { bot::Mode::Fight } else { bot::Mode::Spare };
        bot::Bot::new(mode)
    });
    let turbo: usize = args
        .iter()
        .position(|a| a == "--turbo")
        .and_then(|i| args.get(i + 1))
        .and_then(|s| s.parse().ok())
        .unwrap_or(if bot.is_some() { 10 } else { 1 })
        .clamp(1, 200);
    // Everything is drawn into a fixed 800x600 canvas, then scaled to fit
    // the window (any size, or fullscreen) with black bars if needed.
    let canvas = render_target(800, 600);
    canvas.texture.set_filter(FilterMode::Linear);
    let mut cam = Camera2D::from_display_rect(Rect::new(0.0, 0.0, 800.0, 600.0));
    cam.render_target = Some(canvas.clone());
    let s = g.settings.clone();
    if s.fullscreen {
        set_fullscreen(true);
    } else if (s.scale - 1.0).abs() > 0.01 {
        request_new_screen_size(800.0 * s.scale, 600.0 * s.scale);
    }
    loop {
        let dt = get_frame_time().min(1.0 / 20.0);
        pad::update();
        if is_key_pressed(KeyCode::F1) && g.entry.is_none() {
            if g.admin_unlocked {
                g.open_admin();
            } else if g.time < g.pw_locked_until {
                g.toast(format!("Too many wrong passwords. Wait {:.0}s.", g.pw_locked_until - g.time));
            } else {
                g.open_entry(EntryKind::Password);
            }
        }
        for msg in g.link.poll() {
            g.handle_admin(msg);
        }
        // Marrow sees the admin panel even while it has the game paused.
        if g.link.connected() && g.in_abyss() && !g.marrow_blind {
            g.abyss_tamper = true;
        }
        if let Some(b) = &mut bot {
            // fixed steps so turbo runs behave exactly like normal speed
            let step = 1.0 / 60.0;
            for _ in 0..turbo {
                let input = b.step(&g, step);
                pad::set_bot(Some(input));
                g.update(step);
                if b.done.is_some() {
                    break;
                }
            }
            pad::set_bot(None);
            if let Some(ok) = b.done {
                bot::log(if ok { "RESULT: finished the game" } else { "RESULT: did not finish" });
                break;
            }
        } else if g.settings_ui.is_some() {
            g.update_settings();
        } else if g.entry.is_some() {
            g.time += dt;
            g.update_entry();
        } else if !g.link.paused() {
            if is_key_pressed(KeyCode::Escape) && matches!(g.scene, Scene::World) && g.dialogue.is_none() {
                g.open_settings();
            } else {
                g.update(dt);
            }
        }
        if is_key_pressed(KeyCode::F11) {
            let mut s = g.settings.clone();
            s.fullscreen = !s.fullscreen;
            g.apply_settings(&s);
        }
        set_camera(&cam);
        g.draw();
        g.draw_timer();
        g.draw_entry();
        g.draw_settings();
        if g.link.paused() {
            draw_rectangle(0.0, 0.0, 800.0, 600.0, Color::new(0.0, 0.0, 0.0, 0.3));
            draw_rectangle(0.0, 0.0, 800.0, 30.0, Color::new(0.1, 0.08, 0.0, 0.95));
            center_text("PAUSED by admin panel - untick \"Pause game\" there to play live", 21.0, 20, YELLOW);
        }
        g.draw_toast(dt);
        if g.settings.crt {
            draw_crt();
        }
        // scale the canvas into the window
        set_default_camera();
        clear_background(BLACK);
        let (sw, sh) = (screen_width(), screen_height());
        let k = (sw / 800.0).min(sh / 600.0);
        let (w, h) = (800.0 * k, 600.0 * k);
        draw_texture_ex(
            &canvas.texture,
            (sw - w) / 2.0,
            (sh - h) / 2.0,
            WHITE,
            DrawTextureParams { dest_size: Some(vec2(w, h)), flip_y: true, ..Default::default() },
        );
        if g.link.due(get_time()) {
            let snap = g.snapshot();
            g.link.send(&snap);
        }
        g.update_presence();
        audio::music(g.music_track());
        if bot.is_some() {
            audio::update(0.0, 0.0);
        } else {
            audio::update(g.data.audio.music_volume * g.settings.music, g.data.audio.sfx_volume * g.settings.sfx);
        }
        if g.quit {
            break;
        }
        next_frame().await;
    }
}

/// Renders every room of the built-in world, without the player, HUD or
/// banners, at twice the game's resolution. See `--export-map`.
#[cfg(debug_assertions)]
async fn export_map(g: &mut Game, dir: &str) {
    let rooms_dir = format!("{dir}/rooms");
    let _ = std::fs::create_dir_all(&rooms_dir);
    g.data = GameData::default();
    g.new_game();
    g.dialogue = None;
    if let Ok(json) = serde_json::to_string_pretty(&g.data) {
        let _ = std::fs::write(format!("{dir}/world_data.json"), json);
    }
    const SCALE: f32 = 2.0;
    g.export_origin = Some(Vec2::ZERO);
    for i in 0..g.data.rooms.len() {
        let (w, h) = (g.data.rooms[i].width() as f32 * world::TILE, g.data.rooms[i].height() as f32 * world::TILE);
        let rt = render_target((w * SCALE) as u32, (h * SCALE) as u32);
        rt.texture.set_filter(FilterMode::Linear);
        let mut cam = Camera2D::from_display_rect(Rect::new(0.0, 0.0, w, h));
        cam.render_target = Some(rt.clone());
        g.spawn_in_room(i, 'P');
        g.banner = None;
        // the player (and the light and Mote that follow them) off the picture
        g.run.x = -10_000.0;
        g.run.y = -10_000.0;
        g.time = 1.0;
        set_camera(&cam);
        clear_background(BLACK);
        g.draw_world();
        set_default_camera();
        clear_background(BLACK);
        draw_text(&format!("Exporting room {} of {}", i + 1, g.data.rooms.len()), 20.0, 40.0, 30.0, WHITE);
        next_frame().await;
        rt.texture.get_texture_data().export_png(&format!("{rooms_dir}/room_{i:03}.png"));
    }
    g.export_origin = None;
}
