//! Secret codes, entered with I while exploring.
//!
//! The first 100 are the random set: one beats the game instantly, the other
//! 99 give perks. After those come codes for everything: every item, each
//! ending, a warp to each area, a rematch with each boss, each cheat, and
//! more. Codes work once per save, except warps, boss fights and cheats.
//!
//! The codes are generated from a private seed when needed, so they never
//! appear in any data file. The full list is in the admin panel's Codes tab
//! (which is behind the admin password).

use crate::data::*;

/// Size of the original random set.
pub const CODE_COUNT: usize = 100;

pub const CHEATS: [&str; 5] = ["god mode", "one-hit kills", "no encounters", "walk through walls", "show hitboxes"];

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Perk {
    /// Skip straight to the ending.
    Win,
    Gold(f32),
    Xp(f32),
    Item(usize),
    MaxHp(f32),
    Atk(f32),
    Def(f32),
    Shard,
    AllLanterns,
    RevealMap,
    /// Every battle starts with this much mercy.
    Mercy(f32),
    /// Walk this much faster (0.1 = 10%).
    Speed(f32),
    FullHeal,
    /// Play this ending now (0 pacifist, 1 neutral, 2 violent).
    Ending(usize),
    /// Travel to the first room of this area.
    Warp(usize),
    /// Fight this area's boss (n-th boss in the enemy list); no shard.
    Fight(usize),
    /// Toggle a cheat (index into CHEATS) for this session.
    Cheat(usize),
    AllShards,
    MaxLevel,
    AllItems,
    MoteBack,
    RespawnEnemies,
}

impl Perk {
    /// Warps, boss rematches and cheat toggles can be used again and again.
    pub fn repeatable(self) -> bool {
        matches!(self, Perk::Warp(_) | Perk::Fight(_) | Perk::Cheat(_))
    }

    pub fn category(self) -> &'static str {
        match self {
            Perk::Win | Perk::Ending(_) => "Ending",
            Perk::Item(_) | Perk::AllItems => "Item",
            Perk::Warp(_) => "Warp",
            Perk::Fight(_) => "Boss",
            Perk::Cheat(_) => "Cheat",
            _ => "Perk",
        }
    }
}

pub struct Code {
    pub text: String,
    pub perk: Perk,
}

/// Everything the "codes for everything" set covers, in order.
fn everything() -> Vec<Perk> {
    let mut v = vec![];
    v.extend((0..3).map(Perk::Ending));
    v.extend((0..30).map(Perk::Item));
    v.extend((0..10).map(Perk::Warp));
    v.extend((0..10).map(Perk::Fight));
    v.extend((0..CHEATS.len()).map(Perk::Cheat));
    v.extend([
        Perk::AllShards,
        Perk::MaxLevel,
        Perk::AllItems,
        Perk::MoteBack,
        Perk::RespawnEnemies,
        Perk::AllLanterns,
        Perk::RevealMap,
        Perk::FullHeal,
        Perk::Gold(9999.0),
        Perk::Xp(1000.0),
        Perk::MaxHp(50.0),
        Perk::Atk(20.0),
        Perk::Def(10.0),
        Perk::Mercy(999.0),
        Perk::Speed(1.0),
        Perk::Shard,
    ]);
    // the accessories and battle items added later
    v.extend((30..47).map(Perk::Item));
    v
}

const WORDS: [&str; 16] = [
    "STAR", "MOTH", "MOSS", "GLOW", "EMBER", "TIDE", "FROST", "BLOOM", "COG", "BOG", "NOVA", "LAMP", "SHARD", "ECHO", "WISP", "DAWN",
];
const CHARS: &[u8] = b"ACDEFHJKLMNPRTUVWXY3479";

/// Seeds come from the private secret.txt (see build.rs).
fn seed(hex: &str) -> u64 {
    u64::from_str_radix(hex, 16).unwrap_or(0x5EED) | 1
}

struct Rng(u64);
impl Rng {
    fn next(&mut self) -> u64 {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 7;
        self.0 ^= self.0 << 17;
        self.0.wrapping_mul(0x2545_F491_4F6C_DD1D)
    }
    fn range(&mut self, n: usize) -> usize {
        (self.next() % n.max(1) as u64) as usize
    }
}

/// How many extra random-perk codes come after the "everything" set.
pub const BONUS_COUNT: usize = 3000;

