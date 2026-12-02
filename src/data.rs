//! All game content and tuning lives here. It is loaded from `data/game.json`
//! (created from these defaults on first run) and can be edited live in the
//! admin panel (F1).

use serde::{de::DeserializeOwned, Deserialize, Serialize};
use std::fs;
use std::path::Path;

pub const DATA_DIR: &str = "data";
pub const GAME_FILE: &str = "data/game.json";
pub const SAVE_FILE: &str = "data/save.json";
pub const RECORDS_FILE: &str = "data/records.json";

pub const PATTERNS: [&str; 10] = ["rain", "aimed", "ring", "spiral", "walls", "mixed", "zigzag", "bounce", "lasers", "vortex"];
pub const ITEM_KINDS: [&str; 4] = ["food", "weapon", "armor", "accessory"];

/// What an accessory (or a special battle item) does. `power` sets how much.
pub const EFFECTS: [&str; 9] = [
    "none",
    "guard: longer safe time after a hit (seconds)",
    "swift: faster spark (fraction)",
    "charm: extra mercy per ACT",
    "regen: heal after each enemy attack",
    "greed: more gold (fraction)",
    "shield: blocks hits each enemy turn",
    "flee: escape a normal battle (item)",
    "star shield: blocks this many hits (item)",
];

/// Lingering effects some enemies' bullets cause.
pub const STATUSES: [&str; 3] = ["none", "poison", "slow"];
pub const SHAPES: [&str; 7] = ["blob", "block", "wisp", "shell", "skeleton", "demon", "hooded"];

/// Bump when the built-in world changes; older game.json files then get the
/// new rooms, enemies, items and story automatically (other settings kept).
pub const CONTENT_VERSION: u32 = 8;

// ---------------------------------------------------------------- config ---

#[derive(Clone, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct PlayerCfg {
    pub name: String,
    pub max_hp: f32,
    pub atk: f32,
    pub def: f32,
    pub walk_speed: f32,
    pub soul_speed: f32,
    pub invuln_time: f32,
    pub hp_per_lv: f32,
    pub atk_per_lv: f32,
    pub xp_per_lv: f32,
}

impl Default for PlayerCfg {
    fn default() -> Self {
        Self {
            name: "Wren".into(),
            max_hp: 20.0,
            atk: 10.0,
            def: 1.0,
            walk_speed: 140.0,
            soul_speed: 150.0,
            invuln_time: 0.8,
            hp_per_lv: 4.0,
            atk_per_lv: 2.0,
            xp_per_lv: 30.0,
        }
    }
}

#[derive(Clone, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct BattleCfg {
    pub box_w: f32,
    pub box_h: f32,
    pub text_speed: f32,
    pub bar_speed: f32,
    pub enemy_turn_secs: f32,
    pub difficulty: f32,
}

impl Default for BattleCfg {
    fn default() -> Self {
        Self {
            box_w: 220.0,
            box_h: 150.0,
            text_speed: 40.0,
            bar_speed: 520.0,
            enemy_turn_secs: 6.0,
            difficulty: 1.0,
        }
    }
}

#[derive(Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct ItemCfg {
    pub name: String,
    pub desc: String,
    pub heal: f32,
    /// 0 food, 1 weapon, 2 armor (see ITEM_KINDS)
    pub kind: usize,
    pub atk: f32,
    pub def: f32,
    pub price: f32,
    /// see EFFECTS
    pub effect: usize,
    pub power: f32,
}

#[derive(Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct ActCfg {
    pub name: String,
    pub text: String,
    pub mercy: f32,
}

