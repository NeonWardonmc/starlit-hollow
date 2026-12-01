//! The story: you are a fallen star climbing back to the sky, with Mote the
//! lantern-moth. Nine area bosses each hold a Star Shard; the Lantern Warden
//! waits at the top. How you treated everyone decides which ending you get.
//!
//! All of this is copied into `game.json`, so it can be rewritten in the
//! admin panel. In any line, "[Name] text" makes Name the speaker.

use crate::data::*;

pub struct Boss {
    pub name: &'static str,
    pub shape: usize,
    pub color: [f32; 3],
    pub flavor: &'static str,
    pub spare_text: &'static str,
    pub patterns: &'static [usize],
    pub acts: [(&'static str, &'static str); 3],
    pub intro: &'static [&'static str],
    pub after_spare: &'static [&'static str],
    pub after_kill: &'static [&'static str],
}

pub const BOSSES: [Boss; 9] = [
    Boss {
        name: "Old Mother Moss",
        shape: 0,
        color: [0.35, 0.7, 0.35],
        flavor: "Old Mother Moss spreads out to fill the whole cave.",
        spare_text: "She settles back into the walls, glowing softly.",
        patterns: &[0, 2, 0, 1],
        acts: [
            ("Hug", "You hug {name}. She is damp, and very, very pleased."),
            ("Tidy", "You sweep the floor of her cave. {name} sniffles happily."),
            ("Thank", "You thank {name} for keeping the cave warm. She glows."),
        ],
        intro: &[
            "[Old Mother Moss] Another little light, tracking dirt through my cave.",
            "[Old Mother Moss] I keep what falls here. It's warm. It's MINE.",
            "[Mote] She's not mean, she's just... clingy. Maybe be gentle?",
        ],
        after_spare: &[
            "[Old Mother Moss] ...Fine. Take your shard. Visit sometime. Nobody visits.",
            "(You got a Star Shard! Your light grows a little brighter.)",
        ],
        after_kill: &[
            "(The moss stops glowing. Something bright rolls out of it: a Star Shard.)",
            "[Mote] ...Oh. She's gone.",
        ],
    },
    Boss {
        name: "The Tidecaller",
        shape: 2,
        color: [0.4, 0.65, 1.0],
        flavor: "The Tidecaller rises from the water, dripping starlight.",
        spare_text: "It sinks back beneath the bridge, humming.",
        patterns: &[2, 3, 7, 2],
        acts: [
            ("Reflect", "You show {name} its reflection. It's calmer than it looks."),
            ("Sing", "You sing with the water. {name} joins in, off-key."),
            ("Float", "You lie back and float. {name} is baffled, and delighted."),
        ],
        intro: &["[The Tidecaller] The water remembers every star that sank.", "[The Tidecaller] Will you sink too, little light?"],
        after_spare: &["[The Tidecaller] You float. How strange. Go on, then.", "(You got a Star Shard!)"],
        after_kill: &["(The water goes very still. A Star Shard washes up.)", "[Mote] It's so quiet now."],
    },
    Boss {
        name: "Cinder King Kol",
        shape: 1,
        color: [1.0, 0.45, 0.2],
        flavor: "Cinder King Kol crackles with royal fury.",
        spare_text: "He stomps off, grumbling warmly.",
        patterns: &[4, 1, 6, 4],
        acts: [
            ("Bow", "You bow deeply. {name} pretends not to be flattered."),
            ("Fan", "You fan {name}'s flames. He roars with delight!"),
            ("Roast", "You roast a snack over {name}. He insists you share."),
        ],
        intro: &["[Cinder King Kol] WHO DARES?!", "[Cinder King Kol] Oh. A star. ...WHO DARES, STAR?!"],
        after_spare: &["[Cinder King Kol] HAH! I like you. Take it. Don't tell anyone I was nice.", "(You got a Star Shard!)"],
        after_kill: &["(The embers gutter out. A Star Shard glows in the ashes.)", "[Mote] It's getting cold in here..."],
    },
    Boss {
        name: "The Archivist",
        shape: 3,
        color: [0.75, 0.78, 0.85],
        flavor: "The Archivist turns a page. The page is about you.",
        spare_text: "It files itself away, satisfied.",
        patterns: &[8, 2, 1, 8],
        acts: [
            ("Whisper", "You whisper. {name} approves of the volume."),
            ("Return", "You return an overdue book. {name} weeps with joy."),
            ("Cite", "You cite your sources. {name} is deeply moved."),
        ],
        intro: &["[The Archivist] Shh. You are overdue.", "[The Archivist] By about ten thousand years."],
        after_spare: &["[The Archivist] Your chapter continues. I'll keep a bookmark in it.", "(You got a Star Shard!)"],
        after_kill: &["(The books all close at once. A Star Shard falls from between the pages.)", "[Mote] ...Nobody will read them now."],
    },
    Boss {
        name: "Rimeheart",
        shape: 2,
        color: [0.8, 0.95, 1.0],
        flavor: "Rimeheart's breath frosts the air between you.",
        spare_text: "It melts, just a little, and lets you by.",
        patterns: &[9, 0, 3, 9],
        acts: [
            ("Warm", "You hold your light close to {name}. It drips a little."),
            ("Shiver", "You shiver dramatically. {name} feels understood."),
            ("Embrace", "You hug {name}. It's freezing. You hold on anyway."),
        ],
        intro: &["[Rimeheart] Stay. Everything stays here.", "[Rimeheart] Nothing melts. Nothing leaves."],
        after_spare: &["[Rimeheart] ...Warm. I forgot what that felt like. Go, before I change my mind.", "(You got a Star Shard!)"],
        after_kill: &["(The ice cracks apart. A Star Shard glints inside.)", "[Mote] Brr. It's even colder now."],
    },
    Boss {
        name: "Queen Thistle",
        shape: 0,
        color: [0.95, 0.55, 0.8],
        flavor: "Queen Thistle blooms menacingly.",
        spare_text: "She curtsies, petals rustling.",
        patterns: &[6, 2, 7, 6],
        acts: [
            ("Admire", "You admire {name}'s petals. She preens."),
            ("Water", "You water {name}. She pretends she didn't need it."),
            ("Smell", "You smell {name}. She smells wonderful. She knows."),
        ],
        intro: &["[Queen Thistle] My garden needs light.", "[Queen Thistle] You'll make a lovely centerpiece."],
        after_spare: &["[Queen Thistle] Fine! Shine somewhere else. ...Take a seed, at least.", "(You got a Star Shard!)"],
        after_kill: &["(Petals scatter everywhere. A Star Shard sits where she stood.)", "[Mote] The flowers are wilting..."],
    },
    Boss {
        name: "Grand Mainspring",
        shape: 1,
        color: [0.95, 0.8, 0.35],
        flavor: "Grand Mainspring ticks. Then tocks. Then ticks harder.",
        spare_text: "It whirs happily back into rhythm.",
        patterns: &[4, 8, 3, 4],
        acts: [
            ("Wind", "You wind {name}'s key. TICK! It stands up straighter."),
            ("Oil", "You oil {name}'s joints. It sighs in relief."),
            ("Listen", "You listen to {name}'s ticking. It's a song, sort of."),
        ],
        intro: &["[Grand Mainspring] TICK. Intruder detected. TOCK.", "[Grand Mainspring] Process: remove."],
        after_spare: &["[Grand Mainspring] TICK... purpose restored. Lift sequence: pending. TOCK.", "(You got a Star Shard!)"],
        after_kill: &["(The gears grind to a stop. A Star Shard rolls out of the spring.)", "[Mote] Everything stopped turning."],
    },
    Boss {
        name: "Bogfather Grum",
        shape: 3,
        color: [0.5, 0.7, 0.35],
        flavor: "Bogfather Grum is in no hurry to fight. Or to do anything.",
        spare_text: "He sinks back into the mud with a satisfied blorp.",
        patterns: &[7, 0, 9, 7],
        acts: [
            ("Sit", "You sit in the mud with {name}. He nods slowly."),
            ("Croak", "You croak. {name} croaks back. It's a conversation."),
            ("Story", "You ask {name} for a story. It is very long. You listen."),
        ],
        intro: &["[Bogfather Grum] Hrrm. Another bright thing in a hurry.", "[Bogfather Grum] Sit. Nobody hurries in my bog."],
        after_spare: &["[Bogfather Grum] Hrrm. Good sitting. Take your light, slowpoke.", "(You got a Star Shard!)"],
        after_kill: &["(The bog bubbles once, then goes still. A Star Shard floats up.)", "[Mote] ...The frogs stopped singing."],
    },
    Boss {
        name: "Nova",
        shape: 2,
        color: [0.85, 0.75, 1.0],
        flavor: "Nova, the first star to fall, burns cold and bright.",
        spare_text: "She dims, and for a moment, she smiles.",
        patterns: &[5, 3, 8, 9, 2],
        acts: [
            ("Remember", "You ask {name} what the sky was like. Her light flickers."),
            ("Promise", "You promise {name} you won't forget her. She looks away."),
            ("Shine", "You shine alongside {name}. Two stars, for a moment."),
        ],
        intro: &[
            "[Nova] So. Another one who thinks they're going home.",
            "[Nova] I waited ten thousand years. Nobody came for me.",
            "[Nova] Why would anyone come for you?",
        ],
        after_spare: &["[Nova] ...If you make it up there, tell the sky I'm still here. Promise.", "(You got a Star Shard!)"],
        after_kill: &["(Nova scatters into a thousand sparks. One of them is a Star Shard.)", "[Mote] She was a star. Like you."],
    },
];

