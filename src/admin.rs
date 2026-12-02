//! The admin panel: a separate dark-mode window (egui) that edits the running
//! game over the local link in `link.rs`. Opened from the game with F1.

use crate::data::*;
use crate::link::{BattleInfo, GameEvent, Req, Snapshot, ToGame};
use eframe::egui::{self, Color32, ComboBox, RichText, ScrollArea, Slider, TextEdit};
use std::io::{BufRead, BufReader, Write};
use std::net::TcpStream;
use std::ops::RangeInclusive;
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

#[derive(Clone, Copy, PartialEq)]
enum Tab {
    Live,
    Player,
    Enemies,
    Items,
    World,
    Battle,
    Story,
    Codes,
    Patterns,
    Quests,
    File,
}

const TABS: [(Tab, &str); 11] = [
    (Tab::Live, "Live"),
    (Tab::Player, "Player"),
    (Tab::Enemies, "Enemies"),
    (Tab::Items, "Items"),
    (Tab::World, "World"),
    (Tab::Battle, "Battle"),
    (Tab::Story, "Story"),
    (Tab::Codes, "Codes"),
    (Tab::Patterns, "Patterns"),
    (Tab::Quests, "Quests"),
    (Tab::File, "File"),
];

const ACCENT: Color32 = Color32::from_rgb(255, 205, 90);

pub fn run(port: u16, token: String) {
    let stream = match TcpStream::connect(("127.0.0.1", port)) {
        Ok(s) => s,
        Err(e) => {
            eprintln!("Admin panel: couldn't reach the game on port {port}: {e}");
            return;
        }
    };
    let _ = stream.set_nodelay(true);
    let latest: Arc<Mutex<Option<Snapshot>>> = Arc::default();
    let ctx_slot: Arc<Mutex<Option<egui::Context>>> = Arc::default();

    {
        let read_half = stream.try_clone().expect("socket clone");
        let latest = latest.clone();
        let ctx_slot = ctx_slot.clone();
        std::thread::spawn(move || {
            for line in BufReader::new(read_half).lines() {
                let Ok(line) = line else { break };
                let Ok(mut snap) = serde_json::from_str::<Snapshot>(&line) else { continue };
                let mut slot = latest.lock().unwrap();
                // Keep unread game data if this newer snapshot doesn't carry any.
                if snap.data.is_none() {
                    if let Some(prev) = slot.take() {
                        snap.data = prev.data;
                    }
                }
                *slot = Some(snap);
                drop(slot);
                if let Some(c) = ctx_slot.lock().unwrap().as_ref() {
                    c.request_repaint();
                }
            }
            // The game closed, so the panel closes too.
            std::process::exit(0);
        });
    }

    let mut app = AdminApp {
        writer: stream,
        latest,
        data: None,
        run: RunState::default(),
        cheats: Cheats::default(),
        battle: None,
        snap_meta: Snapshot::default(),
        pause: true,
        // STARLIT_ADMIN_TAB=enemies (etc.) opens on another tab.
        tab: std::env::var("STARLIT_ADMIN_TAB")
            .ok()
            .and_then(|t| TABS.iter().find(|(_, n)| n.eq_ignore_ascii_case(&t)).map(|(t, _)| *t))
            .unwrap_or(Tab::Live),
        zoom: 1.6,
        enemy_sel: 0,
        room_sel: 0,
        give_sel: 0,
        fight_sel: 0,
        tele_sel: 0,
        tool: 0,
        enc_enemy: 0,
        text_map: false,
        pw_new: String::new(),
        pw_again: String::new(),
        code_filter: String::new(),
        code_cat: "All",
        code_page: 0,
        ev_lines: "[Mote] Did you hear that?\n[Mote] ...Something's coming.".into(),
        ev_toast: "Hello from the admin panel!".into(),
        ev_enemy: 0,
        ev_music: 0,
        pat_sel: 0,
        assign_enemy: 0,
        pv: vec![],
        pv_t: 0.0,
        pv_timers: vec![],
        pv_last: 0.0,
        quest_sel: 0,
        mod_name: "my-mod".into(),
        mod_status: String::new(),
        edit_run: None,
        edit_cheats: None,
        edit_battle: None,
        edit_pause: None,
    };
    app.send(&ToGame::Hello(token));

    let options = eframe::NativeOptions {
        viewport: egui::ViewportBuilder::default()
            .with_title(format!("Starlit Hollow - Admin Panel {}", crate::discord::BETA_TAG))
            .with_inner_size([760.0, 860.0])
            .with_min_inner_size([420.0, 400.0]),
        ..Default::default()
    };
    let _ = eframe::run_native(
        "starlit-hollow-admin",
        options,
        Box::new(move |cc| {
            cc.egui_ctx.set_theme(egui::Theme::Dark);
            cc.egui_ctx.set_zoom_factor(app.zoom);
            *ctx_slot.lock().unwrap() = Some(cc.egui_ctx.clone());
            Ok(Box::new(app))
        }),
    );
}

struct AdminApp {
    writer: TcpStream,
    latest: Arc<Mutex<Option<Snapshot>>>,
    data: Option<GameData>,
    run: RunState,
    cheats: Cheats,
    battle: Option<BattleInfo>,
    snap_meta: Snapshot,
    pause: bool,
    tab: Tab,
    zoom: f32,
    enemy_sel: usize,
    room_sel: usize,
    give_sel: usize,
    fight_sel: usize,
    tele_sel: usize,
    /// room painter: index into PAINT_TOOLS
    tool: usize,
    enc_enemy: usize,
    text_map: bool,
    pw_new: String,
    pw_again: String,
    code_filter: String,
    code_cat: &'static str,
    code_page: usize,
    ev_lines: String,
    ev_toast: String,
    ev_enemy: usize,
    ev_music: usize,
    pat_sel: usize,
    assign_enemy: usize,
    /// pattern preview: bullets (pos, vel, size, round), clock, emitter timers, last frame time
    pv: Vec<(egui::Vec2, egui::Vec2, egui::Vec2, bool)>,
    pv_t: f32,
    pv_timers: Vec<f32>,
    pv_last: f64,
    quest_sel: usize,
    mod_name: String,
    mod_status: String,
    // After a local edit, ignore the game's copy briefly so in-flight
    // snapshots don't snap a slider back.
    edit_run: Option<Instant>,
    edit_cheats: Option<Instant>,
    edit_battle: Option<Instant>,
    edit_pause: Option<Instant>,
}

fn settled(t: Option<Instant>) -> bool {
    t.is_none_or(|t| t.elapsed() > Duration::from_millis(600))
}

impl AdminApp {
    fn send(&mut self, msg: &ToGame) {
        if let Ok(mut s) = serde_json::to_string(msg) {
            s.push('\n');
            let _ = self.writer.write_all(s.as_bytes());
        }
    }

    fn pull(&mut self) {
        let Some(mut s) = self.latest.lock().unwrap().take() else { return };
        if let Some(d) = s.data.take() {
            self.data = Some(d);
        }
        if settled(self.edit_run) {
            self.run = s.run.clone();
        }
        if settled(self.edit_cheats) {
            self.cheats = s.cheats.clone();
        }
        if settled(self.edit_battle) {
            self.battle = s.battle;
        }
        if settled(self.edit_pause) {
            self.pause = s.paused;
        }
        self.snap_meta = s;
    }
}