#[derive(Clone, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct EnemyCfg {
    pub name: String,
    pub flavor: String,
    pub spare_text: String,
    pub max_hp: f32,
    pub atk: f32,
    pub def: f32,
    pub mercy_needed: f32,
    pub color: [f32; 3],
    pub size: f32,
    pub shape: usize,
    pub pattern: usize,
    pub bullet_speed: f32,
    pub bullet_rate: f32,
    pub xp: f32,
    pub gold: f32,
    /// Bosses are bigger, fight longer and guard an area's exit.
    pub is_boss: bool,
    /// Beating or sparing this one ends the game.
    pub ends_game: bool,
    /// The secret abyss boss: no sparing, win by damage or by surviving.
    pub abyss: bool,
    /// One of the ten hidden superbosses.
    pub superboss: bool,
    /// Boss theme to play (-1 = the default battle or boss music).
    pub music: i32,
    /// What its bullets do to you (see STATUSES).
    pub status: usize,
    /// Surviving this many attacks wins the fight (0 = no such rule).
    pub survive_turns: u32,
    /// The Demon King of the Underworld.
    pub demon: bool,
    /// Samiel, the Tallykeeper: dodges, poisons with Rot, bends the rules.
    pub samiel: bool,
    /// If set, the enemy cycles through these patterns turn by turn.
    pub patterns: Vec<usize>,
    pub acts: Vec<ActCfg>,
    /// Lines shown before the battle (use "[Name] text" to set who speaks).
    pub intro: Vec<String>,
    pub after_spare: Vec<String>,
    pub after_kill: Vec<String>,
}

impl Default for EnemyCfg {
    fn default() -> Self {
        Self {
            name: "Blob".into(),
            flavor: "A blob wobbles at you.".into(),
            spare_text: "It wobbles away.".into(),
            max_hp: 30.0,
            atk: 4.0,
            def: 0.0,
            mercy_needed: 100.0,
            color: [0.6, 0.6, 0.9],
            size: 50.0,
            shape: 0,
            pattern: 0,
            bullet_speed: 1.0,
            bullet_rate: 1.0,
            xp: 10.0,
            gold: 5.0,
            is_boss: false,
            ends_game: false,
            abyss: false,
            superboss: false,
            music: -1,
            status: 0,
            survive_turns: 0,
            demon: false,
            samiel: false,
            patterns: vec![],
            acts: vec![act("Poke", "You poke {name}. It giggles.", 50.0)],
            intro: vec![],
            after_spare: vec![],
            after_kill: vec![],
        }
    }
}

#[derive(Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct NpcCfg {
    pub name: String,
    pub x: i32,
    pub y: i32,
    pub color: [f32; 3],
    pub lines: Vec<String>,
    /// index into `items`, or -1 for nothing
    pub gives_item: i32,
    /// Item indices this NPC sells. Non-empty makes them a shopkeeper.
    pub shop: Vec<usize>,
    /// Index into `quests` this NPC gives.
    pub quest: Option<usize>,
    /// An old note (Marrow lore) rather than a person.
    pub note: bool,
}

#[derive(Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct EncounterCfg {
    pub x: i32,
    pub y: i32,
    pub enemy: usize,
}

#[derive(Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct RoomCfg {
    pub name: String,
    pub floor_color: [f32; 3],
    /// '#' wall, '.' floor, ',' grass, '~' water, 'T' tree, 'S' save lantern,
    /// 'P' spawn, '>' door to next room, '<' door to previous room
    pub map: Vec<String>,
    pub npcs: Vec<NpcCfg>,
    pub encounters: Vec<EncounterCfg>,
    /// Room an 'H' (hidden passage) tile leads to.
    pub secret_to: Option<usize>,
    /// For hidden rooms: the room an 'R' (return) tile leads back to.
    pub hidden_from: Option<usize>,
    /// Part of the Underworld: lava instead of water, embers, deep shadow.
    pub underworld: bool,
    /// Where the room's top-left tile sits in the world (in tiles). Rooms
    /// that touch share doorways: gaps in their outer walls that line up.
    /// None = a room on its own (hidden rooms), reached some other way.
    pub pos: Option<[i32; 2]>,
}

impl RoomCfg {
    pub fn width(&self) -> i32 {
        self.map.iter().map(|r| r.chars().count()).max().unwrap_or(0) as i32
    }
    pub fn height(&self) -> i32 {
        self.map.len() as i32
    }
    pub fn tile(&self, x: i32, y: i32) -> char {
        if x < 0 || y < 0 {
            return '#';
        }
        self.map
            .get(y as usize)
            .and_then(|r| r.chars().nth(x as usize))
            .unwrap_or('#')
    }
    pub fn find(&self, ch: char) -> Option<(i32, i32)> {
        for (y, row) in self.map.iter().enumerate() {
            if let Some(x) = row.chars().position(|c| c == ch) {
                return Some((x as i32, y as i32));
            }
        }
        None
    }
}