/// What Mote says when leaving on the violent path.
pub const MOTE_LEAVES: [&str; 2] = [
    "[Mote] I... I can't follow you anymore.",
    "[Mote] You're so bright. But it doesn't feel warm anymore. Bye.",
];

pub fn beats() -> Vec<BeatCfg> {
    let beat = |room: usize, l: &[&str]| BeatCfg { room, lines: lines(l) };
    vec![
        beat(0, &[
            "[???] Psst. Down here. No, lower. Hi!",
            "[Mote] I'm Mote! A lantern-moth. And you're a STAR. An actual star! You're so bright.",
            "[Mote] You fell, huh? Everyone who falls ends up here. The Hollow catches them.",
            "[Mote] You want to go home? Up there? ...Okay. The only way up is the Spire, past nine other places.",
            "[Mote] Every place has a big grumpy guardian holding a piece of fallen light. Star Shards. Yours, probably.",
            "[Mote] I'll come with you! Moths love bright things. It's kind of our whole deal.",
            "(Mote joined you! Press M for the map. Rest at lanterns to save, and to travel between them.)",
        ]),
        beat(3, &["[Mote] Ooh, a shop! Gold buys snacks, weapons and armor. Equip gear from your items with C."]),
        beat(9, &["[Mote] Feel that? Something big is up ahead, right in front of the exit."]),
        beat(10, &[
            "[Mote] Glasswater Bridge! Look down. See the lights under the water? Old stars, sleeping.",
            "[Mote] ...They fell like you did. They never found the way up.",
        ]),
        beat(20, &[
            "[Mote] It's warm here. The roots drink heat from something burning way down below.",
            "[Mote] Careful, folks here have short tempers. Wick-length.",
        ]),
        beat(30, &[
            "[Mote] The Whispering Archives. Every fallen star gets a book here.",
            "[Mote] I peeked at yours. It's mostly blank pages. That means you get to write it!",
        ]),
        beat(40, &[
            "[Mote] Brr! Ice keeps light for ages. Some of this glow is older than the Hollow.",
            "[Mote] Stay close. My wings don't love the cold.",
        ]),
        beat(50, &[
            "[Mote] Flowers! Down here! They grow on starlight, you know.",
            "[Mote] Somebody planted them for the fallen stars, so they'd have something pretty to look at.",
        ]),
        beat(60, &[
            "[Mote] These machines used to lift stars back to the sky. The Warden built them.",
            "[Mote] Then they stopped. Nobody knows why. Well. Somebody knows.",
        ]),
        beat(70, &[
            "[Mote] The marsh. It's gloomy, but it's honest gloom.",
            "[Mote] Hey... whatever you've done so far, the next part is still up to you. Just saying.",
        ]),
        beat(80, &[
            "[Mote] This is where the very first star landed. The ground's still humming.",
            "[Mote] They say she never left. She got bitter, waiting.",
        ]),
        beat(90, &[
            "[Mote] The Spire. The Warden's at the top, with the last lantern.",
            "[Mote] All the light that ever fell is in there. Including the rest of you.",
            "[Mote] ...I'm scared. But I'm glad it's you.",
        ]),
    ]
}