/// Whether code `i` is one of the random-perk codes (not a named one).
pub fn is_random(i: usize) -> bool {
    i < CODE_COUNT || i >= CODE_COUNT + everything().len()
}

/// Every code, built once and then reused.
pub fn all() -> &'static [Code] {
    static ALL: std::sync::OnceLock<Vec<Code>> = std::sync::OnceLock::new();
    ALL.get_or_init(build)
}

fn new_text(rng: &mut Rng, seen: &mut std::collections::HashSet<String>) -> String {
    loop {
        let mut t = format!("{}-", WORDS[rng.range(WORDS.len())]);
        for _ in 0..4 {
            t.push(CHARS[rng.range(CHARS.len())] as char);
        }
        if seen.insert(t.clone()) {
            return t;
        }
    }
}

/// A random perk; `i` picks the kind so every kind shows up evenly.
fn random_perk(i: usize, rng: &mut Rng) -> Perk {
    let v = rng.range(10) as f32; // 0..9 strength
    match i % 12 {
                0 => Perk::Gold(50.0 + v * 50.0),
                1 => Perk::Xp(30.0 + v * 30.0),
                2 => Perk::Item(10 + rng.range(10)), // a weapon
                3 => Perk::Item(20 + rng.range(10)), // an armor
                4 => Perk::MaxHp(5.0 + (v / 2.0).floor() * 5.0),
                5 => Perk::Atk(2.0 + (v / 3.0).floor()),
                6 => Perk::Def(1.0 + (v / 4.0).floor()),
                7 => Perk::Shard,
                8 => {
                    if v < 5.0 {
                        Perk::AllLanterns
                    } else {
                        Perk::RevealMap
                    }
                }
                9 => Perk::Mercy(20.0 + (v / 2.0).floor() * 10.0),
                10 => Perk::Speed(0.1 + (v / 5.0).floor() * 0.1),
                _ => {
                    if v < 4.0 {
                        Perk::FullHeal
                    } else {
                        Perk::Item(rng.range(10)) // a snack
                    }
                }
    }
}

fn build() -> Vec<Code> {
    // The original 100. The random calls happen in exactly the old order, so
    // these codes never change.
    let mut rng = Rng(seed(env!("STARLIT_CODE_SEED")));
    let mut seen = std::collections::HashSet::new();
    let win = rng.range(CODE_COUNT);
    let mut out = Vec::with_capacity(CODE_COUNT + 100 + BONUS_COUNT);
    for i in 0..CODE_COUNT {
        let text = new_text(&mut rng, &mut seen);
        let perk = if i == win {
            rng.range(10); // keep the sequence identical to the original
            Perk::Win
        } else {
            random_perk(i, &mut rng)
        };
        out.push(Code { text, perk });
    }

    // Codes for everything, from their own seed so the first 100 never change.
    let mut rng = Rng(seed(env!("STARLIT_EXTRA_SEED")));
    for perk in everything() {
        let text = new_text(&mut rng, &mut seen);
        out.push(Code { text, perk });
    }

    // Thousands more random-perk codes, from a third seed.
    let mut rng = Rng(seed(env!("STARLIT_CODE_SEED")) ^ 0xB0B0_5EED_0000_0001 | 1);
    for i in 0..BONUS_COUNT {
        let text = new_text(&mut rng, &mut seen);
        let perk = random_perk(i, &mut rng);
        out.push(Code { text, perk });
    }
    out
}

/// The secret ending's code. Only its hash is stored, so it can't be read
/// from the source or the program. Spaces and letter case don't matter.
const SECRET_HASH: &str = "01b5c01288835394da6ec03d5d72c522e7f322b519b397889841890b566ea889";

pub fn is_secret(typed: &str) -> bool {
    use sha2::{Digest, Sha256};
    let n: String = typed.split_whitespace().collect::<String>().to_uppercase();
    let h = Sha256::digest(format!("starlit-hollow/secret-ending/v1:{n}"));
    h.iter().map(|b| format!("{b:02x}")).collect::<String>() == SECRET_HASH
}

/// The code that blinds Marrow to the admin panel and cheats. Hash only,
/// like the secret ending's code.
const BLIND_HASH: &str = "36ecd874b5fe3c124384d8459c376171a92314db2f61650a06d001f82b5f5e25";

