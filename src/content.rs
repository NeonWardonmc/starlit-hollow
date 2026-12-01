//! Builds the full 100-room, 100-enemy world from a few handmade pieces plus
//! seeded generation. The seed is fixed, so everyone gets the same world, and
//! everything generated here lands in `game.json` where it can be edited.

use crate::data::*;
use std::collections::{HashSet, VecDeque};

pub const ROOM_COUNT: usize = 100;
const W: usize = 20;
const H: usize = 14;

// ------------------------------------------------------------------ rng ---

struct Rng(u64);

impl Rng {
    fn next(&mut self) -> u64 {
        let mut x = self.0;
        x ^= x << 13;
        x ^= x >> 7;
        x ^= x << 17;
        self.0 = x;
        x.wrapping_mul(0x2545_F491_4F6C_DD1D)
    }
    /// lo..hi (hi exclusive)
    fn range(&mut self, lo: usize, hi: usize) -> usize {
        lo + (self.next() % (hi - lo).max(1) as u64) as usize
    }
    fn f(&mut self, lo: f32, hi: f32) -> f32 {
        lo + (self.next() % 10_000) as f32 / 10_000.0 * (hi - lo)
    }
    fn chance(&mut self, p: f32) -> bool {
        self.f(0.0, 1.0) < p
    }
    fn pick<'a, T>(&mut self, v: &'a [T]) -> &'a T {
        &v[self.range(0, v.len())]
    }
}

// ---------------------------------------------------------------- areas ---