impl eframe::App for AdminApp {
    fn ui(&mut self, ui: &mut egui::Ui, _frame: &mut eframe::Frame) {
        self.pull();
        let Some(mut data) = self.data.clone() else {
            egui::CentralPanel::default().show(ui, |ui| {
                ui.heading("Connecting to the game...");
            });
            return;
        };
        let run_before = self.run.clone();
        let cheats_before = self.cheats.clone();
        let battle_before = self.battle;
        let pause_before = self.pause;
        let zoom_before = self.zoom;
        let mut reqs: Vec<Req> = Vec::new();

        egui::Panel::top("header").show(ui, |ui| {
            ui.add_space(4.0);
            ui.horizontal(|ui| {
                ui.label(RichText::new("ADMIN PANEL").strong().color(ACCENT));
                ui.label(RichText::new(crate::discord::BETA_TAG).color(Color32::from_rgb(255, 150, 60)));
                ui.separator();
                ui.label(&self.snap_meta.scene);
            });
            ui.horizontal_wrapped(|ui| {
                ui.checkbox(&mut self.pause, "Pause game");
                ui.separator();
                ui.add(Slider::new(&mut self.zoom, 0.8..=3.0).text("Text size"));
            });
            ui.add_space(2.0);
            ui.horizontal_wrapped(|ui| {
                for (t, name) in TABS {
                    ui.selectable_value(&mut self.tab, t, RichText::new(name).strong());
                }
            });
            ui.add_space(4.0);
        });

        egui::Panel::bottom("status").show(ui, |ui| {
            ui.add_space(2.0);
            let s = if self.snap_meta.status.is_empty() { "Ready." } else { self.snap_meta.status.as_str() };
            ui.label(RichText::new(s).color(ACCENT));
            ui.add_space(2.0);
        });

        egui::CentralPanel::default().show(ui, |ui| {
            ScrollArea::vertical().auto_shrink([false, false]).show(ui, |ui| match self.tab {
                Tab::Live => self.live_tab(ui, &data, &mut reqs),
                Tab::Player => player_tab(ui, &mut data),
                Tab::Enemies => self.enemies_tab(ui, &mut data),
                Tab::Items => items_tab(ui, &mut data),
                Tab::World => self.world_tab(ui, &mut data),
                Tab::Battle => battle_tab(ui, &mut data),
                Tab::Story => story_tab(ui, &mut data),
                Tab::Codes => self.codes_tab(ui, &data),
                Tab::Patterns => self.patterns_tab(ui, &mut data, &mut reqs),
                Tab::Quests => self.quests_tab(ui, &mut data),
                Tab::File => self.file_tab(ui, &mut data, &mut reqs),
            });
        });

        if self.zoom != zoom_before {
            ui.ctx().set_zoom_factor(self.zoom);
        }
        if self.data.as_ref() != Some(&data) {
            self.send(&ToGame::Data(data.clone()));
            self.data = Some(data);
        }
        if self.run != run_before {
            self.send(&ToGame::Run(self.run.clone()));
            self.edit_run = Some(Instant::now());
        }
        if self.cheats != cheats_before {
            self.send(&ToGame::Cheats(self.cheats.clone()));
            self.edit_cheats = Some(Instant::now());
        }
        if self.battle != battle_before {
            if let Some(b) = self.battle {
                self.send(&ToGame::Battle(b));
            }
            self.edit_battle = Some(Instant::now());
        }
        if self.pause != pause_before {
            self.send(&ToGame::Pause(self.pause));
            self.edit_pause = Some(Instant::now());
        }
        for r in reqs {
            if matches!(r, Req::StartBattle(_) | Req::NewGame | Req::EndBattle(_)) {
                self.pause = false;
                self.edit_pause = Some(Instant::now());
            }
            self.send(&ToGame::Req(r));
        }
    }
}

// ------------------------------------------------------------- helpers ---

fn section(ui: &mut egui::Ui, title: &str) {
    ui.add_space(10.0);
    ui.label(RichText::new(title).heading().color(ACCENT));
    ui.separator();
}

fn num(ui: &mut egui::Ui, label: &str, v: &mut f32, range: RangeInclusive<f32>) {
    ui.add(Slider::new(v, range).text(label).clamping(egui::SliderClamping::Never));
}

fn int(ui: &mut egui::Ui, label: &str, v: &mut i32, range: RangeInclusive<i32>) {
    ui.add(Slider::new(v, range).text(label));
}

fn text(ui: &mut egui::Ui, label: &str, s: &mut String) {
    ui.horizontal(|ui| {
        ui.label(label);
        ui.add(TextEdit::singleline(s).desired_width(f32::INFINITY));
    });
}

fn long_text(ui: &mut egui::Ui, label: &str, s: &mut String) {
    ui.label(label);
    ui.add(TextEdit::multiline(s).desired_rows(2).desired_width(f32::INFINITY));
}

fn combo(ui: &mut egui::Ui, id: impl std::hash::Hash + std::fmt::Debug, label: &str, opts: &[String], sel: &mut usize) {
    ui.horizontal(|ui| {
        ui.label(label);
        if opts.is_empty() {
            ui.label("(none)");
            return;
        }
        *sel = (*sel).min(opts.len() - 1);
        ComboBox::from_id_salt(id).selected_text(opts[*sel].clone()).width(220.0).show_ui(ui, |ui| {
            for (i, o) in opts.iter().enumerate() {
                ui.selectable_value(sel, i, o);
            }
        });
    });
}

fn color(ui: &mut egui::Ui, label: &str, c: &mut [f32; 3]) {
    ui.horizontal(|ui| {
        ui.label(label);
        ui.color_edit_button_rgb(c);
    });
}

/// A combo box for an optional index, with "(none)" first.
fn opt_combo(ui: &mut egui::Ui, id: impl std::hash::Hash + std::fmt::Debug, label: &str, opts: &[String], v: &mut Option<usize>) {
    let mut all = vec!["(none)".to_string()];
    all.extend(opts.iter().cloned());
    let mut sel = v.map_or(0, |i| (i + 1).min(all.len() - 1));
    combo(ui, id, label, &all, &mut sel);
    *v = sel.checked_sub(1);
}

fn names<T>(v: &[T], f: impl Fn(&T) -> &str) -> Vec<String> {
    v.iter().enumerate().map(|(i, x)| format!("{i}: {}", f(x))).collect()
}

/// Draws an editable list of strings with remove buttons and an add button.
fn string_list(ui: &mut egui::Ui, id: &str, list: &mut Vec<String>, add_label: &str) {
    let mut remove = None;
    for (i, l) in list.iter_mut().enumerate() {
        ui.horizontal(|ui| {
            if ui.button("✖").on_hover_text("Remove").clicked() {
                remove = Some(i);
            }
            ui.add(TextEdit::singleline(l).id_salt((id, i)).desired_width(f32::INFINITY));
        });
    }
    if let Some(i) = remove {
        list.remove(i);
    }
    if ui.button(add_label).clicked() {
        list.push("...".into());
    }
}

// ---------------------------------------------------------------- tabs ---