pub fn is_marrow_blind(typed: &str) -> bool {
    use sha2::{Digest, Sha256};
    let n: String = typed.split_whitespace().collect::<String>().to_uppercase();
    let h = Sha256::digest(format!("starlit-hollow/marrow-blind/v1:{n}"));
    h.iter().map(|b| format!("{b:02x}")).collect::<String>() == BLIND_HASH
}

/// The private code that makes the next win against Marrow drop the abyss
/// key (normally a 1 in 1,000,000 chance). Hash only.
const KEY_HASH: &str = "0d30dcceaa7f121fa3cb6522e829c970d9783c15fd64b891d0c7196cdabbabf5";

pub fn is_key_code(typed: &str) -> bool {
    use sha2::{Digest, Sha256};
    let n: String = typed.split_whitespace().collect::<String>().to_uppercase();
    let h = Sha256::digest(format!("starlit-hollow/abyss-key/v1:{n}"));
    h.iter().map(|b| format!("{b:02x}")).collect::<String>() == KEY_HASH
}

/// Private codes that take you straight to the deepest place, or straight
/// into a fight with its ruler. Hashes only, like the others.
const GATE_HASH: &str = "7be2fc5e3a897a8993477ec44e6a78e5caebd2ba4e30b4dae4e9101997370c01";
const DEMON_HASH: &str = "add35d7913b5545c57d32c65200f109eee05e383bd6193df50dccc7d71c1ffa2";

fn hashed(typed: &str, salt: &str) -> String {
    use sha2::{Digest, Sha256};
    let n: String = typed.split_whitespace().collect::<String>().to_uppercase();
    Sha256::digest(format!("{salt}:{n}")).iter().map(|b| format!("{b:02x}")).collect()
}

/// The master code: lifts every limit until the game is closed.
const MASTER_HASH: &str = "74ab621f988fabdcf4d08d5da4fec52a952033c76daa609df92bd9634f35cfca";

pub fn is_master_code(typed: &str) -> bool {
    hashed(typed, "starlit-hollow/override-all/v1") == MASTER_HASH
}

pub fn is_gate_code(typed: &str) -> bool {
    hashed(typed, "starlit-hollow/underworld-gate/v1") == GATE_HASH
}

/// The private code that starts a fight with Samiel, anywhere, any run.
const SAMIEL_HASH: &str = "bcaca17031cbf1024cb001769ae5c01faa3eaa068503d4cdd83d7c978e11f3a1";

pub fn is_samiel_code(typed: &str) -> bool {
    hashed(typed, "starlit-hollow/samiel/v1") == SAMIEL_HASH
}

pub fn is_demon_code(typed: &str) -> bool {
    hashed(typed, "starlit-hollow/demon-king/v1") == DEMON_HASH
}

/// Enemy index of the n-th boss: area bosses in order, then the final boss.
pub fn boss_index(n: usize, d: &GameData) -> Option<usize> {
    let bosses = |last: bool| d.enemies.iter().enumerate().filter(move |(_, e)| e.is_boss && !e.superboss && !e.abyss && !e.samiel && e.ends_game == last);
    bosses(false).chain(bosses(true)).map(|(i, _)| i).nth(n)
}

/// Normalizes what the player typed: uppercase, no spaces, dash optional.
pub fn find(typed: &str) -> Option<usize> {
    let norm = |s: &str| s.chars().filter(|c| c.is_ascii_alphanumeric()).collect::<String>().to_ascii_uppercase();
    let t = norm(typed);
    if t.is_empty() {
        return None;
    }
    all().iter().position(|c| norm(&c.text) == t)
}