#[derive(Clone, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct GameData {
    pub title: String,
    /// Application ID from discord.com/developers. Empty = Rich Presence off.
    pub discord_app_id: String,
    pub intro_lines: Vec<String>,
    pub player: PlayerCfg,
    pub battle: BattleCfg,
    pub items: Vec<ItemCfg>,
    pub start_items: Vec<usize>,
    pub enemies: Vec<EnemyCfg>,
    pub rooms: Vec<RoomCfg>,
    /// Scenes that play the first time you enter a room.
    pub story: Vec<BeatCfg>,
    /// 0 pacifist, 1 neutral, 2 violent
    pub endings: Vec<EndingCfg>,
    pub audio: AudioCfg,
    /// See CONTENT_VERSION. Files from before versioning have none, which
    /// must read as 0 (out of date), not as the current version.
    #[serde(default)]
    pub content_version: u32,
    pub quests: Vec<QuestCfg>,
    /// Bullet patterns made in the admin panel (pattern numbers start after the built-in ones).
    pub custom_patterns: Vec<crate::patterns::PatternCfg>,
}

/// Quest kinds: 0 bring an item, 1 spare a boss, 2 visit a room,
/// 3 find star fragments, 4 read old notes.
pub const QUEST_KINDS: [&str; 5] = ["bring item", "spare enemy", "visit room", "find fragments", "read notes"];

#[derive(Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct QuestCfg {
    pub name: String,
    pub kind: usize,
    /// item, enemy or room index, depending on `kind`
    pub target: usize,
    /// how many fragments or notes
    pub count: u32,
    pub offer: Vec<String>,
    pub reminder: String,
    pub done: Vec<String>,
    pub reward_gold: f32,
    /// item index, or -1
    pub reward_item: i32,
}

#[derive(Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct BeatCfg {
    pub room: usize,
    pub lines: Vec<String>,
}

#[derive(Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct EndingCfg {
    pub title: String,
    pub lines: Vec<String>,
}

#[derive(Clone, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct AudioCfg {
    pub music_volume: f32,
    pub sfx_volume: f32,
}

impl Default for AudioCfg {
    fn default() -> Self {
        Self { music_volume: 0.45, sfx_volume: 0.7 }
    }
}

pub const ENDING_NAMES: [&str; 9] =
    ["Pacifist", "Neutral", "Violent", "Secret", "True Pacifist", "Two Lights", "Mote Stays", "Ten Trials", "Underworld"];

fn act(name: &str, text: &str, mercy: f32) -> ActCfg {
    ActCfg { name: name.into(), text: text.into(), mercy }
}
pub fn food(name: &str, desc: &str, heal: f32) -> ItemCfg {
    let price = (heal.min(150.0) * 0.6 + 2.0).round();
    ItemCfg { name: name.into(), desc: desc.into(), heal, price, ..Default::default() }
}
fn rows(r: &[&str]) -> Vec<String> {
    r.iter().map(|s| s.to_string()).collect()
}
pub fn lines(r: &[&str]) -> Vec<String> {
    rows(r)
}