impl AdminApp {
    fn live_tab(&mut self, ui: &mut egui::Ui, data: &GameData, reqs: &mut Vec<Req>) {
        let m = &self.snap_meta;
        section(ui, "Current run");
        ui.label(format!(
            "Room {}   LV {}   time {}   spared {}   defeated {}",
            self.run.room,
            m.lv,
            crate::fmt_time(self.run.play_time),
            self.run.spared,
            self.run.killed
        ));
        num(ui, "HP", &mut self.run.hp, 0.0..=m.max_hp.max(1.0));
        num(ui, "XP", &mut self.run.xp, 0.0..=3000.0);
        num(ui, "Gold", &mut self.run.gold, 0.0..=9999.0);
        if ui.button("Full heal").clicked() {
            reqs.push(Req::FullHeal);
        }
        let mut shards = self.run.shards as i32;
        int(ui, "Star Shards", &mut shards, 0..=9);
        self.run.shards = shards.max(0) as u32;
        ui.checkbox(&mut self.run.mote_left, "Mote has left");
        let gear = |kind: usize| {
            let mut v = vec![(None, "(none)".to_string())];
            v.extend(data.items.iter().enumerate().filter(|(_, it)| it.kind == kind).map(|(i, it)| (Some(i), format!("{i}: {}", it.name))));
            v
        };
        for (label, kind, slot) in [("Weapon", 1, &mut self.run.weapon), ("Armor", 2, &mut self.run.armor), ("Accessory", 3, &mut self.run.accessory)] {
            let opts = gear(kind);
            let mut sel = opts.iter().position(|(i, _)| i == slot).unwrap_or(0);
            let labels: Vec<String> = opts.iter().map(|(_, s)| s.clone()).collect();
            combo(ui, label, label, &labels, &mut sel);
            *slot = opts[sel].0;
        }

        section(ui, "Cheats");
        ui.checkbox(&mut self.cheats.god, "God mode (no damage)");
        ui.checkbox(&mut self.cheats.noclip, "No-clip (walk through walls)");
        ui.checkbox(&mut self.cheats.one_hit, "One-hit kills");
        ui.checkbox(&mut self.cheats.no_encounters, "No encounters");
        ui.checkbox(&mut self.cheats.show_hitbox, "Show hitboxes");

        section(ui, "Rooms & encounters");
        let rooms = names(&data.rooms, |r| &r.name);
        ui.horizontal(|ui| {
            combo(ui, "tele", "Room", &rooms, &mut self.tele_sel);
            if ui.button("Teleport").clicked() && !rooms.is_empty() {
                reqs.push(Req::Teleport(self.tele_sel));
            }
        });
        ui.horizontal(|ui| {
            if ui.button("Respawn all encounters").clicked() {
                self.run.cleared.clear();
            }
            if ui.button("Clear this room's encounters").clicked() {
                let room = self.run.room;
                if let Some(r) = data.rooms.get(room) {
                    for i in 0..r.encounters.len() {
                        if !self.run.cleared.contains(&(room, i)) {
                            self.run.cleared.push((room, i));
                        }
                    }
                }
            }
        });

        section(ui, "World map (click a room to go there)");
        if let Some(room) = self.live_map(ui, data) {
            reqs.push(Req::Teleport(room));
        }

        section(ui, "Scripted events");
        ui.label("Cutscene lines (one per line, \"[Name] text\" picks the speaker):");
        ui.add(TextEdit::multiline(&mut self.ev_lines).desired_rows(3).desired_width(f32::INFINITY));
        if ui.button("Play cutscene").clicked() {
            let lines: Vec<String> = self.ev_lines.lines().map(str::trim).filter(|l| !l.is_empty()).map(String::from).collect();
            self.send(&ToGame::Event(GameEvent::Dialogue(lines)));
        }
        ui.horizontal(|ui| {
            ui.add(TextEdit::singleline(&mut self.ev_toast).desired_width(300.0));
            if ui.button("Show message").clicked() {
                let t = self.ev_toast.clone();
                self.send(&ToGame::Event(GameEvent::Toast(t)));
            }
        });
        let enemy_names = names(&data.enemies, |e| &e.name);
        ui.horizontal_wrapped(|ui| {
            combo(ui, "ev_enemy", "Enemy", &enemy_names, &mut self.ev_enemy);
            if ui.button("Spawn next to player").clicked() {
                let e = self.ev_enemy;
                self.send(&ToGame::Event(GameEvent::SpawnHere(e)));
            }
        });
        let mut tracks = vec!["(normal music)".to_string()];
        tracks.extend(crate::audio::TRACK_NAMES.iter().map(|s| s.to_string()));
        ui.horizontal_wrapped(|ui| {
            combo(ui, "ev_music", "Music", &tracks, &mut self.ev_music);
            if ui.button("Play").clicked() {
                let m = self.ev_music as i32 - 1;
                self.send(&ToGame::Event(GameEvent::Music(m)));
            }
            if ui.button("Flash screen").clicked() {
                self.send(&ToGame::Event(GameEvent::Flash));
            }
        });

        section(ui, "Inventory");
        let items = names(&data.items, |i| &i.name);
        ui.horizontal(|ui| {
            combo(ui, "give", "Item", &items, &mut self.give_sel);
            if ui.button("Give").clicked() && !items.is_empty() {
                self.run.inventory.push(self.give_sel);
            }
        });
        let mut remove = None;
        for (slot, &id) in self.run.inventory.iter().enumerate() {
            ui.horizontal(|ui| {
                if ui.button("✖").clicked() {
                    remove = Some(slot);
                }
                ui.label(data.items.get(id).map_or("???", |i| i.name.as_str()));
            });
        }
        if let Some(s) = remove {
            self.run.inventory.remove(s);
        }
        if self.run.inventory.is_empty() {
            ui.label(RichText::new("(empty)").weak());
        }

        section(ui, "Battle");
        let enemies = names(&data.enemies, |e| &e.name);
        ui.horizontal(|ui| {
            combo(ui, "fight", "Enemy", &enemies, &mut self.fight_sel);
            if ui.button("Start battle").clicked() && !enemies.is_empty() {
                reqs.push(Req::StartBattle(self.fight_sel));
            }
        });
        if let Some(b) = &mut self.battle {
            let e = data.enemies.get(b.enemy).cloned().unwrap_or_default();
            ui.label(format!("Fighting: {}", e.name));
            num(ui, "Enemy HP", &mut b.hp, 0.0..=e.max_hp.max(1.0));
            num(ui, "Enemy mercy", &mut b.mercy, 0.0..=(e.mercy_needed * 2.0).max(1.0));
            ui.horizontal(|ui| {
                if ui.button("Win battle now").clicked() {
                    reqs.push(Req::EndBattle(false));
                }
                if ui.button("Spare enemy now").clicked() {
                    reqs.push(Req::EndBattle(true));
                }
            });
        } else {
            ui.label(RichText::new("Not in a battle.").weak());
        }
    }

    fn enemies_tab(&mut self, ui: &mut egui::Ui, data: &mut GameData) {
        let list = names(&data.enemies, |e| &e.name);
        ui.horizontal_wrapped(|ui| {
            combo(ui, "en_sel", "Enemy", &list, &mut self.enemy_sel);
            if ui.button("+ New").clicked() {
                data.enemies.push(EnemyCfg::default());
                self.enemy_sel = data.enemies.len() - 1;
            }
            if !data.enemies.is_empty() && ui.button("Duplicate").clicked() {
                let mut c = data.enemies[self.enemy_sel.min(data.enemies.len() - 1)].clone();
                c.name.push_str(" II");
                data.enemies.push(c);
                self.enemy_sel = data.enemies.len() - 1;
            }
            if data.enemies.len() > 1 && ui.button("Delete").clicked() {
                data.enemies.remove(self.enemy_sel.min(data.enemies.len() - 1));
                self.enemy_sel = 0;
            }
        });
        let Some(e) = data.enemies.get_mut(self.enemy_sel) else { return };

        section(ui, "Preview");
        enemy_preview(ui, e, 240.0);

        section(ui, "Text");
        text(ui, "Name", &mut e.name);
        long_text(ui, "Flavor text", &mut e.flavor);
        long_text(ui, "Spare text", &mut e.spare_text);

        section(ui, "Stats");
        num(ui, "Max HP", &mut e.max_hp, 1.0..=2000.0);
        num(ui, "ATK", &mut e.atk, 0.0..=100.0);
        num(ui, "DEF", &mut e.def, 0.0..=100.0);
        num(ui, "Mercy needed to spare", &mut e.mercy_needed, 0.0..=1000.0);
        num(ui, "XP reward", &mut e.xp, 0.0..=1000.0);
        num(ui, "Gold reward", &mut e.gold, 0.0..=1000.0);
        ui.checkbox(&mut e.is_boss, "Boss (crown, longer turns, blocks the room's exit, gives a Star Shard)");
        ui.checkbox(&mut e.ends_game, "Final boss (beating or sparing it plays the ending)");
        ui.checkbox(&mut e.superboss, "Superboss (gives an accessory instead of a Star Shard)");
        let statuses: Vec<String> = STATUSES.iter().map(|s| s.to_string()).collect();
        combo(ui, "status", "Bullets cause", &statuses, &mut e.status);
        ui.add(Slider::new(&mut e.music, -1..=8).text("Boss theme (-1 = normal)"));

        section(ui, "Look & attacks");
        color(ui, "Color", &mut e.color);
        num(ui, "Size", &mut e.size, 10.0..=120.0);
        let shapes: Vec<String> = SHAPES.iter().map(|s| s.to_string()).collect();
        combo(ui, "shape", "Body shape", &shapes, &mut e.shape);
        let mut pats: Vec<String> = PATTERNS.iter().map(|s| s.to_string()).collect();
        pats.extend(data.custom_patterns.iter().map(|p| format!("custom: {}", p.name)));
        combo(ui, "pattern", "Bullet pattern", &pats, &mut e.pattern);
        num(ui, "Bullet speed x", &mut e.bullet_speed, 0.1..=4.0);
        num(ui, "Bullet rate x", &mut e.bullet_rate, 0.1..=5.0);
        ui.label("Pattern cycle (one per turn; overrides the pattern above when not empty):");
        let mut remove = None;
        for (i, p) in e.patterns.iter_mut().enumerate() {
            ui.horizontal(|ui| {
                if ui.button("✖").clicked() {
                    remove = Some(i);
                }
                combo(ui, ("pcyc", i), &format!("Turn {}", i + 1), &pats, p);
            });
        }
        if let Some(i) = remove {
            e.patterns.remove(i);
        }
        if ui.button("+ Add turn to cycle").clicked() {
            e.patterns.push(e.pattern);
        }

        section(ui, "Boss scenes");
        ui.label(RichText::new("Start a line with [Name] to choose who speaks. Leave empty for none.").weak());
        ui.label("Before the battle:");
        string_list(ui, "intro_l", &mut e.intro, "+ Add line");
        ui.label("After sparing:");
        string_list(ui, "spare_l", &mut e.after_spare, "+ Add line");
        ui.label("After defeating:");
        string_list(ui, "kill_l", &mut e.after_kill, "+ Add line");

        section(ui, "ACT options");
        ui.label(RichText::new("\"Check\" is always added first. {name} becomes the enemy's name.").weak());
        let mut remove = None;
        for (i, a) in e.acts.iter_mut().enumerate() {
            ui.group(|ui| {
                ui.horizontal(|ui| {
                    ui.label(format!("Act {i}"));
                    ui.add(TextEdit::singleline(&mut a.name).id_salt(("actn", i)));
                    if ui.button("✖ Remove").clicked() {
                        remove = Some(i);
                    }
                });
                ui.add(TextEdit::multiline(&mut a.text).id_salt(("actt", i)).desired_rows(2).desired_width(f32::INFINITY));
                num(ui, "Mercy added", &mut a.mercy, 0.0..=300.0);
            });
        }
        if let Some(i) = remove {
            e.acts.remove(i);
        }
        if ui.button("+ Add act").clicked() {
            e.acts.push(ActCfg { name: "Act".into(), text: "You do a thing to {name}.".into(), mercy: 25.0 });
        }
    }