pub fn describe(p: Perk, d: &GameData) -> String {
    let item = |i: usize| d.items.get(i).map_or("an item".to_string(), |it| it.name.clone());
    match p {
        Perk::Win => "BEATS THE GAME instantly".into(),
        Perk::Gold(g) => format!("+{g:.0} gold"),
        Perk::Xp(x) => format!("+{x:.0} XP"),
        Perk::Item(i) => format!("free {}", item(i)),
        Perk::MaxHp(h) => format!("+{h:.0} max HP (permanent)"),
        Perk::Atk(a) => format!("+{a:.0} ATK (permanent)"),
        Perk::Def(a) => format!("+{a:.0} DEF (permanent)"),
        Perk::Shard => "+1 Star Shard".into(),
        Perk::AllLanterns => "lights every lantern (travel anywhere)".into(),
        Perk::RevealMap => "reveals the whole map".into(),
        Perk::Mercy(m) => format!("battles start with +{m:.0} mercy"),
        Perk::Speed(s) => format!("walk {:.0}% faster", s * 100.0),
        Perk::FullHeal => "full heal".into(),
        Perk::Ending(e) => format!("plays the {} ending", ENDING_NAMES.get(e).copied().unwrap_or("?")),
        Perk::Warp(a) => {
            let room = d.rooms.get(a * 10).map_or("?".to_string(), |r| r.name.clone());
            format!("warp to {room}")
        }
        Perk::Fight(n) => {
            let name = boss_index(n, d).and_then(|i| d.enemies.get(i)).map_or("?", |e| e.name.as_str());
            format!("fight {name} (rematch, no shard)")
        }
        Perk::Cheat(c) => format!("toggle {}", CHEATS.get(c).copied().unwrap_or("?")),
        Perk::AllShards => "all 9 Star Shards".into(),
        Perk::MaxLevel => "jump to LV 20".into(),
        Perk::AllItems => "one of every item".into(),
        Perk::MoteBack => "Mote comes back".into(),
        Perk::RespawnEnemies => "every enemy comes back".into(),
    }
}

/// Applies a perk to the run. Endings, warps, fights and cheats change the
/// game itself, so `Game::redeem` handles those.
pub fn apply(p: Perk, run: &mut RunState, d: &GameData) {
    match p {
        Perk::Win | Perk::Ending(_) | Perk::Warp(_) | Perk::Fight(_) | Perk::Cheat(_) => {}
        Perk::AllShards => run.shards = 9,
        Perk::MaxLevel => {
            let need = 19.0 * d.player.xp_per_lv.max(1.0);
            if run.xp < need {
                run.add_xp(need - run.xp, d);
            }
            run.hp = run.max_hp(d);
        }
        Perk::AllItems => run.inventory.extend(0..d.items.len()),
        Perk::MoteBack => run.mote_left = false,
        Perk::RespawnEnemies => run.cleared.clear(),
        Perk::Gold(g) => run.gold += g,
        Perk::Xp(x) => {
            run.add_xp(x, d);
        }
        Perk::Item(i) => {
            if i < d.items.len() {
                run.inventory.push(i);
            }
        }
        Perk::MaxHp(h) => {
            run.bonus_hp += h;
            run.hp += h;
        }
        Perk::Atk(a) => run.bonus_atk += a,
        Perk::Def(a) => run.bonus_def += a,
        Perk::Shard => run.shards = (run.shards + 1).min(9),
        Perk::AllLanterns => {
            for (i, r) in d.rooms.iter().enumerate() {
                if r.map.iter().any(|l| l.contains('S')) && !run.lanterns.contains(&i) {
                    run.lanterns.push(i);
                    if !run.visited.contains(&i) {
                        run.visited.push(i);
                    }
                }
            }
        }
        Perk::RevealMap => {
            for i in 0..d.rooms.len() {
                if !run.visited.contains(&i) {
                    run.visited.push(i);
                }
            }
        }
        Perk::Mercy(m) => run.mercy_bonus += m,
        Perk::Speed(s) => run.speed_bonus += s,
        Perk::FullHeal => run.hp = run.max_hp(d),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn hundred_unique_codes_one_win() {
        let c = all();
        assert_eq!(c.len(), 100 + everything().len() + BONUS_COUNT);
        assert!(c.len() > 3000);
        assert_eq!(c.iter().filter(|c| c.perk == Perk::Win).count(), 1);
        assert!(!is_secret("STAR-XW4C") && !is_secret(""));
        assert!(!is_samiel_code("STAR-XW4C") && !is_samiel_code(""));
        assert_eq!(c[..100].iter().filter(|c| c.perk == Perk::Win).count(), 1);
        let set: std::collections::HashSet<_> = c.iter().map(|c| c.text.clone()).collect();
        assert_eq!(set.len(), c.len());
        for e in 0..3 {
            assert_eq!(c.iter().filter(|c| c.perk == Perk::Ending(e)).count(), 1);
        }
        let d = GameData::default();
        for n in 0..10 {
            assert!(boss_index(n, &d).is_some(), "boss {n}");
        }
        assert!(c.iter().all(|c| !matches!(c.perk, Perk::Item(i) if i >= d.items.len())));
        assert_eq!(find(&c[7].text.to_lowercase().replace('-', " ")), Some(7));
        assert_eq!(find("NOPE-0000"), None);
    }
}