pub fn endings() -> Vec<EndingCfg> {
    let e = |title: &str, l: &[&str]| EndingCfg { title: title.into(), lines: lines(l) };
    vec![
        e("THE STARLIT HOLLOW", &[
            "The Warden lowers the lantern and, for the first time in ten thousand years, opens it.",
            "The light doesn't rush up into the sky. It spills out into every cave and marsh and garden, into everyone you were kind to.",
            "Old Mother Moss glows. The Tidecaller sings. Even Nova laughs, a little.",
            "[Mote] You didn't have to choose! The Hollow can make its own light now. Because of you.",
            "You rise slowly, and the whole Hollow shines beneath you like a second sky.",
        ]),
        e("THE LONG CLIMB", &[
            "The Warden steps aside, tired. \"Take what is yours. Only yours.\"",
            "You gather your light and rise. Below, the Hollow keeps one lantern burning.",
            "[Mote] I'll stay and look after the lantern. Somebody should.",
            "From the sky you can still see it: one small, stubborn light, very far down.",
        ]),
        e("THE DARK BELOW", &[
            "The lantern cracks. Every light that ever fell rushes up at once, and you with it.",
            "Behind you, the Hollow goes quiet. Then dark.",
            "Nobody waves goodbye.",
            "You are very bright now. It is very cold up here.",
        ]),
        // Only reachable with the secret code.
        e("THE SKY COMES DOWN", &[
            "[Marrow] ...Enough. No one has ever lasted this long. The door is yours, little star.",
            "Marrow's eye dims, and for the first time in ten thousand years, the abyss is quiet. Somewhere far above, something answers.",
            "The ceiling of the Hollow cracks open. Not into rock, but into stars. Thousands of them, every star that ever fell, looking down.",
            "[Nova] ...They came back. After all this time, they came back for us.",
            "[Mote] Is this what you looked like, before you fell? You're all so bright.",
            "The sky reaches down, and the Hollow rises to meet it. No lantern needed. No one left behind.",
            "[Lantern Warden] Ten thousand years I kept the light. ...I think I can rest now.",
            "You are not a fallen star any more. You are the star who came home, and brought everyone with you.",
        ]),
    ]
}