    fn world_tab(&mut self, ui: &mut egui::Ui, data: &mut GameData) {
        let rooms = names(&data.rooms, |r| &r.name);
        let enemies = names(&data.enemies, |e| &e.name);
        let mut give_opts = vec!["(nothing)".to_string()];
        give_opts.extend(names(&data.items, |i| &i.name));

        ui.horizontal_wrapped(|ui| {
            combo(ui, "room_sel", "Room", &rooms, &mut self.room_sel);
            if ui.button("+ New room").clicked() {
                let mut map = vec!["####################".to_string(), "<P.................>".to_string()];
                map.extend(std::iter::repeat_n("#..................#".to_string(), 11));
                map.push("####################".into());
                data.rooms.push(RoomCfg {
                    name: "New Room".into(),
                    floor_color: [0.15, 0.15, 0.2],
                    map,
                    npcs: vec![],
                    encounters: vec![],
                    secret_to: None,
                    hidden_from: None,
                    underworld: false,
                    pos: None,
                });
                self.room_sel = data.rooms.len() - 1;
            }
            if data.rooms.len() > 1 && ui.button("Delete room").clicked() {
                data.rooms.remove(self.room_sel.min(data.rooms.len() - 1));
                self.room_sel = 0;
            }
        });
        let data_enemies = data.enemies.clone();
        let item_names = names(&data.items, |i| &i.name);
        let quest_names = names(&data.quests, |q| &q.name);
        let Some(r) = data.rooms.get_mut(self.room_sel) else { return };

        section(ui, "Room");
        text(ui, "Name", &mut r.name);
        color(ui, "Floor color", &mut r.floor_color);
        opt_combo(ui, "secret_to", "Shimmering wall (H) leads to", &rooms, &mut r.secret_to);
        opt_combo(ui, "hidden_from", "Way back (R) leads to", &rooms, &mut r.hidden_from);

        section(ui, "Map painter");
        ui.label(RichText::new("Pick a tool, then click or drag on the map.").weak());
        ui.horizontal_wrapped(|ui| {
            for (i, (_, label)) in PAINT_TOOLS.iter().enumerate() {
                ui.selectable_value(&mut self.tool, i, *label);
            }
        });
        if PAINT_TOOLS[self.tool].0 == 'E' {
            combo(ui, "enc_enemy", "Enemy to place", &enemies, &mut self.enc_enemy);
        }
        self.room_painter(ui, r, &data_enemies);
        ui.checkbox(&mut self.text_map, "Edit map as text");
        if self.text_map {
            ui.label(RichText::new("# wall  . floor  , grass  ~ water  T tree  S save  P spawn  > next room  < previous room").weak());
            for (y, row) in r.map.iter_mut().enumerate() {
                ui.horizontal(|ui| {
                    ui.label(RichText::new(format!("{y:>2}")).monospace().weak());
                    ui.add(TextEdit::singleline(row).id_salt(("map", y)).font(egui::TextStyle::Monospace).desired_width(f32::INFINITY));
                });
            }
        }

        section(ui, "NPCs");
        let mut remove_npc = None;
        for (i, n) in r.npcs.iter_mut().enumerate() {
            ui.group(|ui| {
                ui.horizontal(|ui| {
                    ui.label(format!("NPC {i}"));
                    ui.add(TextEdit::singleline(&mut n.name).id_salt(("npcn", i)));
                    ui.color_edit_button_rgb(&mut n.color);
                    if ui.button("✖ Delete").clicked() {
                        remove_npc = Some(i);
                    }
                });
                int(ui, "x", &mut n.x, 0..=19);
                int(ui, "y", &mut n.y, 0..=13);
                let mut gi = (n.gives_item + 1).max(0) as usize;
                combo(ui, ("npcg", i), "Gives", &give_opts, &mut gi);
                n.gives_item = gi as i32 - 1;
                ui.label("Lines:");
                string_list(ui, &format!("npcl{i}"), &mut n.lines, "+ Add line");
                opt_combo(ui, ("npcq", i), "Gives quest", &quest_names, &mut n.quest);
                ui.checkbox(&mut n.note, "Old note (counts for the notes quest)");
                ui.label("Shop stock (makes this NPC a shopkeeper):");
                let mut rm = None;
                for (k, id) in n.shop.iter_mut().enumerate() {
                    ui.horizontal(|ui| {
                        if ui.button("✖").clicked() {
                            rm = Some(k);
                        }
                        combo(ui, ("shop", i, k), "Sells", &item_names, id);
                    });
                }
                if let Some(k) = rm {
                    n.shop.remove(k);
                }
                if ui.button("+ Add item for sale").clicked() && !item_names.is_empty() {
                    n.shop.push(0);
                }
            });
        }
        if let Some(i) = remove_npc {
            r.npcs.remove(i);
        }
        if ui.button("+ Add NPC").clicked() {
            r.npcs.push(NpcCfg {
                name: "Stranger".into(),
                x: 10,
                y: 6,
                color: [0.7, 0.7, 0.7],
                lines: vec!["Hello there.".into()],
                gives_item: -1,
                shop: vec![],
                quest: None,
                note: false,
            });
        }

        section(ui, "Encounters");
        let mut remove_enc = None;
        for (i, e) in r.encounters.iter_mut().enumerate() {
            ui.group(|ui| {
                ui.horizontal(|ui| {
                    combo(ui, ("ence", i), &format!("Encounter {i}"), &enemies, &mut e.enemy);
                    if ui.button("✖ Delete").clicked() {
                        remove_enc = Some(i);
                    }
                });
                int(ui, "x", &mut e.x, 0..=19);
                int(ui, "y", &mut e.y, 0..=13);
            });
        }
        if let Some(i) = remove_enc {
            r.encounters.remove(i);
        }
        if ui.button("+ Add encounter").clicked() {
            r.encounters.push(EncounterCfg { x: 10, y: 6, enemy: 0 });
        }
    }