impl Default for GameData {
    fn default() -> Self {
        let enemies = vec![
            EnemyCfg {
                name: "Mossling".into(),
                flavor: "Mossling rustles nervously.".into(),
                spare_text: "It scurries back into the moss, happy.".into(),
                max_hp: 30.0,
                atk: 4.0,
                def: 0.0,
                mercy_needed: 100.0,
                color: [0.45, 0.8, 0.45],
                size: 46.0,
                shape: 0,
                pattern: 0,
                bullet_speed: 1.0,
                bullet_rate: 1.0,
                xp: 10.0,
                gold: 6.0,
                is_boss: false,
                acts: vec![
                    act("Water", "You sprinkle some water on {name}. It perks up!", 60.0),
                    act("Compliment", "You tell {name} its fuzz is very nice. It blushes green.", 45.0),
                ],
                ..EnemyCfg::default()
            },
            EnemyCfg {
                name: "Driftmoth".into(),
                flavor: "Driftmoth flutters toward the brightest thing: you.".into(),
                spare_text: "It drifts off toward a distant glow.".into(),
                max_hp: 42.0,
                atk: 5.0,
                def: 1.0,
                mercy_needed: 100.0,
                color: [0.85, 0.8, 0.55],
                size: 44.0,
                shape: 0,
                pattern: 1,
                bullet_speed: 1.0,
                bullet_rate: 1.0,
                xp: 14.0,
                gold: 8.0,
                is_boss: false,
                acts: vec![
                    act("Dim", "You cup your hands over your light. {name} calms down.", 50.0),
                    act("Hum", "You hum softly. {name} sways along.", 50.0),
                ],
                ..EnemyCfg::default()
            },
            EnemyCfg {
                name: "Shardcrab".into(),
                shape: 3,
                flavor: "Shardcrab clacks its glassy claws. It's trying very hard.".into(),
                spare_text: "It scuttles away, shell gleaming.".into(),
                max_hp: 65.0,
                atk: 6.0,
                def: 3.0,
                mercy_needed: 100.0,
                color: [0.5, 0.75, 0.95],
                size: 52.0,
                pattern: 4,
                bullet_speed: 1.0,
                bullet_rate: 1.0,
                xp: 20.0,
                gold: 12.0,
                is_boss: false,
                acts: vec![
                    act("Polish", "You polish {name}'s shell. It sparkles proudly.", 35.0),
                    act("Wave", "You wave. {name} waves a claw back, cautiously.", 35.0),
                    act("Dance", "You do a little sidestep. {name} copies you!", 35.0),
                ],
                ..EnemyCfg::default()
            },
            EnemyCfg {
                name: "Bellwisp".into(),
                shape: 2,
                flavor: "Bellwisp chimes a sad little note.".into(),
                spare_text: "It rings once, warmly, and fades.".into(),
                max_hp: 55.0,
                atk: 6.0,
                def: 1.0,
                mercy_needed: 100.0,
                color: [0.75, 0.6, 0.95],
                size: 46.0,
                pattern: 2,
                bullet_speed: 1.0,
                bullet_rate: 1.0,
                xp: 18.0,
                gold: 10.0,
                is_boss: false,
                acts: vec![
                    act("Listen", "You listen closely. {name}'s chime grows brighter.", 50.0),
                    act("Ring", "You tap {name} gently. It plays a happy chord!", 50.0),
                ],
                ..EnemyCfg::default()
            },
            EnemyCfg {
                name: "Lantern Warden".into(),
                flavor: "The Lantern Warden stands guard over the last light.".into(),
                spare_text: "The Warden lowers the lantern. \"...Go on, then. Carry it up.\"".into(),
                max_hp: 160.0,
                atk: 8.0,
                def: 3.0,
                mercy_needed: 150.0,
                color: [0.95, 0.55, 0.3],
                size: 66.0,
                shape: 0,
                pattern: 5,
                bullet_speed: 1.05,
                bullet_rate: 1.1,
                xp: 60.0,
                gold: 50.0,
                is_boss: true,
                ends_game: true,
                patterns: vec![8, 3, 9, 2, 7, 1, 6, 4],
                intro: lines(&[
                    "[Lantern Warden] So. You are the newest one.",
                    "[Lantern Warden] Every star that fell, I caught. Every light, I kept, here, in this lantern.",
                    "[Lantern Warden] If I let it go, the Hollow goes dark. Everyone you met down there goes dark.",
                    "[Lantern Warden] Your going home costs them their light. Do you understand?",
                    "[Mote] ...There has to be another way. There has to.",
                ]),
                acts: vec![
                    act("Plead", "You say you only want to see the sky. The Warden hesitates.", 30.0),
                    act("Remember", "You ask about the stars. The Warden's flame flickers, remembering.", 40.0),
                    act("Rest", "You sit down beside the lantern. The Warden... sits too.", 35.0),
                ],
                ..EnemyCfg::default()
            },
        ];

        let rooms = vec![
            RoomCfg {
                name: "Mossfall Cave".into(),
                floor_color: [0.16, 0.12, 0.22],
                map: rows(&[
                    "####################",
                    "#,,,....TT....,,,,,#",
                    "#,P.............,,.#",
                    "#...........S......#",
                    "#..,,.............T#",
                    "#.,,,,...~~~.......#",
                    "#..,,...~~~~~......#",
                    "#.......~~~~~......#",
                    "#........~~~.......#",
                    "#T.................#",
                    "#..,,,........,,,..>",
                    "#..,,,,......,,,,..#",
                    "#,,..........,,....#",
                    "####################",
                ]),
                npcs: vec![NpcCfg {
                    name: "Pell".into(),
                    x: 5,
                    y: 2,
                    color: [0.9, 0.7, 0.3],
                    lines: lines(&[
                        "Oh! A traveler. Haven't seen one of those since the stars went quiet.",
                        "Monsters down here aren't cruel. Mostly they're just... nervous.",
                        "In a scuffle you can ACT to calm them. When a name glows yellow, you can SPARE it.",
                        "Or you can FIGHT. Your choice. Nobody's keeping score. Well. Almost nobody.",
                        "Here, take this. Glowberries taste like static.",
                    ]),
                    gives_item: 0,
                    shop: vec![],
                    quest: None,
                    note: false,
                }],
                encounters: vec![
                    EncounterCfg { x: 11, y: 10, enemy: 0 },
                    EncounterCfg { x: 16, y: 5, enemy: 1 },
                ],
                secret_to: None,
                hidden_from: None,
                underworld: false,
                pos: None,
            },
            RoomCfg {
                name: "Glasswater Bridge".into(),
                floor_color: [0.10, 0.16, 0.24],
                map: rows(&[
                    "####################",
                    "#~~~~~~~~~~~~~~~~~~#",
                    "#~~~~~~~~~~~~~~~~~~#",
                    "#..S...........~~~~#",
                    "<P.................#",
                    "#..............~~~~#",
                    "#~~~~~~......~~~~~~#",
                    "#~~~~~~......~~~~~~#",
                    "#~~~~~~......~~~~~~#",
                    "#~~~~~~......~~~~~~#",
                    "#~~~~~~............>",
                    "#~~~~~~......~~~~~~#",
                    "#~~~~~~~~~~~~~~~~~~#",
                    "####################",
                ]),
                npcs: vec![NpcCfg {
                    name: "Quill".into(),
                    x: 8,
                    y: 3,
                    color: [0.4, 0.85, 0.8],
                    lines: lines(&[
                        "The bridge hums when the wisps sing.",
                        "Shardcrabs pretend to be scary. Try being nice to their shells.",
                        "You look tired. Here.",
                    ]),
                    gives_item: 2,
                    shop: vec![],
                    quest: None,
                    note: false,
                }],
                encounters: vec![
                    EncounterCfg { x: 9, y: 7, enemy: 2 },
                    EncounterCfg { x: 16, y: 4, enemy: 3 },
                ],
                secret_to: None,
                hidden_from: None,
                underworld: false,
                pos: None,
            },
            RoomCfg {
                name: "The Hollow Throne".into(),
                floor_color: [0.09, 0.06, 0.11],
                map: rows(&[
                    "####################",
                    "#TT#.....##......TT#",
                    "#T.#..............T#",
                    "#..#...........#...#",
                    "#..#...............#",
                    "#..##..........#...#",
                    "#..#...............#",
                    "#..##..........#...#",
                    "#..#...............#",
                    "#.S#...............#",
                    "<P.................#",
                    "#..#...............#",
                    "#TT#.............TT#",
                    "####################",
                ]),
                npcs: vec![NpcCfg {
                    name: "Ember".into(),
                    x: 4,
                    y: 11,
                    color: [0.95, 0.4, 0.35],
                    lines: lines(&[
                        "Past here is the Warden. Keeps the last lantern lit.",
                        "It's lonely work. Maybe it just wants someone to remember the stars with.",
                        "...Hard to say. Good luck.",
                    ]),
                    gives_item: -1,
                    shop: vec![],
                    quest: None,
                    note: false,
                }],
                encounters: vec![EncounterCfg { x: 10, y: 3, enemy: 4 }],
                secret_to: None,
                hidden_from: None,
                underworld: false,
                pos: None,
            },
        ];

        let mut d = Self {
            title: "STARLIT HOLLOW".into(),
            discord_app_id: "1430887891587829840".into(),
            intro_lines: lines(&[
                "Long ago, the stars fell into the Hollow and went quiet.",
                "Tonight, one more fell.",
                "You.",
                "You wake beneath a ceiling of glowing moss. Your light flickers. The sky is very, very far away.",
            ]),
            player: PlayerCfg::default(),
            battle: BattleCfg::default(),
            items: vec![
                food("Glowberry", "Fizzy and bright.", 12.0),
                food("Moss Bun", "Soft. Slightly green.", 20.0),
                food("Star Tea", "Warm all the way down.", 40.0),
                food("Ember Candy", "Hot! Heals everything.", 999.0),
            ],
            start_items: vec![1],
            enemies,
            rooms: vec![],
            story: vec![],
            endings: vec![],
            audio: AudioCfg::default(),
            content_version: CONTENT_VERSION,
            quests: vec![],
            custom_patterns: vec![],
        };
        // Expands the handmade rooms above into the full generated world.
        crate::content::generate(&mut d, rooms);
        d
    }
}