/// 0 pacifist (nobody defeated), 2 violent (nobody spared), 1 otherwise.
pub fn ending_for(run: &RunState) -> usize {
    if run.killed == 0 {
        0
    } else if run.spared == 0 {
        2
    } else {
        1
    }
}

// ------------------------------------------------------- the secret ending ---

/// Old Whisper, in the Spire, hints that the secret ending exists.
pub const HINT: [&str; 4] = [
    "...You hear them too? The old words. Longer than any name, older than the Warden.",
    "Nobody remembers all of them. Symbols and numbers, a date, two letters, all strung together.",
    "Speak them where the codes are spoken, and the sky itself is said to come down.",
    "But something keeps the dark beneath those words. Something made of bone. It does not let anyone pass easily.",
];

/// Shown on the black screen before the abyss opens.
pub const ABYSS_INTRO: [&str; 6] = [
    "[???] ...So. Someone finally spoke the old words.",
    "[???] Ten thousand years I have waited in the dark beneath this world. Listening.",
    "[Marrow] I am Marrow. I keep the last door. The sky does not come down for just anyone.",
    "[Marrow] Your little light will not be enough here. So I will lend you mine. All of it.",
    "[Marrow] Ten thousand of your HP. A hundred of your strength. You will need every scrap.",
    "[Marrow] Now. Let us see what a fallen star is truly made of.",
];

/// The secret boss: 100,000 HP, or survive 100 of his attacks.
pub fn abyss_boss() -> EnemyCfg {
    let act = |n: &str, t: &str| ActCfg { name: n.into(), text: t.into(), mercy: 0.0 };
    EnemyCfg {
        name: "Marrow".into(),
        flavor: "Marrow, Keeper of the Abyss. The dark itself leans in to watch.".into(),
        spare_text: "Marrow steps aside.".into(),
        max_hp: 100_000.0,
        atk: 45.0,
        def: 0.0,
        mercy_needed: f32::MAX,
        color: [0.92, 0.9, 0.98],
        size: 58.0,
        shape: 4,
        pattern: 5,
        patterns: vec![8, 3, 9, 7, 6, 2, 1, 4, 0, 5],
        bullet_speed: 1.9,
        bullet_rate: 2.6,
        xp: 0.0,
        gold: 0.0,
        is_boss: true,
        ends_game: false,
        abyss: true,
        acts: vec![
            act("Plead", "You ask Marrow for mercy. \"Mercy is not mine to give. Only the sky's.\""),
            act("Stare", "You stare into Marrow's eye. Something very old stares back."),
            act("Endure", "You steady yourself. Marrow nods, almost respectfully."),
        ],
        intro: vec![],
        after_spare: vec![],
        after_kill: vec![],
    }
}

/// Index of the abyss boss, adding it to the enemy list if it's missing.
pub fn abyss_index(d: &mut GameData) -> usize {
    if let Some(i) = d.enemies.iter().position(|e| e.abyss) {
        return i;
    }
    d.enemies.push(abyss_boss());
    d.enemies.len() - 1
}