    fn file_tab(&mut self, ui: &mut egui::Ui, data: &mut GameData, reqs: &mut Vec<Req>) {
        section(ui, "Discord Rich Presence");
        text(ui, "App ID", &mut data.discord_app_id);
        ui.label(format!("Status: {}", self.snap_meta.presence));
        ui.label(RichText::new("Leave blank to turn it off. Click Save game data below to keep changes.").weak());

        section(ui, "Game data");
        ui.label(RichText::new(GAME_FILE).monospace());
        let mut b = |ui: &mut egui::Ui, label: &str, r: Req| {
            if ui.button(label).clicked() {
                reqs.push(r);
            }
        };
        b(ui, "💾 Save game data to disk", Req::SaveData);
        b(ui, "Reload from disk (discard edits)", Req::ReloadData);
        b(ui, "Reset to built-in defaults", Req::ResetData);
        b(ui, "Load built-in rooms, enemies & items (keeps other settings)", Req::RefreshContent);

        section(ui, "Progress");
        ui.label(RichText::new(SAVE_FILE).monospace());
        b(ui, "Save progress now", Req::SaveGame);
        b(ui, "Load saved progress", Req::LoadGame);
        b(ui, "Delete save file", Req::DeleteSave);
        b(ui, "Start a new game", Req::NewGame);

        section(ui, "Mods");
        ui.label(RichText::new("A mod is the whole game data in one file, in data/mods. Share it, or load someone else's.").weak());
        ui.horizontal(|ui| {
            ui.label("Name");
            ui.add(TextEdit::singleline(&mut self.mod_name).desired_width(200.0));
            if ui.button("Export current game as a mod").clicked() {
                let name: String = self.mod_name.chars().filter(|c| c.is_alphanumeric() || *c == '-' || *c == '_').collect();
                let path = format!("{DATA_DIR}/mods/{name}.json");
                let _ = std::fs::create_dir_all(format!("{DATA_DIR}/mods"));
                self.mod_status = match save_json(&path, data) {
                    Ok(()) => format!("Saved {path}"),
                    Err(e) => format!("Couldn't save: {e}"),
                };
            }
        });
        let mut mods: Vec<String> = std::fs::read_dir(format!("{DATA_DIR}/mods"))
            .map(|rd| rd.filter_map(|e| e.ok()).map(|e| e.file_name().to_string_lossy().to_string()).filter(|n| n.ends_with(".json")).collect())
            .unwrap_or_default();
        mods.sort();
        for m in mods {
            ui.horizontal(|ui| {
                ui.label(&m);
                if ui.button("Load").on_hover_text("Replaces the current game data (save it to disk to keep it)").clicked() {
                    match load_json::<GameData>(&format!("{DATA_DIR}/mods/{m}")) {
                        Some(d) => {
                            *data = d;
                            self.mod_status = format!("Loaded {m}. Use \"Save game data to disk\" to keep it.");
                        }
                        None => self.mod_status = format!("{m} isn't valid game data."),
                    }
                }
            });
        }
        if !self.mod_status.is_empty() {
            ui.label(RichText::new(&self.mod_status).color(ACCENT));
        }

        section(ui, "Records");
        ui.label(RichText::new(RECORDS_FILE).monospace());
        b(ui, "Reset records", Req::ResetRecords);

        section(ui, "Admin password");
        ui.label(RichText::new("Changes the password F1 asks for. Only a hash is saved (data/admin.json).").weak());
        ui.horizontal(|ui| {
            ui.label("New password");
            ui.add(TextEdit::singleline(&mut self.pw_new).password(true));
        });
        ui.horizontal(|ui| {
            ui.label("Type it again");
            ui.add(TextEdit::singleline(&mut self.pw_again).password(true));
        });
        let ok = self.pw_new.chars().count() >= 4 && self.pw_new == self.pw_again;
        if ui.add_enabled(ok, egui::Button::new("Change password")).clicked() {
            let h = crate::security::hash(&self.pw_new);
            self.send(&ToGame::SetPassword(h));
            self.pw_new.clear();
            self.pw_again.clear();
        }
        if !self.pw_new.is_empty() && !ok {
            ui.label(RichText::new("At least 4 characters, typed the same twice.").weak());
        }
    }

    fn codes_tab(&mut self, ui: &mut egui::Ui, data: &GameData) {
        use crate::codes::{self, Perk};
        let all = codes::all();
        section(ui, "Secret codes");
        ui.label(
            RichText::new("Press I while exploring to enter one. Each works once per save, except warps, boss fights and cheats.")
                .weak(),
        );
        ui.horizontal(|ui| {
            ui.label("Search");
            ui.add(TextEdit::singleline(&mut self.code_filter).desired_width(f32::INFINITY));
        });
        ui.horizontal_wrapped(|ui| {
            ui.label("Show:");
            for cat in ["All", "Random", "Ending", "Item", "Warp", "Boss", "Cheat", "Perk"] {
                ui.selectable_value(&mut self.code_cat, cat, cat);
            }
        });
        let used = self.snap_meta.run.codes_used.clone();
        let f = self.code_filter.to_lowercase();
        let cat_of = |i: usize, c: &codes::Code| if codes::is_random(i) { "Random" } else { c.perk.category() };
        let matches: Vec<usize> = all
            .iter()
            .enumerate()
            .filter(|&(i, c)| {
                let cat = cat_of(i, c);
                let shown = match self.code_cat {
                    "All" => true,
                    // the game-winning random code also counts as an ending
                    "Ending" => c.perk.category() == "Ending",
                    k => cat == k,
                };
                shown
                    && (f.is_empty()
                        || c.text.to_lowercase().contains(&f)
                        || codes::describe(c.perk, data).to_lowercase().contains(&f))
            })
            .map(|(i, _)| i)
            .collect();
        ui.label(format!(
            "{} codes ({} shown). Used this run: {}. The secret ending's code and the code that blinds Marrow aren't listed anywhere.",
            all.len(),
            matches.len(),
            used.len()
        ));
        // 100 per page keeps the panel quick with thousands of codes
        const PER: usize = 100;
        let pages = matches.len().div_ceil(PER).max(1);
        self.code_page = self.code_page.min(pages - 1);
        ui.horizontal(|ui| {
            if ui.add_enabled(self.code_page > 0, egui::Button::new("◀ Prev")).clicked() {
                self.code_page -= 1;
            }
            ui.label(format!("Page {} / {pages}", self.code_page + 1));
            if ui.add_enabled(self.code_page + 1 < pages, egui::Button::new("Next ▶")).clicked() {
                self.code_page += 1;
            }
        });
        ui.add_space(6.0);
        let red = Color32::from_rgb(255, 120, 120);
        egui::Grid::new("codes").striped(true).num_columns(4).spacing([16.0, 4.0]).show(ui, |ui| {
            for &i in matches.iter().skip(self.code_page * PER).take(PER) {
                let c = &all[i];
                let cat = cat_of(i, c);
                let desc = codes::describe(c.perk, data);
                let big = matches!(c.perk, Perk::Win | Perk::Ending(_));
                let code = RichText::new(&c.text).monospace().strong();
                ui.label(if big { code.color(red) } else { code.color(ACCENT) });
                ui.label(RichText::new(cat).weak());
                ui.label(if big { RichText::new(desc).strong().color(red) } else { RichText::new(desc) });
                let note = if c.perk.repeatable() {
                    RichText::new("reusable").weak()
                } else if used.contains(&i) {
                    RichText::new("used").weak()
                } else {
                    RichText::new("")
                };
                ui.label(note);
                ui.end_row();
            }
        });
    }
}

fn player_tab(ui: &mut egui::Ui, data: &mut GameData) {
    section(ui, "Player");
    let p = &mut data.player;
    text(ui, "Name", &mut p.name);
    num(ui, "Base max HP", &mut p.max_hp, 1.0..=999.0);
    num(ui, "Base ATK", &mut p.atk, 0.0..=200.0);
    num(ui, "DEF", &mut p.def, 0.0..=100.0);
    num(ui, "Walk speed", &mut p.walk_speed, 20.0..=800.0);
    num(ui, "Battle spark speed", &mut p.soul_speed, 20.0..=600.0);
    num(ui, "Invulnerable time (s)", &mut p.invuln_time, 0.0..=5.0);

    section(ui, "Levelling");
    num(ui, "HP per LV", &mut p.hp_per_lv, 0.0..=100.0);
    num(ui, "ATK per LV", &mut p.atk_per_lv, 0.0..=50.0);
    num(ui, "XP per LV", &mut p.xp_per_lv, 1.0..=1000.0);

    section(ui, "Sound");
    num(ui, "Music volume", &mut data.audio.music_volume, 0.0..=1.0);
    num(ui, "Sound effects volume", &mut data.audio.sfx_volume, 0.0..=1.0);
}

fn story_tab(ui: &mut egui::Ui, data: &mut GameData) {
    ui.label(RichText::new("Start any line with [Name] to choose who speaks (\"[Mote] Hi!\").").weak());
    section(ui, "Opening");
    text(ui, "Game title", &mut data.title);
    ui.label("Intro lines (shown on New Game):");
    string_list(ui, "intro", &mut data.intro_lines, "+ Add intro line");

    section(ui, "Room scenes (play the first time you enter the room)");
    let rooms = names(&data.rooms, |r| &r.name);
    let mut remove = None;
    for (i, b) in data.story.iter_mut().enumerate() {
        ui.group(|ui| {
            ui.horizontal(|ui| {
                combo(ui, ("beat_room", i), &format!("Scene {i} in"), &rooms, &mut b.room);
                if ui.button("✖ Delete").clicked() {
                    remove = Some(i);
                }
            });
            string_list(ui, &format!("beat{i}"), &mut b.lines, "+ Add line");
        });
    }
    if let Some(i) = remove {
        data.story.remove(i);
    }
    if ui.button("+ Add scene").clicked() {
        data.story.push(BeatCfg { room: 0, lines: vec!["[Mote] ...".into()] });
    }

    section(ui, "Endings");
    ui.label(RichText::new("Pacifist: nobody defeated. Violent: nobody spared. Neutral: anything else. Secret: only with the secret code.").weak());
    for (i, e) in data.endings.iter_mut().enumerate() {
        ui.group(|ui| {
            ui.label(RichText::new(ENDING_NAMES.get(i).copied().unwrap_or("Extra")).strong());
            text(ui, "Title", &mut e.title);
            string_list(ui, &format!("end{i}"), &mut e.lines, "+ Add line");
        });
    }
    while data.endings.len() < 4 {
        data.endings.push(EndingCfg { title: "THE END".into(), lines: vec![] });
    }
}