impl GameData {
    /// Loads `data/game.json`, writing the defaults there first if it is missing.
    /// Returns an error message alongside defaults if the file can't be parsed.
    pub fn load_or_create() -> (Self, Option<String>) {
        if !Path::new(GAME_FILE).exists() {
            let d = Self::default();
            let _ = d.save();
            return (d, None);
        }
        match fs::read_to_string(GAME_FILE).map_err(|e| e.to_string()).and_then(|s| {
            serde_json::from_str::<GameData>(&s).map_err(|e| e.to_string())
        }) {
            Ok(mut d) => {
                if d.content_version < CONTENT_VERSION {
                    d.refresh_content();
                    let _ = d.save();
                    return (d, Some("Game content updated to the latest version.".into()));
                }
                (d, None)
            }
            Err(e) => (Self::default(), Some(format!("game.json invalid, using defaults: {e}"))),
        }
    }

    pub fn save(&self) -> Result<(), String> {
        save_json(GAME_FILE, self)
    }

    /// Replaces rooms, enemies and items with the built-in world, keeping
    /// every other setting (player, battle tuning, Discord ID, text...).
    pub fn refresh_content(&mut self) {
        let d = Self::default();
        self.rooms = d.rooms;
        self.enemies = d.enemies;
        self.items = d.items;
        self.start_items = d.start_items;
        self.story = d.story;
        self.endings = d.endings;
        self.quests = d.quests;
        self.intro_lines = d.intro_lines;
        self.content_version = CONTENT_VERSION;
    }
}