struct Area {
    name: &'static str,
    floor: [f32; 3],
    tint: [f32; 3],
    water: usize,
    trees: usize,
    pillars: usize,
    grass: usize,
    prefixes: [&'static str; 10],
    lore: [&'static str; 2],
    item: usize,
}

const AREAS: [Area; 10] = [
    Area {
        name: "Mossfall Cave",
        floor: [0.16, 0.12, 0.22],
        tint: [0.45, 0.8, 0.45],
        water: 1,
        trees: 2,
        pillars: 1,
        grass: 5,
        prefixes: ["Moss", "Lichen", "Spore", "Fern", "Damp", "Puff", "Bramble", "Glow", "Root", "Mold"],
        lore: [
            "The moss down here glows brighter when someone kind walks past.",
            "My grandmother said the cave used to hum. Now it just drips.",
        ],
        item: 0,
    },
    Area {
        name: "Glasswater Bridge",
        floor: [0.10, 0.16, 0.24],
        tint: [0.5, 0.75, 0.95],
        water: 5,
        trees: 0,
        pillars: 1,
        grass: 1,
        prefixes: ["Glass", "Ripple", "Tide", "Brine", "Pearl", "Drip", "Mist", "Lull", "Reed", "Splash"],
        lore: [
            "Look down into the water. Sometimes you can see the old stars sleeping.",
            "Bridges like these were built by the wisps. Don't ask me how.",
        ],
        item: 1,
    },
    Area {
        name: "Emberroot Tunnels",
        floor: [0.22, 0.10, 0.08],
        tint: [0.95, 0.5, 0.3],
        water: 0,
        trees: 4,
        pillars: 3,
        grass: 1,
        prefixes: ["Ember", "Cinder", "Ash", "Coal", "Flicker", "Scorch", "Smolder", "Kiln", "Soot", "Blaze"],
        lore: [
            "The roots here are warm. Something deep below is still burning.",
            "Mind your step. The embers bite, but only if you're rude to them.",
        ],
        item: 4,
    },
    Area {
        name: "Whispering Archives",
        floor: [0.14, 0.15, 0.17],
        tint: [0.7, 0.75, 0.8],
        water: 0,
        trees: 0,
        pillars: 6,
        grass: 0,
        prefixes: ["Page", "Ink", "Quill", "Tome", "Hush", "Dust", "Margin", "Index", "Scroll", "Glyph"],
        lore: [
            "Every book here is about a different star. Most of them end sadly.",
            "Shh. The shelves are listening. They gossip terribly.",
        ],
        item: 2,
    },
    Area {
        name: "Frostlight Grotto",
        floor: [0.18, 0.22, 0.30],
        tint: [0.75, 0.9, 1.0],
        water: 3,
        trees: 0,
        pillars: 3,
        grass: 0,
        prefixes: ["Frost", "Rime", "Sleet", "Chill", "Shiver", "Glint", "Hail", "Icicle", "Snow", "Pale"],
        lore: [
            "Ice holds light for a long time. That's why it glows in here.",
            "Brr. Keep moving. The cold gets lonely and clingy.",
        ],
        item: 4,
    },
    Area {
        name: "Lumen Gardens",
        floor: [0.10, 0.20, 0.12],
        tint: [0.95, 0.75, 0.85],
        water: 1,
        trees: 6,
        pillars: 0,
        grass: 6,
        prefixes: ["Petal", "Bloom", "Pollen", "Thorn", "Sprout", "Clover", "Nectar", "Vine", "Bud", "Sun"],
        lore: [
            "Flowers grow down here without any sun. They drink starlight instead.",
            "Smell that? Somebody planted these on purpose, long ago.",
        ],
        item: 5,
    },
    Area {
        name: "Clockwork Depths",
        floor: [0.20, 0.16, 0.08],
        tint: [0.9, 0.75, 0.35],
        water: 0,
        trees: 0,
        pillars: 5,
        grass: 0,
        prefixes: ["Cog", "Tick", "Gear", "Spring", "Brass", "Rivet", "Piston", "Chime", "Bolt", "Dial"],
        lore: [
            "These machines once turned the sky. Now they just tick, out of habit.",
            "If you hear a loud clunk, that's normal. Two loud clunks, run.",
        ],
        item: 6,
    },
    Area {
        name: "Duskmire Marsh",
        floor: [0.10, 0.14, 0.10],
        tint: [0.55, 0.7, 0.4],
        water: 4,
        trees: 3,
        pillars: 0,
        grass: 4,
        prefixes: ["Bog", "Mire", "Croak", "Silt", "Fen", "Murk", "Sludge", "Slog", "Peat", "Gloom"],
        lore: [
            "Don't drink the marsh water. Unless you like tasting colors.",
            "The frogs here sing in a key that doesn't exist up top.",
        ],
        item: 7,
    },
    Area {
        name: "Starfall Crater",
        floor: [0.07, 0.08, 0.18],
        tint: [0.6, 0.6, 1.0],
        water: 1,
        trees: 0,
        pillars: 4,
        grass: 0,
        prefixes: ["Comet", "Nova", "Orbit", "Meteor", "Twinkle", "Quasar", "Lunar", "Nebula", "Astra", "Void"],
        lore: [
            "This is where the first star landed. The ground is still a little warm.",
            "Pick up a pebble here and it hums. Put it back, though.",
        ],
        item: 8,
    },
    Area {
        name: "The Hollow Spire",
        floor: [0.09, 0.06, 0.11],
        tint: [0.8, 0.5, 0.9],
        water: 0,
        trees: 1,
        pillars: 4,
        grass: 0,
        prefixes: ["Hollow", "Echo", "Shade", "Veil", "Dim", "Wane", "Null", "Umbra", "Last", "Hushed"],
        lore: [
            "Almost there. The Warden's lantern is the only light left up here.",
            "The Warden isn't cruel. Just very, very tired.",
        ],
        item: 9,
    },
];

/// The Underworld, below the abyss. Not one of the ten main areas.
const UNDERWORLD: Area = Area {
    name: "The Underworld",
    floor: [0.17, 0.05, 0.04],
    tint: [1.0, 0.35, 0.1],
    water: 6,
    trees: 0,
    pillars: 4,
    grass: 0,
    prefixes: ["Brim", "Sulfur", "Pyre", "Char", "Wail", "Scorch", "Gnash", "Smoke", "Cinder", "Ruin"],
    lore: ["The fire here never goes out.", "Nothing that falls this far climbs back up."],
    item: 9,
};

/// Area `a`: 0-9 are the main areas, 10 is the Underworld.
fn area(a: usize) -> &'static Area {
    if a < AREAS.len() { &AREAS[a] } else { &UNDERWORLD }
}

const SUFFIXES: [&str; 20] = [
    "ling", "moth", "crab", "wisp", "pup", "snail", "toad", "bat", "golem", "sprite", "beetle", "slug", "fox", "owl",
    "jelly", "imp", "mite", "ray", "newt", "cub",
];

const FLAVORS: [&str; 12] = [
    "shuffles nervously",
    "blocks the way",
    "stares at your light",
    "hums an odd little tune",
    "looks a bit lonely",
    "is pretending to be scary",
    "wiggles menacingly",
    "smells faintly of rain",
    "seems lost",
    "is being very dramatic",
    "circles you curiously",
    "practices its battle pose",
];

const SPARES: [&str; 8] = [
    "It wanders off, content.",
    "It waves goodbye.",
    "It hops away happily.",
    "It curls up for a nap.",
    "It follows a stray glimmer away.",
    "It thanks you quietly and leaves.",
    "It does a little spin and vanishes.",
    "It hums all the way home.",
];

const ACTS: [(&str, &str); 18] = [
    ("Compliment", "You tell {name} it looks great today. It glows a little."),
    ("Pet", "You gently pet {name}. It leans into your hand."),
    ("Hum", "You hum a soft tune. {name} sways along."),
    ("Joke", "You tell a terrible joke. {name} laughs anyway."),
    ("Wave", "You wave. {name} waves back, shyly."),
    ("Share", "You offer to share a snack. {name} looks touched."),
    ("Listen", "You listen to {name}'s worries. It seems lighter."),
    ("Dance", "You do a little dance. {name} copies your steps!"),
    ("Stargaze", "You describe the stars to {name}. It looks up with you."),
    ("Sit", "You sit down calmly. {name} sits too, confused but happy."),
    ("Praise", "You praise {name}'s attacks. It puffs up proudly."),
    ("Mimic", "You copy {name}'s movements. It finds this hilarious."),
    ("Polish", "You brush the dust off {name}. It sparkles."),
    ("Whistle", "You whistle a melody. {name} chirps along."),
    ("Apologize", "You apologize for barging in. {name} forgives you."),
    ("Riddle", "You ask {name} a riddle. It thinks very hard, then giggles."),
    ("Shine", "You let your light glow brighter. {name} is mesmerized."),
    ("Wait", "You wait patiently. {name} relaxes a little."),
];

const NPC_NAMES: [&str; 20] = [
    "Bram", "Ottie", "Fen", "Lark", "Sable", "Pim", "Juniper", "Wick", "Marlo", "Tansy", "Corvin", "Bree", "Hollis",
    "Nim", "Rook", "Ivy", "Dell", "Orrin", "Pip", "Saffi",
];

const GENERAL_LORE: [&str; 8] = [
    "Careful out there. The deeper you go, the jumpier everyone gets.",
    "If you spare enough folks, word gets around. Monsters talk.",
    "The lanterns remember you. Rest by them when you can.",
    "Some say the Warden was the one who caught the falling stars.",
    "Doors on the right lead deeper. Doors on the left lead back.",
    "You've got a nice glow. Don't let anyone dim it.",
    "I've been walking these halls for years. Still haven't found the top.",
    "Funny. You don't look like you're from down here.",
];

fn round2(v: f32) -> f32 {
    (v * 100.0).round() / 100.0
}

fn jitter(rng: &mut Rng, c: [f32; 3], amt: f32) -> [f32; 3] {
    c.map(|v| round2((v + rng.f(-amt, amt)).clamp(0.05, 1.0)))
}

// -------------------------------------------------------------- enemies ---

fn gen_enemy(a: usize, j: usize, rng: &mut Rng, used: &mut HashSet<String>) -> EnemyCfg {
    let area = area(a);
    let t = a as f32 + j as f32 / 10.0;
    let name = loop {
        let n = format!("{}{}", rng.pick(&area.prefixes), rng.pick(&SUFFIXES));
        if used.insert(n.clone()) {
            break n;
        }
    };
    let n_acts = rng.range(2, 4);
    let mut pool: Vec<usize> = (0..ACTS.len()).collect();
    let mut acts = Vec::new();
    for _ in 0..n_acts {
        let k = pool.remove(rng.range(0, pool.len()));
        let (an, at) = ACTS[k];
        acts.push(ActCfg { name: an.into(), text: at.into(), mercy: (100.0 / n_acts as f32 * rng.f(1.0, 1.4)).round() });
    }
    let pattern = if t > 6.0 && rng.chance(0.25) {
        5
    } else if t > 3.0 {
        *rng.pick(&[0, 1, 2, 3, 4, 6, 7, 8, 9])
    } else {
        rng.range(0, 5)
    };
    EnemyCfg {
        flavor: format!("{name} {}.", rng.pick(&FLAVORS)),
        spare_text: rng.pick(&SPARES).to_string(),
        max_hp: (25.0 + t * 14.0 + rng.f(-5.0, 5.0)).round(),
        atk: (3.0 + t * 0.7).round(),
        def: (t * 0.5).floor(),
        mercy_needed: 100.0,
        color: jitter(rng, area.tint, 0.15),
        size: rng.f(38.0, 58.0).round(),
        // the skeleton body (4) is kept for Marrow and The Hollow Crown
        shape: rng.range(0, 4),
        pattern,
        bullet_speed: round2(0.9 + t * 0.06 + rng.f(0.0, 0.15)),
        bullet_rate: round2(0.9 + t * 0.07 + rng.f(0.0, 0.15)),
        xp: (8.0 + t * 5.0).round(),
        gold: (5.0 + t * 4.0).round(),
        is_boss: false,
        acts,
        name,
        ..EnemyCfg::default()
    }
}

// ---------------------------------------------------------------- rooms ---

type Grid = Vec<Vec<char>>;

fn solid(c: char) -> bool {
    matches!(c, '#' | '~' | 'T' | 'S')
}

/// Flood fill from `start`; returns the set of walkable tiles reached.
fn flood(g: &Grid, start: (usize, usize)) -> Vec<Vec<bool>> {
    let mut seen = vec![vec![false; W]; H];
    let mut q = VecDeque::from([start]);
    seen[start.1][start.0] = true;
    while let Some((x, y)) = q.pop_front() {
        for (dx, dy) in [(0i32, 1i32), (0, -1), (1, 0), (-1, 0)] {
            let (nx, ny) = (x as i32 + dx, y as i32 + dy);
            if nx < 0 || ny < 0 || nx >= W as i32 || ny >= H as i32 {
                continue;
            }
            let (nx, ny) = (nx as usize, ny as usize);
            if !seen[ny][nx] && !solid(g[ny][nx]) {
                seen[ny][nx] = true;
                q.push_back((nx, ny));
            }
        }
    }
    seen
}

fn blob(g: &mut Grid, rng: &mut Rng, ch: char, only_floor: bool) {
    let cx = rng.range(3, W - 3) as i32;
    let cy = rng.range(2, H - 2) as i32;
    let rx = rng.range(1, 4) as i32;
    let ry = rng.range(1, 3) as i32;
    for y in cy - ry..=cy + ry {
        for x in cx - rx..=cx + rx {
            if x < 1 || y < 1 || x >= W as i32 - 1 || y >= H as i32 - 1 {
                continue;
            }
            let fx = (x - cx) as f32 / (rx as f32 + 0.5);
            let fy = (y - cy) as f32 / (ry as f32 + 0.5);
            if fx * fx + fy * fy <= 1.0 {
                let cell = &mut g[y as usize][x as usize];
                if !only_floor || *cell == '.' {
                    *cell = ch;
                }
            }
        }
    }
}

/// Extra things a generated room must contain.
#[derive(Default)]
struct Special {
    boss: Option<usize>,
    shop: Option<Vec<usize>>,
    /// the NPC who hints at the secret ending
    hint: bool,
    /// one of Marrow's old notes (by area)
    note: Option<usize>,
    /// a hidden room: no lantern, and a return passage instead of doors
    hidden: bool,
    /// words burned into an Underworld wall
    inscription: Option<usize>,
}

fn gen_room(idx: usize, a: usize, enemies: &[usize], sp: &Special, rng: &mut Rng) -> RoomCfg {
    let area = area(a);
    let name = if sp.hidden { format!("Hidden {}", area.name) } else { format!("{} {}", area.name, idx % 10 + 1) };
    let floor_color = jitter(rng, area.floor, 0.02);

    for attempt in 0..80 {
        let thin = attempt > 40;
        let mut g: Grid = vec![vec!['.'; W]; H];
        for x in 0..W {
            g[0][x] = '#';
            g[H - 1][x] = '#';
        }
        for row in g.iter_mut() {
            row[0] = '#';
            row[W - 1] = '#';
        }
        let scale = |n: usize| if thin { n / 2 } else { n };
        for _ in 0..scale(area.water) {
            blob(&mut g, rng, '~', true);
        }
        for _ in 0..scale(area.trees) {
            let (x, y) = (rng.range(2, W - 2), rng.range(1, H - 1));
            for _ in 0..rng.range(1, 4) {
                let tx = (x + rng.range(0, 3)).min(W - 2);
                let ty = (y + rng.range(0, 2)).min(H - 2);
                g[ty][tx] = 'T';
            }
        }
        for _ in 0..scale(area.pillars) {
            let (x, y) = (rng.range(3, W - 4), rng.range(2, H - 3));
            g[y][x] = '#';
            if rng.chance(0.4) {
                g[y + 1][x] = '#';
                g[y][x + 1] = '#';
                g[y + 1][x + 1] = '#';
            }
        }
        for _ in 0..area.grass {
            blob(&mut g, rng, ',', true);
        }

        let ey = rng.range(2, H - 2);
        let xy = rng.range(2, H - 2);
        g[ey][0] = '<';
        g[ey][1] = 'P';
        g[ey][2] = '.';
        g[xy][W - 1] = '>';
        g[xy][W - 2] = '.';
        g[xy][W - 3] = '.';
        let start = (1, ey);
        let exit = (W - 1, xy);
        if !flood(&g, start)[exit.1][exit.0] {
            continue;
        }

        let mut taken = vec![start, exit];
        let far = |taken: &[(usize, usize)], p: (usize, usize), d: usize| {
            taken.iter().all(|t| t.0.abs_diff(p.0) + t.1.abs_diff(p.1) > d)
        };
        let spots = |g: &Grid| -> Vec<(usize, usize)> {
            let reach = flood(g, start);
            let mut v = vec![];
            for y in 1..H - 1 {
                for x in 3..W - 3 {
                    if reach[y][x] && matches!(g[y][x], '.' | ',') {
                        v.push((x, y));
                    }
                }
            }
            v
        };
        // Place a solid tile somewhere that keeps the exit reachable.
        let place_solid = |g: &mut Grid, taken: &mut Vec<(usize, usize)>, rng: &mut Rng, ch: char| {
            let mut s = spots(g);
            for _ in 0..30 {
                if s.is_empty() {
                    return None;
                }
                let p = s.swap_remove(rng.range(0, s.len()));
                if !far(taken, p, 3) {
                    continue;
                }
                let old = g[p.1][p.0];
                g[p.1][p.0] = ch;
                if flood(g, start)[exit.1][exit.0] {
                    taken.push(p);
                    return Some(p);
                }
                g[p.1][p.0] = old;
            }
            None
        };

        if idx % 5 == 0 && !sp.hidden && a < AREAS.len() {
            place_solid(&mut g, &mut taken, rng, 'S');
        }
        let mut npcs = vec![];
        let mut encounters = vec![];
        // A boss stands right in front of the exit.
        if let Some(b) = sp.boss {
            g[xy][W - 4] = '.';
            taken.push((W - 4, xy));
            encounters.push(EncounterCfg { x: (W - 4) as i32, y: xy as i32, enemy: b });
        }
        if let Some(stock) = &sp.shop {
            let Some(p) = place_solid(&mut g, &mut taken, rng, '#') else { continue };
            g[p.1][p.0] = '.';
            npcs.push(NpcCfg {
                name: SHOPKEEPERS[a].to_string(),
                x: p.0 as i32,
                y: p.1 as i32,
                color: jitter(rng, area.tint, 0.1),
                lines: vec![format!("Welcome to my little stall! Best prices in {}.", area.name)],
                gives_item: -1,
                shop: stock.clone(),
                quest: None,
                note: false,
            });
        } else if let Some(n) = sp.inscription {
            let Some(p) = place_solid(&mut g, &mut taken, rng, '#') else { continue };
            g[p.1][p.0] = '.';
            npcs.push(NpcCfg {
                name: "Burnt inscription".into(),
                x: p.0 as i32,
                y: p.1 as i32,
                color: [0.9, 0.4, 0.2],
                lines: vec![crate::story::INSCRIPTIONS[n].to_string()],
                gives_item: -1,
                shop: vec![],
                quest: None,
                note: true,
            });
        } else if let Some(n) = sp.note {
            let Some(p) = place_solid(&mut g, &mut taken, rng, '#') else { continue };
            g[p.1][p.0] = '.';
            npcs.push(NpcCfg {
                name: "Old note".into(),
                x: p.0 as i32,
                y: p.1 as i32,
                color: [0.9, 0.85, 0.7],
                lines: vec![crate::story::NOTES[n].to_string()],
                gives_item: -1,
                shop: vec![],
                quest: None,
                note: true,
            });
        } else if sp.hint {
            let Some(p) = place_solid(&mut g, &mut taken, rng, '#') else { continue };
            g[p.1][p.0] = '.';
            npcs.push(NpcCfg {
                name: "Old Whisper".into(),
                x: p.0 as i32,
                y: p.1 as i32,
                color: [0.25, 0.22, 0.3],
                lines: lines(&crate::story::HINT),
                gives_item: -1,
                shop: vec![],
                quest: None,
                note: false,
            });
        } else if rng.chance(0.45) {
            // NPCs aren't map tiles, so test with a temporary wall then clear it.
            if let Some(p) = place_solid(&mut g, &mut taken, rng, '#') {
                g[p.1][p.0] = '.';
                let mut lines = vec![rng.pick(&area.lore).to_string(), rng.pick(&GENERAL_LORE).to_string()];
                let gives = rng.chance(0.5);
                if gives {
                    lines.push("Here, take this. You'll need it more than me.".into());
                }
                npcs.push(NpcCfg {
                    name: rng.pick(&NPC_NAMES).to_string(),
                    x: p.0 as i32,
                    y: p.1 as i32,
                    color: [rng.f(0.3, 1.0), rng.f(0.3, 1.0), rng.f(0.3, 1.0)].map(round2),
                    lines,
                    gives_item: if gives { area.item as i32 } else { -1 },
                    shop: vec![],
                    quest: None,
                    note: false,
                });
            }
        }
        let count = if enemies.is_empty() { 0 } else if sp.boss.is_some() { rng.range(0, 2) } else { rng.range(1, 4) };
        let base = encounters.len();
        let mut s = spots(&g);
        while encounters.len() - base < count && !s.is_empty() {
            let p = s.swap_remove(rng.range(0, s.len()));
            if far(&taken, p, 3) {
                taken.push(p);
                encounters.push(EncounterCfg { x: p.0 as i32, y: p.1 as i32, enemy: *rng.pick(enemies) });
            }
        }

        if sp.hidden {
            // the way back is a glowing passage; there's no way forward
            for row in g.iter_mut() {
                for c in row.iter_mut() {
                    *c = match *c {
                        '<' => 'R',
                        '>' => '#',
                        c => c,
                    };
                }
            }
        }
        return RoomCfg {
            name,
            floor_color,
            map: g.into_iter().map(|r| r.into_iter().collect()).collect(),
            npcs,
            encounters,
            secret_to: None,
            hidden_from: None,
            underworld: false,
        };
    }

    // Fallback: an open room (practically never reached).
    let mut map = vec!["#".repeat(W)];
    map.push(format!("<P{}>", ".".repeat(W - 3)));
    for _ in 0..H - 3 {
        map.push(format!("#{}#", ".".repeat(W - 2)));
    }
    map.push("#".repeat(W));
    RoomCfg { name, floor_color, map, npcs: vec![], encounters: vec![], secret_to: None, hidden_from: None, underworld: false }
}

// ----------------------------------------------------------------- build ---

/// `handmade` = [first room, Glasswater Bridge, throne room].
pub fn generate(d: &mut GameData, handmade: Vec<RoomCfg>) {
    let mut rng = Rng(0x5EED_57A2_1E55_0001);

    // Items: 0-9 food, 10-19 weapons, 20-29 armor (one of each per area).
    d.items.extend([
        food("Frost Pop", "Cold enough to make your teeth sing.", 30.0),
        food("Sun Cake", "Grown, not baked.", 45.0),
        food("Cog Cookie", "Crunchy. Mostly edible.", 55.0),
        food("Bog Brew", "Tastes like a color.", 65.0),
        food("Comet Crisp", "Still smoking slightly.", 80.0),
        food("Starlight Tart", "Glows on the way down.", 100.0),
    ]);
    for (a, (n, desc, atk)) in WEAPONS.iter().enumerate() {
        d.items.push(ItemCfg {
            name: n.to_string(),
            desc: desc.to_string(),
            kind: 1,
            atk: *atk,
            price: 15.0 + a as f32 * 22.0,
            ..Default::default()
        });
    }
    for (a, (n, desc, def)) in ARMORS.iter().enumerate() {
        d.items.push(ItemCfg {
            name: n.to_string(),
            desc: desc.to_string(),
            kind: 2,
            def: *def,
            price: 12.0 + a as f32 * 20.0,
            ..Default::default()
        });
    }
    // 30-34 quest rewards, 35-44 superboss rewards (accessories), 45-46 battle items
    for (n, desc, effect, power) in ACCESSORIES {
        d.items.push(ItemCfg { name: n.into(), desc: desc.into(), kind: 3, effect, power, price: 0.0, ..Default::default() });
    }
    d.items.push(ItemCfg { name: "Smoke Puff".into(), desc: "Poof! Escapes a normal battle.".into(), effect: 7, price: 30.0, ..Default::default() });
    d.items.push(ItemCfg { name: "Star Shield".into(), desc: "Blocks the next 3 hits in a battle.".into(), effect: 8, power: 3.0, price: 60.0, ..Default::default() });

    // Handmade enemies: 0-1 live in area 0, 2-3 in area 1, 4 is the final boss.
    let mut used: HashSet<String> = d.enemies.iter().map(|e| e.name.clone()).collect();
    let mut per_area: Vec<Vec<usize>> = vec![vec![]; AREAS.len()];
    per_area[0] = vec![0, 1];
    per_area[1] = vec![2, 3];
    for (a, list) in per_area.iter_mut().enumerate() {
        let target = if a == AREAS.len() - 1 { 9 } else { 10 };
        while list.len() < target {
            let e = gen_enemy(a, list.len(), &mut rng, &mut used);
            list.push(d.enemies.len());
            d.enemies.push(e);
        }
    }
    // Fiery and swampy creatures poison you; icy ones slow you down.
    for (a, list) in per_area.iter().enumerate() {
        let status = match a {
            2 | 7 => 1,
            4 => 2,
            _ => 0,
        };
        for &i in list {
            if i >= 5 {
                d.enemies[i].status = status;
            }
        }
    }
    // One boss guarding the end of each area (the last area has the Warden).
    let mut bosses = vec![];
    for a in 0..AREAS.len() - 1 {
        bosses.push(d.enemies.len());
        d.enemies.push(make_boss(a));
    }
    // A hidden superboss in every area.
    let mut supers = vec![];
    for a in 0..AREAS.len() {
        supers.push(d.enemies.len());
        d.enemies.push(make_super(a));
    }

    let mut hm = handmade.into_iter();
    let (mut first, mut glass, mut throne) = (hm.next(), hm.next(), hm.next());
    for idx in 0..ROOM_COUNT {
        let a = idx / 10;
        let room = match idx {
            0 => first.take(),
            10 => glass.take(),
            i if i == ROOM_COUNT - 1 => throne.take(),
            _ => None,
        };
        let mut sp = Special::default();
        if idx % 10 == 9 && a < AREAS.len() - 1 {
            sp.boss = Some(bosses[a]);
        }
        sp.hint = idx == ROOM_COUNT - 2;
        if idx % 10 == 3 {
            let prev_food = if a == 0 { 1 } else { AREAS[a - 1].item };
            let mut stock = vec![10 + a, 20 + a, AREAS[a].item, prev_food, 45];
            if a >= 3 {
                stock.push(46);
            }
            sp.shop = Some(stock);
        }
        d.rooms.push(room.unwrap_or_else(|| gen_room(idx, a, &per_area[a], &sp, &mut rng)));
    }

    // Ten hidden rooms (100-109), each behind a shimmering wall in its area,
    // with a superboss and one of Marrow's notes.
    for a in 0..AREAS.len() {
        let sp = Special { boss: Some(supers[a]), note: Some(a), hidden: true, ..Default::default() };
        let mut r = gen_room(100 + a, a, &[], &sp, &mut rng);
        r.hidden_from = Some(a * 10 + 6);
        d.rooms.push(r);
        let from = &mut d.rooms[a * 10 + 6];
        if let Some((x, _)) = secret_spot(from) {
            set_tile(from, x, 0, 'H');
            from.secret_to = Some(100 + a);
        }
    }

    // Star fragments: two in each area, one in each hidden room.
    for a in 0..AREAS.len() {
        for idx in [a * 10 + 2, a * 10 + 7, 100 + a] {
            if let Some((x, y)) = free_spot(&d.rooms[idx], &mut rng) {
                set_tile(&mut d.rooms[idx], x, y, '*');
            }
        }
    }

    // Side quests: one quest-giver in the second room of each area.
    for (a, q) in crate::story::QUESTS.iter().enumerate() {
        let target = match q.kind {
            1 => bosses.get(q.target).copied().unwrap_or(0),
            2 => 100 + q.target,
            _ => q.target,
        };
        d.quests.push(QuestCfg {
            name: q.name.into(),
            kind: q.kind,
            target,
            count: q.count,
            offer: lines(q.offer),
            reminder: q.reminder.into(),
            done: lines(q.done),
            reward_gold: q.gold,
            reward_item: q.reward.map_or(-1, |i| 30 + i as i32),
        });
        let room = a * 10 + 1;
        if let Some((x, y)) = free_spot(&d.rooms[room], &mut rng) {
            d.rooms[room].npcs.push(NpcCfg {
                name: q.giver.into(),
                x,
                y,
                color: jitter(&mut rng, AREAS[a].tint, 0.2),
                lines: vec![],
                gives_item: -1,
                shop: vec![],
                quest: Some(a),
                note: false,
            });
        }
    }

    // The Underworld (rooms 110-114): four burning rooms, then the throne.
    // Only reachable with the abyss key that Marrow almost never drops.
    let mut uw = vec![];
    for j in 0..5 {
        uw.push(d.enemies.len());
        let mut e = gen_enemy(10, j, &mut rng, &mut used);
        e.status = 1;
        d.enemies.push(e);
    }
    let demon = d.enemies.len();
    d.enemies.push(crate::story::demon_king());
    for k in 0..4 {
        let sp = Special { inscription: Some(k), ..Default::default() };
        let mut r = gen_room(110 + k, 10, &uw, &sp, &mut rng);
        r.name = format!("The Underworld {}", k + 1);
        r.underworld = true;
        if k == 0 {
            // no way back up
            for row in r.map.iter_mut() {
                *row = row.replace('<', "#");
            }
        }
        d.rooms.push(r);
    }
    d.rooms.push(RoomCfg {
        name: "The Burning Throne".into(),
        floor_color: [0.2, 0.04, 0.03],
        map: THRONE.iter().map(|s| s.to_string()).collect(),
        npcs: vec![],
        encounters: vec![EncounterCfg { x: 12, y: 6, enemy: demon }],
        secret_to: None,
        hidden_from: None,
        underworld: true,
    });

    // Samiel waits in the hall before the Warden (only on a violent run).
    let samiel = d.enemies.len();
    d.enemies.push(crate::story::samiel());
    d.rooms[ROOM_COUNT - 1].encounters.push(EncounterCfg { x: 3, y: 10, enemy: samiel });

    d.story = crate::story::beats();
    d.endings = crate::story::endings();
}

/// The Demon King's room.
const THRONE: [&str; 14] = [
    "####################",
    "#~~~~~~~....~~~~~~~#",
    "#~~~~~..........~~~#",
    "#~~~..#......#...~~#",
    "#~~..............~~#",
    "#~...#........#...~#",
    "<P.................#",
    "#~...#........#...~#",
    "#~~..............~~#",
    "#~~~..#......#...~~#",
    "#~~~~~..........~~~#",
    "#~~~~~~~....~~~~~~~#",
    "#~~~~~~~~~~~~~~~~~~#",
    "####################",
];

/// Number of star fragments placed in the world.
pub fn fragment_count(d: &GameData) -> usize {
    d.rooms.iter().map(|r| r.map.iter().map(|l| l.matches('*').count()).sum::<usize>()).sum()
}

fn set_tile(r: &mut RoomCfg, x: i32, y: i32, ch: char) {
    if let Some(row) = r.map.get_mut(y as usize) {
        let mut cs: Vec<char> = row.chars().collect();
        if let Some(c) = cs.get_mut(x as usize) {
            *c = ch;
        }
        *row = cs.into_iter().collect();
    }
}

fn grid(r: &RoomCfg) -> Grid {
    let mut g: Grid = r.map.iter().map(|l| l.chars().collect()).collect();
    for row in g.iter_mut() {
        row.resize(W, '#');
    }
    g.resize(H, vec!['#'; W]);
    g
}

fn reach_count(g: &Grid, start: (usize, usize)) -> usize {
    flood(g, start).iter().flatten().filter(|&&b| b).count()
}

/// A wall tile on the top edge with reachable floor right below it.
fn secret_spot(r: &RoomCfg) -> Option<(i32, i32)> {
    let g = grid(r);
    let (px, py) = r.find('P')?;
    let reach = flood(&g, (px as usize, py as usize));
    (4..W - 4).find(|&x| g[0][x] == '#' && reach[1][x] && matches!(g[1][x], '.' | ',')).map(|x| (x as i32, 0))
}

/// A free floor tile where an NPC or item won't block any path: every tile
/// reachable before is still reachable with this one blocked.
fn free_spot(r: &RoomCfg, rng: &mut Rng) -> Option<(i32, i32)> {
    let g = grid(r);
    let (px, py) = r.find('P')?;
    let start = (px as usize, py as usize);
    let reach = flood(&g, start);
    let before = reach_count(&g, start);
    let busy = |x: i32, y: i32| {
        r.npcs.iter().any(|n| (n.x - x).abs() + (n.y - y).abs() <= 1)
            || r.encounters.iter().any(|e| (e.x - x).abs() + (e.y - y).abs() <= 1)
    };
    let mut spots = vec![];
    for y in 1..H - 1 {
        for x in 3..W - 3 {
            if reach[y][x] && matches!(g[y][x], '.' | ',') && !busy(x as i32, y as i32) {
                spots.push((x, y));
            }
        }
    }
    for _ in 0..40 {
        if spots.is_empty() {
            return None;
        }
        let (x, y) = spots.swap_remove(rng.range(0, spots.len()));
        let mut t = g.clone();
        t[y][x] = '#';
        if reach_count(&t, start) == before - 1 {
            return Some((x as i32, y as i32));
        }
    }
    None
}

/// (name, description, effect, power) for the 15 accessories.
const ACCESSORIES: [(&str, &str, usize, f32); 15] = [
    ("Lucky Pebble", "Gold seems to find you.", 5, 0.5),
    ("Moth Wing", "Light as a breath.", 2, 0.1),
    ("Warm Scarf", "Heals you a little after each attack.", 4, 2.0),
    ("Glass Bell", "Creatures like its ring.", 3, 10.0),
    ("Bone Charm", "A little longer to recover after a hit.", 1, 0.2),
    ("Moss Heart", "Heals you after each attack.", 4, 4.0),
    ("Pearl of Calm", "Everyone feels calmer near you.", 3, 15.0),
    ("Forge Ember", "Longer recovery after a hit.", 1, 0.3),
    ("Blank Page", "Your spark moves much faster.", 2, 0.25),
    ("Rime Fang", "Blocks the first hit of each attack.", 6, 1.0),
    ("Eternal Petal", "Heals you well after each attack.", 4, 7.0),
    ("Sovereign Cog", "Much longer recovery after a hit.", 1, 0.5),
    ("Leviathan Scale", "Blocks the first two hits of each attack.", 6, 2.0),
    ("Remnant Core", "Your spark moves very fast.", 2, 0.35),
    ("Crown of Echoes", "Creatures adore you.", 3, 30.0),
];

fn make_super(a: usize) -> EnemyCfg {
    let b = &crate::story::SUPERS[a];
    let t = a as f32;
    let strs = |v: &[&str]| v.iter().map(|s| s.to_string()).collect::<Vec<_>>();
    EnemyCfg {
        name: b.name.into(),
        flavor: b.flavor.into(),
        spare_text: b.spare_text.into(),
        max_hp: (160.0 + t * 60.0).round(),
        atk: (8.0 + t * 1.2).round(),
        def: (t * 0.8).floor(),
        mercy_needed: 250.0,
        color: b.color,
        size: 64.0,
        shape: b.shape,
        pattern: b.patterns[0],
        patterns: b.patterns.to_vec(),
        bullet_speed: round2(1.25 + t * 0.06),
        bullet_rate: round2(1.3 + t * 0.07),
        xp: (70.0 + t * 30.0).round(),
        gold: (60.0 + t * 25.0).round(),
        is_boss: true,
        ends_game: false,
        abyss: false,
        acts: b.acts.iter().map(|(n, txt)| ActCfg { name: n.to_string(), text: txt.to_string(), mercy: 45.0 }).collect(),
        intro: strs(b.intro),
        after_spare: strs(b.after_spare),
        after_kill: strs(b.after_kill),
        superboss: true,
        music: -1,
        status: 0,
        survive_turns: 0,
        demon: false,
        samiel: false,
    }
}

const SHOPKEEPERS: [&str; 10] = ["Tallow", "Brindle", "Cobb", "Vesper", "Mitten", "Posy", "Ratchet", "Mudge", "Orla", "Gilt"];

const WEAPONS: [(&str, &str, f32); 10] = [
    ("Twig Wand", "A bent stick with big ambitions.", 2.0),
    ("Glass Shard", "Sharp, pretty, slightly cursed.", 4.0),
    ("Ember Rod", "Warm to hold. Hot to be hit by.", 6.0),
    ("Quill Blade", "Mightier than the sword. Also a sword.", 8.0),
    ("Icicle Lance", "Never melts, out of spite.", 10.0),
    ("Thorn Whip", "Rude to everyone.", 12.0),
    ("Cog Hammer", "Goes clunk. Very convincingly.", 15.0),
    ("Reed Spear", "Light, springy, surprisingly pointy.", 18.0),
    ("Comet Edge", "Leaves a sparkly trail.", 21.0),
    ("Dawn Lance", "Glows like the first morning.", 25.0),
];

const ARMORS: [(&str, &str, f32); 10] = [
    ("Moss Cloak", "Soft and slightly damp.", 1.0),
    ("Pearl Bangle", "Shiny enough to distract.", 2.0),
    ("Ash Mantle", "Smells like a campfire.", 3.0),
    ("Bound Tome", "Hold it up. It blocks things.", 4.0),
    ("Frost Vest", "Bullets slide right off.", 5.0),
    ("Petal Mail", "Gentle, but it holds.", 6.0),
    ("Brass Plate", "Polished to a mirror shine.", 7.0),
    ("Bog Boots", "Squelch with confidence.", 8.0),
    ("Nova Charm", "Hums when danger is near.", 10.0),
    ("Warden's Ward", "Heavy with old promises.", 12.0),
];

fn make_boss(a: usize) -> EnemyCfg {
    let b = &crate::story::BOSSES[a];
    let t = a as f32;
    let strs = |v: &[&str]| v.iter().map(|s| s.to_string()).collect::<Vec<_>>();
    EnemyCfg {
        name: b.name.into(),
        flavor: b.flavor.into(),
        spare_text: b.spare_text.into(),
        max_hp: (80.0 + t * 30.0).round(),
        atk: (5.0 + t * 0.8).round(),
        def: (t * 0.6).floor(),
        mercy_needed: 150.0,
        color: b.color,
        size: 62.0,
        shape: b.shape,
        pattern: b.patterns[0],
        patterns: b.patterns.to_vec(),
        bullet_speed: round2(1.0 + t * 0.05),
        bullet_rate: round2(1.0 + t * 0.06),
        xp: (30.0 + t * 15.0).round(),
        gold: (25.0 + t * 12.0).round(),
        is_boss: true,
        ends_game: false,
        abyss: false,
        acts: b.acts.iter().map(|(n, txt)| ActCfg { name: n.to_string(), text: txt.to_string(), mercy: 55.0 }).collect(),
        intro: strs(b.intro),
        after_spare: strs(b.after_spare),
        after_kill: strs(b.after_kill),
        superboss: false,
        music: a as i32,
        status: 0,
        survive_turns: 0,
        demon: false,
        samiel: false,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn old_game_data_counts_as_out_of_date() {
        // game.json files from before content versioning have no version
        let old: GameData = serde_json::from_str(r#"{"title": "STARLIT HOLLOW"}"#).unwrap();
        assert_eq!(old.content_version, 0);
        assert!(old.content_version < CONTENT_VERSION);
        assert_eq!(GameData::default().content_version, CONTENT_VERSION);
    }

    #[test]
    fn world_is_big_and_walkable() {
        let d = GameData::default();
        assert_eq!(d.rooms.len(), 115, "100 rooms + 10 hidden rooms + 5 Underworld rooms");
        assert_eq!(d.enemies.iter().filter(|e| !e.is_boss).count(), 104);
        assert_eq!(d.enemies.iter().filter(|e| e.demon).count(), 1);
        assert!(d.rooms[110..].iter().all(|r| r.underworld));
        assert!(d.rooms[114].encounters.iter().any(|e| d.enemies[e.enemy].demon));
        assert!(!d.rooms[110].map.iter().any(|l| l.contains('<')), "no way back up");
        let names: HashSet<_> = d.enemies.iter().map(|e| &e.name).collect();
        assert_eq!(names.len(), d.enemies.len(), "enemy names must be unique");
        assert_eq!(d.enemies.iter().filter(|e| e.is_boss && !e.superboss && !e.demon && !e.samiel).count(), 10);
        assert_eq!(d.enemies.iter().filter(|e| e.samiel).count(), 1);
        assert!(d.rooms[99].encounters.iter().any(|e| d.enemies[e.enemy].samiel), "Samiel guards the hall");
        assert_eq!(d.enemies.iter().filter(|e| e.superboss).count(), 10);
        assert_eq!(d.enemies.iter().filter(|e| e.ends_game).count(), 1);
        assert_eq!(d.items.len(), 47);
        assert_eq!(d.endings.len(), 9);
        assert_eq!(d.quests.len(), 10);
        assert_eq!(fragment_count(&d), 30);
        assert!(d.rooms[98].npcs.iter().any(|n| n.name == "Old Whisper"), "hint npc");
        for a in 0..10 {
            if a < 9 {
                let r = &d.rooms[a * 10 + 9];
                assert!(r.encounters.iter().any(|e| d.enemies[e.enemy].is_boss), "area {a} boss room");
            }
            let shop = &d.rooms[a * 10 + 3];
            assert!(shop.npcs.iter().any(|n| !n.shop.is_empty()), "area {a} shop");
            assert!(d.rooms[a * 10 + 1].npcs.iter().any(|n| n.quest == Some(a)), "area {a} quest giver");
            assert_eq!(d.rooms[a * 10 + 6].secret_to, Some(100 + a), "area {a} secret passage");
            let hidden = &d.rooms[100 + a];
            assert_eq!(hidden.hidden_from, Some(a * 10 + 6));
            assert!(hidden.encounters.iter().any(|e| d.enemies[e.enemy].superboss), "area {a} superboss");
            assert!(hidden.npcs.iter().any(|n| n.note), "area {a} note");
        }
        for q in &d.quests {
            match q.kind {
                0 => assert!(q.target < d.items.len()),
                1 => assert!(d.enemies[q.target].is_boss),
                2 => assert!(q.target >= 100 && q.target < d.rooms.len()),
                _ => {}
            }
        }

        for (i, r) in d.rooms.iter().enumerate() {
            let g: Grid = r.map.iter().map(|row| row.chars().collect()).collect();
            assert_eq!(g.len(), H, "room {i}");
            assert!(g.iter().all(|row| row.len() == W), "room {i} width");
            let (px, py) = r.find('P').unwrap_or_else(|| panic!("room {i} has no spawn"));
            let mut blocked = g.clone();
            // NPCs block the way, so make sure everything is still reachable around them
            for n in &r.npcs {
                blocked[n.y as usize][n.x as usize] = '#';
            }
            let reach = flood(&blocked, (px as usize, py as usize));
            let can_reach = |x: i32, y: i32| {
                [(0, 0), (0, 1), (1, 0), (-1, 0), (0, -1)].iter().any(|(dx, dy)| {
                    let (nx, ny) = (x + dx, y + dy);
                    nx >= 0 && ny >= 0 && (nx as usize) < W && (ny as usize) < H && reach[ny as usize][nx as usize]
                })
            };
            if i + 1 < 100 || (110..114).contains(&i) {
                let (ex, ey) = r.find('>').unwrap_or_else(|| panic!("room {i} has no exit"));
                assert!(reach[ey as usize][ex as usize], "room {i} exit unreachable");
            }
            for (y, row) in g.iter().enumerate() {
                for (x, &c) in row.iter().enumerate() {
                    if matches!(c, '*' | 'R') {
                        assert!(reach[y][x], "room {i}: {c} at {x},{y} unreachable");
                    }
                    if matches!(c, 'H' | 'S') {
                        assert!(can_reach(x as i32, y as i32), "room {i}: {c} at {x},{y} unreachable");
                    }
                }
            }
            for e in &r.encounters {
                assert!(e.enemy < d.enemies.len());
                assert!(!solid(r.tile(e.x, e.y)), "room {i} encounter in a wall");
            }
            for n in &r.npcs {
                assert!(!solid(r.tile(n.x, n.y)), "room {i} npc in a wall");
                assert!(can_reach(n.x, n.y), "room {i} npc {} unreachable", n.name);
                assert!(n.gives_item < d.items.len() as i32);
                assert!(n.shop.iter().all(|&i| i < d.items.len()));
            }
        }
    }
}