// --------------------------------------------------------- drawing ---

/// Lets the game's creature-drawing code paint into an egui painter.
struct EguiCanvas<'a>(&'a egui::Painter);

fn c32(c: crate::sprite::Rgba) -> Color32 {
    let f = |v: f32| (v.clamp(0.0, 1.0) * 255.0) as u8;
    Color32::from_rgba_unmultiplied(f(c[0]), f(c[1]), f(c[2]), f(c[3]))
}
fn p2(v: macroquad::math::Vec2) -> egui::Pos2 {
    egui::pos2(v.x, v.y)
}

impl crate::sprite::Canvas for EguiCanvas<'_> {
    fn circle(&mut self, c: macroquad::math::Vec2, r: f32, col: crate::sprite::Rgba) {
        self.0.circle_filled(p2(c), r, c32(col));
    }
    fn rect(&mut self, x: f32, y: f32, w: f32, h: f32, col: crate::sprite::Rgba) {
        self.0.rect_filled(egui::Rect::from_min_size(egui::pos2(x, y), egui::vec2(w, h)), 0.0, c32(col));
    }
    fn rect_lines(&mut self, x: f32, y: f32, w: f32, h: f32, thick: f32, col: crate::sprite::Rgba) {
        let r = egui::Rect::from_min_size(egui::pos2(x, y), egui::vec2(w, h));
        self.0.rect_stroke(r, 0.0, egui::Stroke::new(thick, c32(col)), egui::StrokeKind::Inside);
    }
    fn line(&mut self, a: macroquad::math::Vec2, b: macroquad::math::Vec2, thick: f32, col: crate::sprite::Rgba) {
        self.0.line_segment([p2(a), p2(b)], egui::Stroke::new(thick, c32(col)));
    }
    fn tri(&mut self, a: macroquad::math::Vec2, b: macroquad::math::Vec2, c: macroquad::math::Vec2, col: crate::sprite::Rgba) {
        self.0.add(egui::Shape::convex_polygon(vec![p2(a), p2(b), p2(c)], c32(col), egui::Stroke::NONE));
    }
    fn ellipse(&mut self, c: macroquad::math::Vec2, rx: f32, ry: f32, col: crate::sprite::Rgba) {
        self.0.add(egui::Shape::ellipse_filled(p2(c), egui::vec2(rx, ry), c32(col)));
    }
}

/// An animated picture of the enemy as it looks in battle.
fn enemy_preview(ui: &mut egui::Ui, e: &EnemyCfg, height: f32) {
    let w = ui.available_width().min(420.0);
    let (rect, _) = ui.allocate_exact_size(egui::vec2(w, height), egui::Sense::hover());
    let painter = ui.painter_at(rect);
    painter.rect_filled(rect, 6.0, Color32::from_rgb(8, 8, 16));
    let t = ui.input(|i| i.time) as f32;
    for i in 0..30 {
        let x = rect.left() + (i as f32 * 97.3) % rect.width();
        let y = rect.top() + (i as f32 * 53.1 + t * 6.0) % rect.height();
        painter.circle_filled(egui::pos2(x, y), 1.0, Color32::from_rgba_unmultiplied(180, 200, 255, 120));
    }
    // fit the creature in the box (bosses with auras are wider)
    let reach = if e.is_boss { 2.3 } else { 1.9 };
    let scale = ((height * 0.5) / (e.size.max(1.0) * reach)).min(1.0);
    let c = macroquad::math::vec2(rect.center().x, rect.center().y);
    crate::sprite::draw_enemy(&mut EguiCanvas(&painter), e, c, t, scale, false);
    painter.text(
        rect.left_bottom() + egui::vec2(8.0, -6.0),
        egui::Align2::LEFT_BOTTOM,
        format!("{}  ({:.0}% size)", e.name, scale * 100.0),
        egui::FontId::proportional(13.0),
        Color32::GRAY,
    );
    ui.ctx().request_repaint();
}

/// Painter tools: a tile character, or 'N' (NPC), 'E' (encounter), 'X' (erase).
const PAINT_TOOLS: [(char, &str); 11] = [
    ('#', "Wall"),
    ('.', "Floor"),
    (',', "Grass"),
    ('~', "Water"),
    ('T', "Tree"),
    ('S', "Lantern"),
    ('P', "Spawn"),
    ('G', "Boss gate"),
    ('N', "+ NPC"),
    ('E', "+ Encounter"),
    ('X', "Erase NPC/enemy"),
];

fn tile_color(ch: char, floor: [f32; 3]) -> Color32 {
    let f = |c: [f32; 3]| Color32::from_rgb((c[0] * 255.0) as u8, (c[1] * 255.0) as u8, (c[2] * 255.0) as u8);
    match ch {
        '#' => Color32::from_rgb(70, 66, 88),
        ',' => Color32::from_rgb(50, 95, 60),
        '~' => Color32::from_rgb(30, 70, 140),
        'T' => Color32::from_rgb(25, 80, 55),
        'S' => Color32::from_rgb(230, 190, 80),
        'P' => Color32::from_rgb(80, 200, 220),
        '<' | '>' => Color32::from_rgb(150, 130, 70),
        'G' => Color32::from_rgb(170, 60, 70),
        _ => f([floor[0] * 1.6 + 0.05, floor[1] * 1.6 + 0.05, floor[2] * 1.6 + 0.05]),
    }
}

fn set_tile(r: &mut RoomCfg, x: usize, y: usize, ch: char) {
    if let Some(row) = r.map.get_mut(y) {
        let mut cs: Vec<char> = row.chars().collect();
        if cs.len() <= x {
            cs.resize(x + 1, '#');
        }
        cs[x] = ch;
        *row = cs.into_iter().collect();
    }
}