// ------------------------------------------------------------- run state ---

#[derive(Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct RunState {
    pub room: usize,
    pub x: f32,
    pub y: f32,
    pub hp: f32,
    pub xp: f32,
    pub gold: f32,
    pub inventory: Vec<usize>,
    pub cleared: Vec<(usize, usize)>,
    pub given: Vec<(usize, usize)>,
    pub play_time: f32,
    pub spared: u32,
    pub killed: u32,
    pub weapon: Option<usize>,
    pub armor: Option<usize>,
    /// Rooms entered at least once (for the map).
    pub visited: Vec<usize>,
    /// Rooms whose save lantern you've rested at (fast-travel targets).
    pub lanterns: Vec<usize>,
    /// Story beats already shown (indices into `story`).
    pub beats: Vec<usize>,
    /// Star shards recovered from area bosses.
    pub shards: u32,
    pub bosses_spared: u32,
    pub bosses_killed: u32,
    /// Mote, your companion, leaves if you're cruel enough.
    pub mote_left: bool,
    /// Secret codes already used this run (indices into `codes::all()`).
    pub codes_used: Vec<usize>,
    pub bonus_hp: f32,
    pub bonus_atk: f32,
    pub bonus_def: f32,
    /// Mercy every battle starts with.
    pub mercy_bonus: f32,
    /// Extra walking speed (0.1 = 10% faster).
    pub speed_bonus: f32,
    pub accessory: Option<usize>,
    /// things bought from shops
    pub bought: u32,
    /// star fragments picked up: (room, x, y)
    pub fragments: Vec<(usize, i32, i32)>,
    pub quests_started: Vec<usize>,
    pub quests_done: Vec<usize>,
    /// superbosses beaten or spared (enemy indices)
    pub supers: Vec<usize>,
    pub superbosses: u32,
    /// rooms whose old note has been read
    pub notes_read: Vec<usize>,
    /// how close you and Mote are (0-100)
    pub friendship: i32,
    /// (enemy index, spared?) for each area boss
    pub boss_fate: Vec<(usize, bool)>,
    /// (area name, play time) when each area was first reached
    pub splits: Vec<(String, f32)>,
    /// A private code makes the next win against Marrow drop the abyss key.
    pub key_guaranteed: bool,
}

