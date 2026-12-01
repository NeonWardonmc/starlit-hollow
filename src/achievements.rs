//! Achievements, saved in records.json so they carry across runs.

use crate::Game;

pub struct Ach {
    pub id: &'static str,
    pub name: &'static str,
    pub desc: &'static str,
    /// hidden as "???" until unlocked
    pub secret: bool,
}

const fn a(id: &'static str, name: &'static str, desc: &'static str) -> Ach {
    Ach { id, name, desc, secret: false }
}
const fn s(id: &'static str, name: &'static str, desc: &'static str) -> Ach {
    Ach { id, name, desc, secret: true }
}

pub const ALL: [Ach; 36] = [
    a("first_steps", "First Steps", "Leave Mossfall Cave."),
    a("shard1", "Glimmer", "Recover your first Star Shard."),
    a("all_shards", "Whole Again", "Recover all 9 Star Shards."),
    a("gentle", "Gentle Soul", "Spare 10 creatures."),
    a("kind_heart", "Kind Heart", "Spare 50 creatures."),
    a("fighter", "Scrapper", "Defeat 10 creatures."),
    a("lv30", "Supernova", "Reach LV 30."),
    a("untouched", "Untouchable", "Beat a boss without being hit."),
    a("shopper", "Big Spender", "Buy 10 things from shops."),
    a("lanterns", "Lamplighter", "Light every lantern."),
    a("explorer", "Cartographer", "Visit all 100 main rooms."),
    a("hidden", "Behind the Wall", "Find a hidden room."),
    a("all_hidden", "Wall Whisperer", "Find all 10 hidden rooms."),
    a("collect10", "Stargazer", "Find 10 star fragments."),
    a("collect_all", "Constellation", "Find every star fragment."),
    a("quest1", "Helping Hand", "Finish a side quest."),
    a("quest_all", "Hero of the Hollow", "Finish every side quest."),
    a("super1", "Trial Taker", "Beat a superboss."),
    a("lore", "Bone Reader", "Read all ten old notes."),
    a("codes10", "Code Breaker", "Use 10 secret codes."),
    a("codes100", "Code Hoarder", "Use 100 secret codes."),
    a("end_pacifist", "Starlit", "Reach the Pacifist ending."),
    a("end_neutral", "The Long Climb", "Reach a Neutral ending."),
    a("end_violent", "The Dark Below", "Reach the Violent ending."),
    a("end_true", "True Starlight", "Reach the True Pacifist ending."),
    a("end_two", "Two Lights", "Rise with Mote."),
    a("end_stay", "The Moth Who Stayed", "Let Mote take your place."),
    a("end_trials", "Ten Trials", "Beat all ten superbosses, then finish."),
    a("speedy", "Speedrunner", "Finish the game in under 20 minutes."),
    s("end_secret", "The Sky Comes Down", "Find the hidden fourth ending."),
    s("caught", "I See You", "Get caught by the watcher."),
    s("blind", "Blindfold", "Blind the watcher."),
    s("keybearer", "One in a Million", "Find the key beneath the abyss."),
    s("end_underworld", "Out of the Fire", "Escape the Underworld."),
    s("samiel", "Counted Out", "Land the one hit that counts."),
    s("samiel_sleep", "Let Him Sleep", "Walk past the sleeping Tallykeeper."),
];

impl Game {
    pub fn unlock(&mut self, id: &str) {
        if self.records.achievements.iter().any(|x| x == id) {
            return;
        }
        let Some(ach) = ALL.iter().find(|a| a.id == id) else { return };
        self.records.achievements.push(id.to_string());
        let _ = crate::data::save_json(crate::data::RECORDS_FILE, &self.records);
        self.toast(format!("Achievement: {}", ach.name));
        crate::audio::sfx(crate::audio::Sfx::LevelUp);
    }

    /// Unlocks achievements that depend only on the current run's state.
    pub fn check_achievements(&mut self) {
        let r = &self.run;
        let d = &self.data;
        let main_rooms = d.rooms.len().min(100);
        let lantern_rooms = d.rooms.iter().take(main_rooms).filter(|r| r.map.iter().any(|l| l.contains('S'))).count();
        let mut ids = vec![];
        if r.visited.iter().any(|&v| v >= 10 && v < main_rooms) {
            ids.push("first_steps");
        }
        if r.shards >= 1 {
            ids.push("shard1");
        }
        if r.shards >= 9 {
            ids.push("all_shards");
        }
        if r.spared >= 10 {
            ids.push("gentle");
        }
        if r.spared >= 50 {
            ids.push("kind_heart");
        }
        if r.killed >= 10 {
            ids.push("fighter");
        }
        if r.lv(d) >= 30 {
            ids.push("lv30");
        }
        if r.bought >= 10 {
            ids.push("shopper");
        }
        if lantern_rooms > 0 && r.lanterns.iter().filter(|&&l| l < main_rooms).count() >= lantern_rooms {
            ids.push("lanterns");
        }
        if r.visited.iter().filter(|&&v| v < main_rooms).count() >= main_rooms && main_rooms == 100 {
            ids.push("explorer");
        }
        let hidden = r.visited.iter().filter(|&&v| (100..110).contains(&v)).count();
        if hidden >= 1 {
            ids.push("hidden");
        }
        if hidden >= 10 {
            ids.push("all_hidden");
        }
        let total = crate::content::fragment_count(d);
        if r.fragments.len() >= 10 {
            ids.push("collect10");
        }
        if total > 0 && r.fragments.len() >= total {
            ids.push("collect_all");
        }
        if !r.quests_done.is_empty() {
            ids.push("quest1");
        }
        if !d.quests.is_empty() && r.quests_done.len() >= d.quests.len() {
            ids.push("quest_all");
        }
        if r.superbosses >= 1 {
            ids.push("super1");
        }
        if r.notes_read.len() >= 10 {
            ids.push("lore");
        }
        if r.codes_used.len() >= 10 {
            ids.push("codes10");
        }
        if r.codes_used.len() >= 100 {
            ids.push("codes100");
        }
        for id in ids {
            self.unlock(id);
        }
    }
}