impl AdminApp {
    fn room_painter(&mut self, ui: &mut egui::Ui, r: &mut RoomCfg, enemies: &[EnemyCfg]) {
        let w = r.map.iter().map(|l| l.chars().count()).max().unwrap_or(1).max(1);
        let h = r.map.len().max(1);
        let room_w = ui.available_width().min(ui.clip_rect().right() - ui.cursor().left() - 4.0);
        let cell = (room_w / w as f32).clamp(8.0, 30.0);
        let (resp, painter) = ui.allocate_painter(egui::vec2(cell * w as f32, cell * h as f32), egui::Sense::click_and_drag());
        let o = resp.rect.min;
        let at = |x: f32, y: f32| egui::Rect::from_min_size(o + egui::vec2(x * cell, y * cell), egui::vec2(cell, cell));
        for (y, row) in r.map.iter().enumerate() {
            for (x, ch) in row.chars().enumerate() {
                let rc = at(x as f32, y as f32);
                painter.rect_filled(rc.shrink(0.5), 1.0, tile_color(ch, r.floor_color));
                if matches!(ch, 'S' | 'P' | '<' | '>') {
                    painter.text(rc.center(), egui::Align2::CENTER_CENTER, ch, egui::FontId::monospace(cell * 0.6), Color32::BLACK);
                }
            }
        }
        let t = ui.input(|i| i.time) as f32;
        for e in &r.encounters {
            if let Some(en) = enemies.get(e.enemy) {
                let c = at(e.x as f32, e.y as f32).center();
                let s = cell * 0.32 / en.size.max(1.0) * if en.is_boss { 1.4 } else { 1.0 };
                crate::sprite::draw_enemy(&mut EguiCanvas(&painter), en, macroquad::math::vec2(c.x, c.y), t, s, false);
            }
        }
        if self.snap_meta.run.room == self.room_sel {
            let pos = o + egui::vec2(self.snap_meta.run.x / 32.0 * cell, self.snap_meta.run.y / 32.0 * cell);
            painter.circle_filled(pos, cell * 0.35, Color32::from_rgb(90, 220, 255));
            painter.circle_stroke(pos, cell * 0.35, egui::Stroke::new(2.0, Color32::WHITE));
        }
        for n in &r.npcs {
            let c = at(n.x as f32, n.y as f32).center();
            painter.circle_filled(c, cell * 0.38, c32([n.color[0], n.color[1], n.color[2], 1.0]));
            painter.circle_stroke(c, cell * 0.38, egui::Stroke::new(1.5, Color32::WHITE));
            if !n.shop.is_empty() {
                painter.text(c, egui::Align2::CENTER_CENTER, "$", egui::FontId::proportional(cell * 0.5), Color32::BLACK);
            }
        }
        if let Some(pos) = resp.hover_pos() {
            let (x, y) = (((pos.x - o.x) / cell) as usize, ((pos.y - o.y) / cell) as usize);
            painter.rect_stroke(at(x as f32, y as f32), 0.0, egui::Stroke::new(2.0, ACCENT), egui::StrokeKind::Inside);
            resp.clone().on_hover_text(format!("x {x}, y {y}"));
        }
        ui.ctx().request_repaint();

        let Some(pos) = resp.interact_pointer_pos() else { return };
        if !(resp.clicked() || resp.dragged()) {
            return;
        }
        let x = ((pos.x - o.x) / cell).floor();
        let y = ((pos.y - o.y) / cell).floor();
        if x < 0.0 || y < 0.0 || x as usize >= w || y as usize >= h {
            return;
        }
        let (x, y) = (x as usize, y as usize);
        let (xi, yi) = (x as i32, y as i32);
        match PAINT_TOOLS[self.tool].0 {
            'N' if resp.clicked() => {
                if !r.npcs.iter().any(|n| n.x == xi && n.y == yi) {
                    r.npcs.push(NpcCfg {
                        name: "Stranger".into(),
                        x: xi,
                        y: yi,
                        color: [0.7, 0.7, 0.7],
                        lines: vec!["Hello there.".into()],
                        gives_item: -1,
                        shop: vec![],
                        quest: None,
                        note: false,
                    });
                }
            }
            'E' if resp.clicked() => {
                if !r.encounters.iter().any(|e| e.x == xi && e.y == yi) && !enemies.is_empty() {
                    r.encounters.push(EncounterCfg { x: xi, y: yi, enemy: self.enc_enemy.min(enemies.len() - 1) });
                }
            }
            'X' => {
                r.npcs.retain(|n| n.x != xi || n.y != yi);
                r.encounters.retain(|e| e.x != xi || e.y != yi);
            }
            'N' | 'E' => {}
            'P' => {
                // only one spawn point per room
                for row in r.map.iter_mut() {
                    *row = row.replace('P', ".");
                }
                set_tile(r, x, y, 'P');
            }
            ch => set_tile(r, x, y, ch),
        }
    }
}

fn items_tab(ui: &mut egui::Ui, data: &mut GameData) {
    section(ui, "Items");
    let mut remove = None;
    for (i, it) in data.items.iter_mut().enumerate() {
        ui.group(|ui| {
            ui.horizontal(|ui| {
                ui.label(format!("{i}"));
                ui.add(TextEdit::singleline(&mut it.name).id_salt(("itn", i)));
                if ui.button("✖ Delete").clicked() {
                    remove = Some(i);
                }
            });
            ui.add(TextEdit::singleline(&mut it.desc).id_salt(("itd", i)).desired_width(f32::INFINITY));
            let kinds: Vec<String> = ITEM_KINDS.iter().map(|s| s.to_string()).collect();
            combo(ui, ("itk", i), "Kind", &kinds, &mut it.kind);
            match it.kind {
                1 => num(ui, "ATK bonus when equipped", &mut it.atk, 0.0..=200.0),
                2 => num(ui, "DEF bonus when equipped", &mut it.def, 0.0..=200.0),
                3 => {}
                _ => num(ui, "Heals", &mut it.heal, 0.0..=999.0),
            }
            if it.kind == 0 || it.kind == 3 {
                let effects: Vec<String> = EFFECTS.iter().map(|s| s.to_string()).collect();
                combo(ui, ("ite", i), "Effect", &effects, &mut it.effect);
                if it.effect != 0 && it.effect != 7 {
                    num(ui, "Effect power", &mut it.power, 0.0..=100.0);
                }
            }
            num(ui, "Shop price", &mut it.price, 0.0..=9999.0);
        });
    }
    if let Some(i) = remove {
        data.items.remove(i);
    }
    if ui.button("+ Add item").clicked() {
        data.items.push(food("New Snack", "Tasty.", 10.0));
    }

    section(ui, "Starting inventory");
    let item_names = names(&data.items, |i| &i.name);
    let mut remove = None;
    for (i, id) in data.start_items.iter_mut().enumerate() {
        ui.horizontal(|ui| {
            if ui.button("✖").clicked() {
                remove = Some(i);
            }
            combo(ui, ("start", i), &format!("Slot {i}"), &item_names, id);
        });
    }
    if let Some(i) = remove {
        data.start_items.remove(i);
    }
    if ui.button("+ Add starting item").clicked() && !item_names.is_empty() {
        data.start_items.push(0);
    }
}

fn battle_tab(ui: &mut egui::Ui, data: &mut GameData) {
    section(ui, "Battle tuning");
    let b = &mut data.battle;
    num(ui, "Dodge box width", &mut b.box_w, 60.0..=700.0);
    num(ui, "Dodge box height", &mut b.box_h, 60.0..=200.0);
    num(ui, "Text speed (chars/s)", &mut b.text_speed, 5.0..=400.0);
    num(ui, "Attack bar speed", &mut b.bar_speed, 100.0..=2000.0);
    num(ui, "Enemy turn length (s)", &mut b.enemy_turn_secs, 1.0..=30.0);
    num(ui, "Global difficulty x", &mut b.difficulty, 0.1..=4.0);
}

// ------------------------------------------------- live map, patterns, quests ---

impl AdminApp {
    /// All rooms as a grid (10 per row; hidden rooms on the last row).
    /// Returns a room if one was clicked.
    fn live_map(&mut self, ui: &mut egui::Ui, data: &GameData) -> Option<usize> {
        let n = data.rooms.len();
        let rows = n.div_ceil(10).max(1);
        let cell = (ui.available_width().min(ui.clip_rect().right() - ui.cursor().left() - 4.0) / 10.0).clamp(14.0, 40.0);
        let (resp, painter) = ui.allocate_painter(egui::vec2(cell * 10.0, cell * 0.7 * rows as f32), egui::Sense::click());
        let o = resp.rect.min;
        let run = &self.snap_meta.run;
        let t = ui.input(|i| i.time);
        for i in 0..n {
            let (cx, cy) = ((i % 10) as f32, (i / 10) as f32);
            let r = egui::Rect::from_min_size(o + egui::vec2(cx * cell, cy * cell * 0.7), egui::vec2(cell - 2.0, cell * 0.7 - 2.0));
            let fc = data.rooms[i].floor_color;
            let visited = run.visited.contains(&i);
            let fill = if visited {
                Color32::from_rgb((fc[0] * 400.0).min(255.0) as u8, (fc[1] * 400.0).min(255.0) as u8, (fc[2] * 400.0).min(255.0) as u8)
            } else {
                Color32::from_rgb(40, 40, 48)
            };
            painter.rect_filled(r, 2.0, fill);
            if i == run.room && (t * 3.0) as i64 % 2 == 0 {
                painter.rect_stroke(r, 2.0, egui::Stroke::new(2.5, ACCENT), egui::StrokeKind::Inside);
            }
            if i >= 100 {
                painter.text(r.center(), egui::Align2::CENTER_CENTER, "?", egui::FontId::proportional(cell * 0.4), Color32::WHITE);
            }
        }
        if let Some(pos) = resp.hover_pos() {
            let (cx, cy) = (((pos.x - o.x) / cell) as usize, ((pos.y - o.y) / (cell * 0.7)) as usize);
            let i = cy * 10 + cx;
            if i < n {
                resp.clone().on_hover_text(format!("{i}: {}", data.rooms[i].name));
            }
        }
        ui.ctx().request_repaint();
        if resp.clicked() {
            let pos = resp.interact_pointer_pos()?;
            let i = ((pos.y - o.y) / (cell * 0.7)) as usize * 10 + ((pos.x - o.x) / cell) as usize;
            return (i < n).then_some(i);
        }
        None
    }