impl RunState {
    pub fn new(d: &GameData) -> Self {
        let mut r = Self {
            inventory: d.start_items.clone(),
            friendship: 20,
            ..Default::default()
        };
        r.hp = r.max_hp(d);
        r
    }
    pub fn lv(&self, d: &GameData) -> u32 {
        (1 + (self.xp / d.player.xp_per_lv.max(1.0)) as u32).min(99)
    }
    pub fn max_hp(&self, d: &GameData) -> f32 {
        // each Star Shard adds 5 max HP
        d.player.max_hp + (self.lv(d) - 1) as f32 * d.player.hp_per_lv + self.bonus_hp + self.shards.min(9) as f32 * 5.0
    }
    pub fn atk(&self, d: &GameData) -> f32 {
        let w = self.weapon.and_then(|i| d.items.get(i)).map_or(0.0, |it| it.atk);
        d.player.atk + (self.lv(d) - 1) as f32 * d.player.atk_per_lv + w + self.bonus_atk
    }
    pub fn def(&self, d: &GameData) -> f32 {
        let a = self.armor.and_then(|i| d.items.get(i)).map_or(0.0, |it| it.def);
        d.player.def + a + self.bonus_def
    }
    /// The equipped accessory's power for `effect`, or 0.
    pub fn perk(&self, d: &GameData, effect: usize) -> f32 {
        self.accessory.and_then(|i| d.items.get(i)).filter(|it| it.effect == effect).map_or(0.0, |it| it.power)
    }
    /// Eats or equips the item in inventory slot `slot`; returns what happened.
    pub fn use_item(&mut self, slot: usize, d: &GameData) -> String {
        if slot >= self.inventory.len() {
            return String::new();
        }
        let id = self.inventory.remove(slot);
        let it = d.items.get(id).cloned().unwrap_or_default();
        match it.kind {
            1..=3 => {
                let slot_ref = match it.kind {
                    1 => &mut self.weapon,
                    2 => &mut self.armor,
                    _ => &mut self.accessory,
                };
                if let Some(old) = slot_ref.replace(id) {
                    self.inventory.insert(slot.min(self.inventory.len()), old);
                }
                crate::audio::sfx(crate::audio::Sfx::Equip);
                let stat = match it.kind {
                    1 => format!("ATK +{:.0}", it.atk),
                    2 => format!("DEF +{:.0}", it.def),
                    _ => EFFECTS.get(it.effect).map_or("", |e| e.split(':').next().unwrap_or("")).to_string(),
                };
                format!("You equipped the {}. ({stat})", it.name)
            }
            _ => {
                let max = self.max_hp(d);
                let before = self.hp;
                self.hp = (self.hp + it.heal).min(max);
                crate::audio::sfx(crate::audio::Sfx::Heal);
                let tail = if self.hp >= max {
                    "Your HP was maxed out.".to_string()
                } else {
                    format!("You recovered {} HP.", (self.hp - before).round())
                };
                format!("You ate the {}. {} {tail}", it.name, it.desc)
            }
        }
    }
    /// Returns true if this caused a level up.
    pub fn add_xp(&mut self, xp: f32, d: &GameData) -> bool {
        let before = self.lv(d);
        self.xp += xp;
        let after = self.lv(d);
        if after > before {
            self.hp += (after - before) as f32 * d.player.hp_per_lv;
            true
        } else {
            false
        }
    }
}

#[derive(Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Records {
    pub runs_won: u32,
    pub best_time: Option<f32>,
    pub best_spared: u32,
    pub peaceful_wins: u32,
    /// Which endings (0 pacifist, 1 neutral, 2 violent) have been seen.
    pub endings: Vec<usize>,
    pub achievements: Vec<String>,
    /// Escaped the Underworld at least once (the title screen remembers).
    pub underworld_done: bool,
}

// ------------------------------------------------------------------- io ---

pub fn save_json<T: Serialize>(path: &str, v: &T) -> Result<(), String> {
    fs::create_dir_all(DATA_DIR).map_err(|e| e.to_string())?;
    let s = serde_json::to_string_pretty(v).map_err(|e| e.to_string())?;
    fs::write(path, s).map_err(|e| e.to_string())
}

pub fn load_json<T: DeserializeOwned>(path: &str) -> Option<T> {
    let s = fs::read_to_string(path).ok()?;
    serde_json::from_str(&s).ok()
}

#[derive(Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Cheats {
    pub god: bool,
    pub noclip: bool,
    pub one_hit: bool,
    pub no_encounters: bool,
    pub show_hitbox: bool,
}
