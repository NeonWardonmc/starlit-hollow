//! Builds the full 100-room, 100-enemy world from a few handmade pieces plus
//! seeded generation. The seed is fixed, so everyone gets the same world, and
//! everything generated here lands in `game.json` where it can be edited.

use crate::data::*;
use std::collections::{HashSet, VecDeque};

pub const ROOM_COUNT: usize = 100;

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

fn dims(g: &Grid) -> (usize, usize) {
    (g.first().map_or(0, |r| r.len()), g.len())
}

fn to_grid(r: &RoomCfg) -> Grid {
    r.map.iter().map(|l| l.chars().collect()).collect()
}

/// Flood fill from `start`; returns the set of walkable tiles reached.
fn flood(g: &Grid, start: (usize, usize)) -> Vec<Vec<bool>> {
    let (w, h) = dims(g);
    let mut seen = vec![vec![false; w]; h];
    if start.0 >= w || start.1 >= h {
        return seen;
    }
    let mut q = VecDeque::from([start]);
    seen[start.1][start.0] = true;
    while let Some((x, y)) = q.pop_front() {
        for (dx, dy) in [(0i32, 1i32), (0, -1), (1, 0), (-1, 0)] {
            let (nx, ny) = (x as i32 + dx, y as i32 + dy);
            if nx < 0 || ny < 0 || nx >= w as i32 || ny >= h as i32 {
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
    let (w, h) = dims(g);
    if w < 7 || h < 5 {
        return;
    }
    let cx = rng.range(2, w - 2) as i32;
    let cy = rng.range(2, h - 2) as i32;
    let rx = rng.range(1, 4) as i32;
    let ry = rng.range(1, 3) as i32;
    for y in cy - ry..=cy + ry {
        for x in cx - rx..=cx + rx {
            if x < 1 || y < 1 || x >= w as i32 - 1 || y >= h as i32 - 1 {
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

// --------------------------------------------------------------- layout ---
//
// The rooms sit side by side in one world. Rooms that touch can share a
// doorway: a gap in both outer walls, lined up, that you simply walk
// through. Each area grows from its first room like a branching tree, and
// the only way on to the next area is the gate in its boss room.

/// Which edge of a room a doorway is in.
#[derive(Clone, Copy, PartialEq, Debug)]
enum Side {
    Left,
    Right,
    Up,
    Down,
}

impl Side {
    fn opposite(self) -> Side {
        match self {
            Side::Left => Side::Right,
            Side::Right => Side::Left,
            Side::Up => Side::Down,
            Side::Down => Side::Up,
        }
    }
    /// One step into the room from a doorway in this edge.
    fn inward(self) -> (i32, i32) {
        match self {
            Side::Left => (1, 0),
            Side::Right => (-1, 0),
            Side::Up => (0, 1),
            Side::Down => (0, -1),
        }
    }
}

/// A doorway in a room's outer wall.
#[derive(Clone, Debug)]
struct Opening {
    side: Side,
    /// the gap's tiles in the room's own coordinates (all in the outer wall)
    tiles: Vec<(usize, usize)>,
    /// the way in from the previous room (you appear just inside it)
    entry: bool,
    /// barred while the area's boss is still here
    gate: bool,
}

impl Opening {
    /// The floor tile just inside the middle of the doorway.
    fn inner(&self) -> (usize, usize) {
        let (x, y) = self.tiles[self.tiles.len() / 2];
        let (dx, dy) = self.side.inward();
        ((x as i32 + dx) as usize, (y as i32 + dy) as usize)
    }
}

/// Where a room sits in the world (top-left tile), its size, and its doorways.
#[derive(Clone)]
struct Slot {
    pos: (i32, i32),
    size: (usize, usize),
    openings: Vec<Opening>,
}

impl Slot {
    fn overlaps(&self, pos: (i32, i32), size: (usize, usize)) -> bool {
        let (ax, ay, aw, ah) = (self.pos.0, self.pos.1, self.size.0 as i32, self.size.1 as i32);
        let (bx, by, bw, bh) = (pos.0, pos.1, size.0 as i32, size.1 as i32);
        ax < bx + bw && bx < ax + aw && ay < by + bh && by < ay + ah
    }
}

/// Room shapes (width, height): halls, long corridors, tall shafts, chambers.
const ROOM_SHAPES: [(usize, usize); 9] = [(20, 14), (20, 14), (30, 14), (34, 9), (12, 22), (26, 20), (16, 11), (9, 26), (24, 16)];
/// Boss rooms are roomy arenas.
const BOSS_SHAPES: [(usize, usize); 3] = [(20, 14), (30, 14), (26, 20)];

/// The handmade rooms keep their own doorways: (side, tile along that edge).
fn fixed_door(idx: usize, side: Side) -> Option<usize> {
    match (idx, side) {
        (0, Side::Right) => Some(10),
        (10, Side::Left) => Some(4),
        (10, Side::Right) => Some(10),
        (i, Side::Left) if i == ROOM_COUNT - 1 => Some(10),
        (114, Side::Left) => Some(6),
        _ => None,
    }
}

fn is_handmade(idx: usize) -> bool {
    matches!(idx, 0 | 10 | 114) || idx == ROOM_COUNT - 1
}

/// The four sides in a random order, mostly onward (right), often up or down.
fn shuffled_sides(rng: &mut Rng) -> Vec<Side> {
    let mut v: Vec<(f32, Side)> = [(4.0, Side::Right), (3.0, Side::Down), (3.0, Side::Up), (1.5, Side::Left)]
        .iter()
        .map(|&(w, s)| (rng.f(0.001, 1.0).powf(1.0 / w), s))
        .collect();
    v.sort_by(|a, b| b.0.total_cmp(&a.0));
    v.into_iter().map(|(_, s)| s).collect()
}

/// Tries to put a room of `size` against `side` of room `parent`, joined by a
/// doorway. `pfix`/`cfix` pin the doorway to a tile along the edge (for the
/// handmade rooms). Returns the new room's slot and the parent's doorway.
#[allow(clippy::too_many_arguments)]
fn attach(
    rng: &mut Rng,
    slots: &[Option<Slot>],
    parent: usize,
    size: (usize, usize),
    side: Side,
    pfix: Option<usize>,
    cfix: Option<usize>,
    gate: bool,
) -> Option<(Slot, Opening)> {
    let p = slots[parent].as_ref()?;
    let (pw, ph) = (p.size.0 as i32, p.size.1 as i32);
    let (cw, ch) = (size.0 as i32, size.1 as i32);
    let along_y = matches!(side, Side::Left | Side::Right);
    // the doorway runs along this axis: where each room starts on it, and how long it is
    let (pa, plen, clen) = if along_y { (p.pos.1, ph, ch) } else { (p.pos.0, pw, cw) };
    let pick = |rng: &mut Rng, lo: i32, hi: i32| lo + rng.range(0, (hi - lo + 1) as usize) as i32;
    let width = if pfix.is_some() || cfix.is_some() {
        1
    } else if plen.min(clen) >= 12 && rng.chance(0.4) {
        3
    } else {
        2
    };
    // first doorway tile (world coordinate along the edge) and where the new room starts
    let (door, ca) = match (pfix, cfix) {
        (Some(pf), Some(cf)) => (pa + pf as i32, pa + pf as i32 - cf as i32),
        (Some(pf), None) => {
            let d = pa + pf as i32;
            let (lo, hi) = (d - (clen - 2), d - 1);
            if lo > hi {
                return None;
            }
            (d, pick(rng, lo, hi))
        }
        (None, Some(cf)) => {
            let (lo, hi) = (pa + 1, pa + plen - 2);
            if lo > hi {
                return None;
            }
            let d = pick(rng, lo, hi);
            (d, d - cf as i32)
        }
        (None, None) => {
            let (lo, hi) = (pa + 1, pa + plen - 1 - width);
            if lo > hi {
                return None;
            }
            let d = pick(rng, lo, hi);
            let (clo, chi) = (d + width + 1 - clen, d - 1);
            if clo > chi {
                return None;
            }
            (d, pick(rng, clo, chi))
        }
    };
    // never in a corner: every doorway tile is on both rooms' straight walls
    for t in door..door + width {
        if t < pa + 1 || t > pa + plen - 2 || t < ca + 1 || t > ca + clen - 2 {
            return None;
        }
    }
    let pos = match side {
        Side::Right => (p.pos.0 + pw, ca),
        Side::Left => (p.pos.0 - cw, ca),
        Side::Down => (ca, p.pos.1 + ph),
        Side::Up => (ca, p.pos.1 - ch),
    };
    if slots.iter().flatten().any(|s| s.overlaps(pos, size)) {
        return None;
    }
    let edge = |side: Side, w: i32, h: i32, origin: (i32, i32)| -> Vec<(usize, usize)> {
        (door..door + width)
            .map(|t| {
                let (x, y) = match side {
                    Side::Left => (0, t - origin.1),
                    Side::Right => (w - 1, t - origin.1),
                    Side::Up => (t - origin.0, 0),
                    Side::Down => (t - origin.0, h - 1),
                };
                (x as usize, y as usize)
            })
            .collect()
    };
    let mine = Opening { side, tiles: edge(side, pw, ph, p.pos), entry: false, gate };
    // keep doorways apart, so each one leads to exactly one place
    let clash = p.openings.iter().any(|o| {
        o.tiles.iter().any(|a| mine.tiles.iter().any(|b| a.0.abs_diff(b.0) + a.1.abs_diff(b.1) <= 2))
    });
    if clash {
        return None;
    }
    let theirs = Opening { side: side.opposite(), tiles: edge(side.opposite(), cw, ch, pos), entry: true, gate: false };
    Some((Slot { pos, size, openings: vec![theirs] }, mine))
}

/// Places rooms `first..first+sizes.len()` as one connected world.
/// `parent_of` picks candidate parents for each room (None = the first room).
fn layout(rng: &mut Rng, first: usize, sizes: &[(usize, usize)], areas: bool) -> Vec<Slot> {
    'attempt: for _ in 0..400 {
        let n = sizes.len();
        let mut slots: Vec<Option<Slot>> = vec![None; n];
        slots[0] = Some(Slot { pos: (0, 0), size: sizes[0], openings: vec![] });
        for i in 1..n {
            let idx = first + i;
            let k = idx % 10;
            // the first room of an area hangs off the previous boss room's gate;
            // handmade rooms join at their own doorways
            let forced = !areas || k == 0 || is_handmade(idx) || is_handmade(idx - 1);
            let mut placed = None;
            'tries: for t in 0..10 {
                let parent = if forced || (t == 0 && rng.chance(0.55)) {
                    i - 1
                } else {
                    let a = idx / 10 * 10;
                    let opts: Vec<usize> = (a..idx).filter(|&r| !is_handmade(r) && r % 10 != 9).map(|r| r - first).collect();
                    if opts.is_empty() { i - 1 } else { *rng.pick(&opts) }
                };
                let pidx = first + parent;
                let pinned = forced && (fixed_door(pidx, Side::Right).is_some() || fixed_door(idx, Side::Left).is_some());
                let sides = if pinned { vec![Side::Right] } else { shuffled_sides(rng) };
                for side in sides {
                    for _ in 0..4 {
                        let pfix = fixed_door(pidx, side);
                        let cfix = fixed_door(idx, side.opposite());
                        let gate = areas && k == 0;
                        if let Some(r) = attach(rng, &slots, parent, sizes[i], side, pfix, cfix, gate) {
                            placed = Some((parent, r));
                            break 'tries;
                        }
                    }
                }
            }
            let Some((parent, (slot, door))) = placed else { continue 'attempt };
            if let Some(p) = slots[parent].as_mut() {
                p.openings.push(door);
            }
            slots[i] = Some(slot);
        }
        return slots.into_iter().flatten().collect();
    }
    panic!("couldn't lay out the world");
}

/// Every doorway out of room `i`: (border tile, (room it leads to, tile you
/// step onto there)). Rooms connect where a walkable gap in one room's outer
/// wall meets a walkable gap in the next room's wall.
pub fn doorways(rooms: &[RoomCfg], i: usize) -> Vec<((i32, i32), (usize, i32, i32))> {
    let Some(r) = rooms.get(i) else { return vec![] };
    let Some([ox, oy]) = r.pos else { return vec![] };
    let (w, h) = (r.width(), r.height());
    let mut out = vec![];
    for y in 0..h {
        for x in 0..w {
            let edge = x == 0 || y == 0 || x == w - 1 || y == h - 1;
            let c = r.tile(x, y);
            if !edge || solid(c) || matches!(c, 'H' | 'R' | '<' | '>') {
                continue;
            }
            let (dx, dy) = if x == 0 {
                (-1, 0)
            } else if x == w - 1 {
                (1, 0)
            } else if y == 0 {
                (0, -1)
            } else {
                (0, 1)
            };
            let (wx, wy) = (ox + x + dx, oy + y + dy);
            let to = rooms.iter().enumerate().find_map(|(j, n)| {
                let [nx, ny] = n.pos?;
                let (lx, ly) = (wx - nx, wy - ny);
                (j != i
                    && n.underworld == r.underworld
                    && lx >= 0
                    && ly >= 0
                    && lx < n.width()
                    && ly < n.height()
                    && !solid(n.tile(lx, ly)))
                .then_some((j, lx, ly))
            });
            if let Some(t) = to {
                out.push(((x, y), t));
            }
        }
    }
    out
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
    /// a hidden room: no lantern, and a glowing way back instead of doorways
    hidden: bool,
    /// words burned into an Underworld wall
    inscription: Option<usize>,
}

fn gen_room(idx: usize, a: usize, enemies: &[usize], sp: &Special, rng: &mut Rng, size: (usize, usize), openings: &[Opening]) -> RoomCfg {
    let area = area(a);
    let name = if sp.hidden { format!("Hidden {}", area.name) } else { format!("{} {}", area.name, idx % 10 + 1) };
    let floor_color = jitter(rng, area.floor, 0.02);
    let (w, h) = size;
    // a standard room is 20 x 14; bigger rooms get more of everything
    let fill = (w * h) as f32 / 280.0;

    for attempt in 0..120 {
        let thin = attempt > 50;
        let mut g: Grid = vec![vec!['.'; w]; h];
        for x in 0..w {
            g[0][x] = '#';
            g[h - 1][x] = '#';
        }
        for row in g.iter_mut() {
            row[0] = '#';
            row[w - 1] = '#';
        }
        let scale = |n: usize| {
            let v = (n as f32 * fill).round() as usize;
            if thin { v / 2 } else { v }
        };
        for _ in 0..scale(area.water) {
            blob(&mut g, rng, '~', true);
        }
        for _ in 0..scale(area.trees) {
            let (x, y) = (rng.range(2, w - 2), rng.range(1, h - 1));
            for _ in 0..rng.range(1, 4) {
                let tx = (x + rng.range(0, 3)).min(w - 2);
                let ty = (y + rng.range(0, 2)).min(h - 2);
                g[ty][tx] = 'T';
            }
        }
        if w >= 8 && h >= 6 {
            for _ in 0..scale(area.pillars) {
                let (x, y) = (rng.range(3, w - 4), rng.range(2, h - 3));
                g[y][x] = '#';
                if rng.chance(0.4) {
                    g[y + 1][x] = '#';
                    g[y][x + 1] = '#';
                    g[y + 1][x + 1] = '#';
                }
            }
        }
        for _ in 0..scale(area.grass) {
            blob(&mut g, rng, ',', true);
        }
        // big rooms lose a corner or two, for L and T shapes
        if w >= 24 || h >= 18 {
            for _ in 0..2 {
                if rng.chance(0.45) {
                    let cw = rng.range(w / 5, w / 3 + 1).max(2);
                    let chh = rng.range(h / 5, h / 3 + 1).max(2);
                    let (x0, y0) = match rng.range(0, 4) {
                        0 => (1, 1),
                        1 => (w - 1 - cw, 1),
                        2 => (1, h - 1 - chh),
                        _ => (w - 1 - cw, h - 1 - chh),
                    };
                    for row in g.iter_mut().skip(y0).take(chh) {
                        for c in row.iter_mut().skip(x0).take(cw) {
                            *c = '#';
                        }
                    }
                }
            }
        }

        // the doorways, with clear ground just inside them
        let mut need = vec![];
        for o in openings {
            let (dx, dy) = o.side.inward();
            for &(x, y) in &o.tiles {
                g[y][x] = if o.gate { 'G' } else { '.' };
                for k in 1..=2 {
                    let (ix, iy) = (x as i32 + dx * k, y as i32 + dy * k);
                    if ix > 0 && iy > 0 && (ix as usize) < w - 1 && (iy as usize) < h - 1 {
                        g[iy as usize][ix as usize] = '.';
                    }
                }
            }
            need.push(o.inner());
        }
        let start = if sp.hidden {
            // the glowing way back, in the left wall
            let ry = rng.range(2, h - 2);
            g[ry][0] = 'R';
            g[ry][1] = 'P';
            g[ry][2] = '.';
            (1, ry)
        } else if let Some(e) = openings.iter().find(|o| o.entry) {
            let p = e.inner();
            g[p.1][p.0] = 'P';
            p
        } else {
            // no way in (the first Underworld room): you arrive on the left
            let ry = rng.range(2, h - 2);
            g[ry][1] = 'P';
            g[ry][2] = '.';
            (1, ry)
        };
        let connected = |g: &Grid| {
            let r = flood(g, start);
            need.iter().all(|&(x, y)| r[y][x])
        };
        if !connected(&g) {
            continue;
        }

        let mut taken = vec![start];
        taken.extend(need.iter().copied());
        let far = |taken: &[(usize, usize)], p: (usize, usize), d: usize| {
            taken.iter().all(|t| t.0.abs_diff(p.0) + t.1.abs_diff(p.1) > d)
        };
        let spots = |g: &Grid| -> Vec<(usize, usize)> {
            let reach = flood(g, start);
            let mut v = vec![];
            for y in 1..h - 1 {
                for x in 2..w - 2 {
                    if reach[y][x] && matches!(g[y][x], '.' | ',') {
                        v.push((x, y));
                    }
                }
            }
            v
        };
        // Place a solid tile somewhere that keeps every doorway reachable.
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
                if connected(g) {
                    taken.push(p);
                    return Some(p);
                }
                g[p.1][p.0] = old;
            }
            None
        };

        if idx % 5 == 0 && !sp.hidden && a < AREAS.len() && place_solid(&mut g, &mut taken, rng, 'S').is_none() {
            continue;
        }
        let mut npcs = vec![];
        let mut encounters = vec![];
        if let Some(b) = sp.boss {
            // An area boss stands right in front of the gate onward; a
            // superboss waits at the far end of its hidden room.
            let at = match openings.iter().find(|o| o.gate) {
                Some(o) => {
                    let (x, y) = o.inner();
                    let (dx, dy) = o.side.inward();
                    ((x as i32 + dx) as usize, (y as i32 + dy) as usize)
                }
                None => {
                    let s = spots(&g);
                    let Some(&p) = s.iter().max_by_key(|p| p.0.abs_diff(start.0) + p.1.abs_diff(start.1)) else { continue };
                    p
                }
            };
            g[at.1][at.0] = '.';
            taken.push(at);
            encounters.push(EncounterCfg { x: at.0 as i32, y: at.1 as i32, enemy: b });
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
        let most = if fill > 1.6 { 5 } else { 4 };
        let count = if enemies.is_empty() { 0 } else if sp.boss.is_some() { rng.range(0, 2) } else { rng.range(1, most) };
        let base = encounters.len();
        let mut s = spots(&g);
        while encounters.len() - base < count && !s.is_empty() {
            let p = s.swap_remove(rng.range(0, s.len()));
            if far(&taken, p, 3) {
                taken.push(p);
                encounters.push(EncounterCfg { x: p.0 as i32, y: p.1 as i32, enemy: *rng.pick(enemies) });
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
            pos: None,
        };
    }

    // Fallback: an open room with its doorways (practically never reached).
    let mut g: Grid = vec![vec!['.'; w]; h];
    for (y, row) in g.iter_mut().enumerate() {
        for (x, c) in row.iter_mut().enumerate() {
            if x == 0 || y == 0 || x == w - 1 || y == h - 1 {
                *c = '#';
            }
        }
    }
    for o in openings {
        for &(x, y) in &o.tiles {
            g[y][x] = if o.gate { 'G' } else { '.' };
        }
    }
    let p = openings.iter().find(|o| o.entry).map_or((1, h / 2), |o| o.inner());
    g[p.1][p.0] = 'P';
    RoomCfg { name, floor_color, map: g.into_iter().map(|r| r.into_iter().collect()).collect(), ..Default::default() }
}

/// A handmade room's own doors become plain doorways.
fn open_doors(r: &mut RoomCfg) {
    for row in r.map.iter_mut() {
        *row = row.replace(['<', '>'], ".");
    }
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

    // Room shapes first, then where each room goes in the world, then what's in it.
    let sizes: Vec<(usize, usize)> = (0..ROOM_COUNT)
        .map(|idx| {
            if is_handmade(idx) {
                (20, 14)
            } else if idx % 10 == 9 {
                *rng.pick(&BOSS_SHAPES)
            } else {
                *rng.pick(&ROOM_SHAPES)
            }
        })
        .collect();
    let slots = layout(&mut rng, 0, &sizes, true);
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
        let slot = &slots[idx];
        let mut r = match room {
            Some(mut r) => {
                open_doors(&mut r);
                r
            }
            None => gen_room(idx, a, &per_area[a], &sp, &mut rng, slot.size, &slot.openings),
        };
        r.pos = Some([slot.pos.0, slot.pos.1]);
        d.rooms.push(r);
    }

    // Ten hidden rooms (100-109), each behind a shimmering wall in its area,
    // with a superboss and one of Marrow's notes.
    for a in 0..AREAS.len() {
        let sp = Special { boss: Some(supers[a]), note: Some(a), hidden: true, ..Default::default() };
        let mut r = gen_room(100 + a, a, &[], &sp, &mut rng, (20, 14), &[]);
        r.hidden_from = Some(a * 10 + 6);
        d.rooms.push(r);
        let from = &mut d.rooms[a * 10 + 6];
        if let Some((x, y)) = secret_spot(from) {
            set_tile(from, x, y, 'H');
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
    // They're laid out like the world above, but there's no doorway in:
    // you arrive in the first one, and there's no way back up.
    let uw_sizes: Vec<(usize, usize)> = (0..5).map(|k| if k == 4 { (20, 14) } else { *rng.pick(&ROOM_SHAPES) }).collect();
    let uw_slots = layout(&mut rng, 110, &uw_sizes, false);
    for k in 0..4 {
        let sp = Special { inscription: Some(k), ..Default::default() };
        let s = &uw_slots[k];
        let mut r = gen_room(110 + k, 10, &uw, &sp, &mut rng, s.size, &s.openings);
        r.name = format!("The Underworld {}", k + 1);
        r.underworld = true;
        r.pos = Some([s.pos.0, s.pos.1]);
        d.rooms.push(r);
    }
    let mut throne_room = RoomCfg {
        name: "The Burning Throne".into(),
        floor_color: [0.2, 0.04, 0.03],
        map: THRONE.iter().map(|s| s.to_string()).collect(),
        npcs: vec![],
        encounters: vec![EncounterCfg { x: 12, y: 6, enemy: demon }],
        secret_to: None,
        hidden_from: None,
        underworld: true,
        pos: Some([uw_slots[4].pos.0, uw_slots[4].pos.1]),
    };
    open_doors(&mut throne_room);
    d.rooms.push(throne_room);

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

fn reach_count(g: &Grid, start: (usize, usize)) -> usize {
    flood(g, start).iter().flatten().filter(|&&b| b).count()
}

/// A tile in the outer wall (the top wall if possible), away from any
/// doorway, with reachable floor just inside it.
fn secret_spot(r: &RoomCfg) -> Option<(i32, i32)> {
    let g = to_grid(r);
    let (w, h) = dims(&g);
    let (px, py) = r.find('P')?;
    let reach = flood(&g, (px as usize, py as usize));
    let wall = |x: usize, y: usize| g.get(y).and_then(|row| row.get(x)) == Some(&'#');
    let ok = |x: usize, y: usize, ix: usize, iy: usize, along_x: bool| {
        let run = if along_x { wall(x - 1, y) && wall(x + 1, y) } else { wall(x, y - 1) && wall(x, y + 1) };
        wall(x, y) && run && reach[iy][ix] && matches!(g[iy][ix], '.' | ',')
    };
    let top = (3..w.saturating_sub(3)).find(|&x| ok(x, 0, x, 1, true)).map(|x| (x, 0));
    let bottom = || (3..w.saturating_sub(3)).find(|&x| ok(x, h - 1, x, h - 2, true)).map(|x| (x, h - 1));
    let left = || (3..h.saturating_sub(3)).find(|&y| ok(0, y, 1, y, false)).map(|y| (0, y));
    let right = || (3..h.saturating_sub(3)).find(|&y| ok(w - 1, y, w - 2, y, false)).map(|y| (w - 1, y));
    top.or_else(bottom).or_else(left).or_else(right).map(|(x, y)| (x as i32, y as i32))
}

/// A free floor tile where an NPC or item won't block any path: every tile
/// reachable before is still reachable with this one blocked.
fn free_spot(r: &RoomCfg, rng: &mut Rng) -> Option<(i32, i32)> {
    let g = to_grid(r);
    let (w, h) = dims(&g);
    let (px, py) = r.find('P')?;
    let start = (px as usize, py as usize);
    let reach = flood(&g, start);
    let before = reach_count(&g, start);
    let busy = |x: i32, y: i32| {
        r.npcs.iter().any(|n| (n.x - x).abs() + (n.y - y).abs() <= 1)
            || r.encounters.iter().any(|e| (e.x - x).abs() + (e.y - y).abs() <= 1)
    };
    let mut spots = vec![];
    for y in 2..h.saturating_sub(2) {
        for x in 3..w.saturating_sub(3) {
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

    /// Rooms reachable from `from` through doorways (gates closed or open).
    fn reachable(d: &GameData, from: usize, gates_open: bool) -> HashSet<usize> {
        let mut seen = HashSet::from([from]);
        let mut q = VecDeque::from([from]);
        while let Some(i) = q.pop_front() {
            for ((x, y), (j, _, _)) in doorways(&d.rooms, i) {
                if !gates_open && d.rooms[i].tile(x, y) == 'G' {
                    continue;
                }
                if seen.insert(j) {
                    q.push_back(j);
                }
            }
        }
        seen
    }

    #[test]
    fn world_is_one_connected_map() {
        let d = GameData::default();
        let rooms = &d.rooms;
        // rooms of the same world never overlap
        for i in 0..rooms.len() {
            for j in i + 1..rooms.len() {
                let (a, b) = (&rooms[i], &rooms[j]);
                let (Some([ax, ay]), Some([bx, by])) = (a.pos, b.pos) else { continue };
                if a.underworld != b.underworld {
                    continue;
                }
                let apart = ax + a.width() <= bx || bx + b.width() <= ax || ay + a.height() <= by || by + b.height() <= ay;
                assert!(apart, "rooms {i} and {j} overlap");
            }
        }
        // every doorway leads somewhere that leads straight back
        for i in 0..rooms.len() {
            for ((x, y), (j, lx, ly)) in doorways(rooms, i) {
                let back = doorways(rooms, j);
                assert!(back.iter().any(|&(t, (k, bx, by))| t == (lx, ly) && k == i && (bx, by) == (x, y)), "doorway {i}->{j} is one-way");
            }
        }
        // the whole world is one walk from the first room, and the Underworld is one too
        let all = reachable(&d, 0, true);
        assert!((0..100).all(|i| all.contains(&i)), "every main room is reachable");
        assert!(all.iter().all(|&i| i < 100), "hidden rooms and the Underworld aren't walked into");
        let under = reachable(&d, 110, true);
        assert_eq!(under.len(), 5, "the Underworld is one path to the throne");
        // with the boss gates shut, each area is closed off from the next
        for a in 0..10 {
            let area = reachable(&d, a * 10, false);
            assert!((a * 10..a * 10 + 10).all(|i| area.contains(&i)), "area {a} is all one walk");
            assert!(area.iter().all(|&i| i < a * 10 + 10), "area {a}: only its boss gate leads on");
            if a < 9 {
                let gate = &rooms[a * 10 + 9];
                assert!(gate.map.iter().any(|l| l.contains('G')), "area {a} boss room has a gate");
            }
        }
        // no arrow doors anywhere
        assert!(rooms.iter().all(|r| !r.map.iter().any(|l| l.contains(['<', '>']))));
        assert!(rooms[100..110].iter().all(|r| r.pos.is_none()), "hidden rooms stand alone");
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
            let (w, h) = dims(&g);
            assert!(w >= 9 && h >= 9, "room {i} is too small");
            assert!(g.iter().all(|row| row.len() == w), "room {i} rows differ in width");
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
                    nx >= 0 && ny >= 0 && (nx as usize) < w && (ny as usize) < h && reach[ny as usize][nx as usize]
                })
            };
            for ((x, y), _) in doorways(&d.rooms, i) {
                assert!(reach[y as usize][x as usize], "room {i}: doorway at {x},{y} unreachable");
            }
            assert!(!r.map.iter().any(|l| l.contains(['<', '>'])), "room {i} still has an arrow door");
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