    fn patterns_tab(&mut self, ui: &mut egui::Ui, data: &mut GameData, reqs: &mut Vec<Req>) {
        use crate::patterns::{EmitterCfg, PatternCfg, EMITTER_KINDS};
        section(ui, "Bullet pattern editor");
        ui.label(RichText::new("A pattern is a set of emitters that fire together. Give it to an enemy below, then fight it.").weak());
        let list = names(&data.custom_patterns, |p| &p.name);
        ui.horizontal_wrapped(|ui| {
            combo(ui, "pat_sel", "Pattern", &list, &mut self.pat_sel);
            if ui.button("+ New pattern").clicked() {
                data.custom_patterns.push(PatternCfg::default());
                self.pat_sel = data.custom_patterns.len() - 1;
            }
            if !data.custom_patterns.is_empty() && ui.button("Delete").clicked() {
                data.custom_patterns.remove(self.pat_sel.min(data.custom_patterns.len() - 1));
                self.pat_sel = 0;
            }
        });
        let Some(p) = data.custom_patterns.get_mut(self.pat_sel) else {
            ui.label("No custom patterns yet. Click \"+ New pattern\".");
            return;
        };
        text(ui, "Name", &mut p.name);
        let kinds: Vec<String> = EMITTER_KINDS.iter().map(|s| s.to_string()).collect();
        let mut remove = None;
        for (i, em) in p.emitters.iter_mut().enumerate() {
            ui.group(|ui| {
                ui.horizontal(|ui| {
                    combo(ui, ("emk", i), &format!("Emitter {}", i + 1), &kinds, &mut em.kind);
                    if ui.button("✖").clicked() {
                        remove = Some(i);
                    }
                });
                let mut count = em.count as i32;
                ui.add(Slider::new(&mut count, 1..=48).text("Bullets per shot"));
                em.count = count as u32;
                num(ui, "Speed", &mut em.speed, 20.0..=400.0);
                num(ui, "Seconds between shots", &mut em.interval, 0.05..=3.0);
                num(ui, "Spin (degrees/second)", &mut em.spin, -360.0..=360.0);
                num(ui, "Bullet size", &mut em.size, 2.0..=16.0);
            });
        }
        if let Some(i) = remove {
            p.emitters.remove(i);
        }
        if p.emitters.len() < 8 && ui.button("+ Add emitter").clicked() {
            p.emitters.push(EmitterCfg::default());
        }

        section(ui, "Preview");
        let pattern = p.clone();
        self.pattern_preview(ui, &pattern);

        section(ui, "Use it");
        let enemies = names(&data.enemies, |e| &e.name);
        let pat_index = PATTERNS.len() + self.pat_sel;
        ui.horizontal_wrapped(|ui| {
            combo(ui, "assign", "Enemy", &enemies, &mut self.assign_enemy);
            if ui.button("Give this pattern to the enemy").clicked() {
                if let Some(e) = data.enemies.get_mut(self.assign_enemy) {
                    e.pattern = pat_index;
                    e.patterns.clear();
                }
            }
            if ui.button("Fight it now").clicked() && !enemies.is_empty() {
                reqs.push(Req::StartBattle(self.assign_enemy));
            }
        });
    }

    /// Runs the pattern in a small box, the same way battles do.
    fn pattern_preview(&mut self, ui: &mut egui::Ui, p: &crate::patterns::PatternCfg) {
        let now = ui.input(|i| i.time);
        let dt = ((now - self.pv_last) as f32).clamp(0.0, 0.05);
        self.pv_last = now;
        let bx = macroquad::math::Rect::new(0.0, 0.0, 220.0, 150.0);
        let soul = macroquad::math::vec2(110.0, 115.0);
        if self.pv_timers.len() != p.emitters.len() {
            self.pv_timers = vec![0.2; p.emitters.len()];
            self.pv.clear();
        }
        self.pv_t += dt;
        // restart every 6 seconds, like an enemy turn
        if self.pv_t > 6.0 {
            self.pv_t = 0.0;
            self.pv.clear();
        }
        for (i, em) in p.emitters.iter().enumerate() {
            self.pv_timers[i] -= dt;
            while self.pv_timers[i] <= 0.0 {
                self.pv_timers[i] += em.interval.max(0.05);
                for s in crate::patterns::fire(em, self.pv_t, bx, soul) {
                    self.pv.push((egui::vec2(s.pos.x, s.pos.y), egui::vec2(s.vel.x, s.vel.y), egui::vec2(s.size.x, s.size.y), s.round));
                }
            }
        }
        for b in &mut self.pv {
            b.0 += b.1 * dt;
        }
        self.pv.retain(|b| b.0.x > -300.0 && b.0.x < 520.0 && b.0.y > -300.0 && b.0.y < 450.0);
        let scale = 1.5;
        let (rect, _) = ui.allocate_exact_size(egui::vec2(220.0 * scale + 20.0, 150.0 * scale + 20.0), egui::Sense::hover());
        let painter = ui.painter_at(rect);
        painter.rect_filled(rect, 4.0, Color32::BLACK);
        let o = rect.min + egui::vec2(10.0, 10.0);
        let bxr = egui::Rect::from_min_size(o, egui::vec2(220.0 * scale, 150.0 * scale));
        painter.rect_stroke(bxr, 0.0, egui::Stroke::new(3.0, Color32::WHITE), egui::StrokeKind::Outside);
        let clip = painter.with_clip_rect(bxr);
        for b in &self.pv {
            let pos = o + b.0 * scale;
            if b.3 {
                clip.circle_filled(pos, b.2.x * scale, Color32::from_rgb(230, 200, 255));
            } else {
                clip.rect_filled(egui::Rect::from_min_size(pos, b.2 * scale), 0.0, Color32::from_rgb(230, 200, 255));
            }
        }
        let sp = o + egui::vec2(soul.x, soul.y) * scale;
        clip.circle_filled(sp, 6.0, Color32::from_rgb(120, 200, 255));
        ui.label(RichText::new(format!("{} bullets on screen", self.pv.len())).weak());
        ui.ctx().request_repaint();
    }

    fn quests_tab(&mut self, ui: &mut egui::Ui, data: &mut GameData) {
        section(ui, "Side quests");
        ui.label(RichText::new("Give a quest to an NPC in the World tab (\"Gives quest\").").weak());
        let list = names(&data.quests, |q| &q.name);
        let items = names(&data.items, |i| &i.name);
        let enemies = names(&data.enemies, |e| &e.name);
        let rooms = names(&data.rooms, |r| &r.name);
        ui.horizontal_wrapped(|ui| {
            combo(ui, "quest_sel", "Quest", &list, &mut self.quest_sel);
            if ui.button("+ New quest").clicked() {
                data.quests.push(QuestCfg { name: "New quest".into(), offer: vec!["Could you help me?".into()], reminder: "Any luck?".into(), done: vec!["Thank you!".into()], reward_gold: 50.0, reward_item: -1, ..Default::default() });
                self.quest_sel = data.quests.len() - 1;
            }
            if !data.quests.is_empty() && ui.button("Delete").clicked() {
                data.quests.remove(self.quest_sel.min(data.quests.len() - 1));
                self.quest_sel = 0;
            }
        });
        let Some(q) = data.quests.get_mut(self.quest_sel) else { return };
        text(ui, "Name", &mut q.name);
        let kinds: Vec<String> = QUEST_KINDS.iter().map(|s| s.to_string()).collect();
        combo(ui, "qkind", "Goal", &kinds, &mut q.kind);
        match q.kind {
            0 => combo(ui, "qitem", "Item to bring", &items, &mut q.target),
            1 => combo(ui, "qenemy", "Boss to spare", &enemies, &mut q.target),
            2 => combo(ui, "qroom", "Room to visit", &rooms, &mut q.target),
            _ => {
                let mut c = q.count as i32;
                ui.add(Slider::new(&mut c, 1..=30).text("How many"));
                q.count = c.max(1) as u32;
            }
        }
        ui.label("When offering the quest:");
        string_list(ui, "qoffer", &mut q.offer, "+ Add line");
        text(ui, "Reminder", &mut q.reminder);
        ui.label("When it's done:");
        string_list(ui, "qdone", &mut q.done, "+ Add line");
        num(ui, "Reward gold", &mut q.reward_gold, 0.0..=9999.0);
        let mut give = vec!["(nothing)".to_string()];
        give.extend(items.iter().cloned());
        let mut gi = (q.reward_item + 1).max(0) as usize;
        combo(ui, "qreward", "Reward item", &give, &mut gi);
        q.reward_item = gi as i32 - 1;
    }
}
