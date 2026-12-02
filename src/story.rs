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

/// All the endings: 0 pacifist, 1 neutral, 2 violent, 3 secret, then 4-7
/// true pacifist, two lights, Mote stays, ten trials.
pub fn endings() -> Vec<EndingCfg> {
    let mut v = base_endings();
    v.extend(more_endings());
    v.push(underworld_ending());
    v
}

fn base_endings() -> Vec<EndingCfg> {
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
        superboss: false,
        music: -1,
        status: 0,
        survive_turns: 100,
        demon: false,
        samiel: false,
    }
}

/// Index of the abyss boss, adding it to the enemy list if it's missing.
pub fn abyss_index(d: &mut GameData) -> usize {
    if let Some(i) = d.enemies.iter().position(|e| e.abyss && !e.demon) {
        return i;
    }
    d.enemies.push(abyss_boss());
    d.enemies.len() - 1
}

// ------------------------------------------------------------ superbosses ---

/// One superboss hides in each area's hidden room. Stronger than the area's
/// boss, with their own attacks; each gives a unique accessory.
pub const SUPERS: [Boss; 10] = [
    Boss {
        name: "Moss Colossus",
        shape: 1,
        color: [0.25, 0.55, 0.25],
        flavor: "The Moss Colossus has been asleep in this wall for a very long time.",
        spare_text: "It settles back into the wall, purring like a landslide.",
        patterns: &[4, 0, 7, 2],
        acts: [("Pat", "You pat a mossy knuckle. The Colossus rumbles."), ("Garden", "You pull a weed from its shoulder. It sighs."), ("Lullaby", "You hum a lullaby. Its eyes droop.")],
        intro: &["[Moss Colossus] ...WHO... WOKE... ME."],
        after_spare: &["[Moss Colossus] ...Gentle. Take this. Sleep... now.", "(You got the Moss Heart!)"],
        after_kill: &["(The Colossus crumbles into soft earth. Something green glows in the soil: the Moss Heart.)"],
    },
    Boss {
        name: "Abyssal Pearl",
        shape: 2,
        color: [0.3, 0.45, 0.9],
        flavor: "The Abyssal Pearl glows from the bottom of a lake that isn't there.",
        spare_text: "It sinks into nothing, shining.",
        patterns: &[9, 3, 2, 7],
        acts: [("Gaze", "You gaze into the Pearl. It gazes back, curious."), ("Polish", "You polish its shell. It shines brighter."), ("Hush", "You go perfectly still. The Pearl calms.")],
        intro: &["[Abyssal Pearl] You found the deep water. Few do. Fewer leave."],
        after_spare: &["[Abyssal Pearl] Calm as still water. Carry my calm with you.", "(You got the Pearl of Calm!)"],
        after_kill: &["(The Pearl cracks. Inside is a smaller pearl, perfectly calm.)"],
    },
    Boss {
        name: "Forge Tyrant",
        shape: 1,
        color: [0.9, 0.3, 0.1],
        flavor: "The Forge Tyrant hammers the air. Sparks fly from nothing.",
        spare_text: "It banks its fires, satisfied.",
        patterns: &[4, 8, 6, 1],
        acts: [("Temper", "You let it test your mettle. The Tyrant grunts approval."), ("Stoke", "You stoke its furnace. It roars happily."), ("Admire", "You admire its craft. The Tyrant beams.")],
        intro: &["[Forge Tyrant] A STAR! The finest metal there is! HOLD STILL!"],
        after_spare: &["[Forge Tyrant] HAH. Too tough to forge. Take an ember for the road.", "(You got the Forge Ember!)"],
        after_kill: &["(The forge goes cold. One ember keeps burning: the Forge Ember.)"],
    },
    Boss {
        name: "The Unwritten",
        shape: 3,
        color: [0.9, 0.9, 0.95],
        flavor: "The Unwritten is every story nobody finished.",
        spare_text: "It turns its last page and closes, peacefully.",
        patterns: &[8, 1, 9, 3],
        acts: [("Write", "You write it a happy ending. It reads it twice."), ("Read", "You read its first page aloud. It shivers."), ("Remember", "You promise to remember it. Its pages flutter.")],
        intro: &["[The Unwritten] ...... ...... (Its pages are blank. They want to be filled.)"],
        after_spare: &["[The Unwritten] ...finally... an ending.", "(You got the Blank Page!)"],
        after_kill: &["(The pages scatter. One stays blank forever: the Blank Page.)"],
    },
    Boss {
        name: "Glacial Maw",
        shape: 0,
        color: [0.6, 0.85, 1.0],
        flavor: "The Glacial Maw opens wide. The cold opens wider.",
        spare_text: "Its jaws close slowly. The air warms a little.",
        patterns: &[0, 9, 4, 7],
        acts: [("Warm", "You glow as warm as you can. The Maw shudders."), ("Feed", "You offer a snack. The Maw is very polite about it."), ("Brush", "You brush the frost from its teeth. It purrs.")],
        intro: &["[Glacial Maw] HUNGRYYYYYYY."],
        after_spare: &["[Glacial Maw] ...full. Thank you. Have this tooth. It fell out.", "(You got the Rime Fang!)"],
        after_kill: &["(The ice shatters. A single fang remains: the Rime Fang.)"],
    },
    Boss {
        name: "Bloom Eternal",
        shape: 0,
        color: [1.0, 0.45, 0.75],
        flavor: "Bloom Eternal never wilts. It has never been allowed to rest.",
        spare_text: "It closes its petals, and finally sleeps.",
        patterns: &[6, 2, 3, 7],
        acts: [("Rest", "You tell it it's allowed to rest. Its petals droop."), ("Smell", "It smells of every spring at once."), ("Shade", "You give it some shade. It sighs.")],
        intro: &["[Bloom Eternal] Look at me. LOOK AT ME. I must always be beautiful."],
        after_spare: &["[Bloom Eternal] ...You can still love a closed flower? Then take one.", "(You got the Eternal Petal!)"],
        after_kill: &["(Petals fall forever. One stays fresh: the Eternal Petal.)"],
    },
    Boss {
        name: "Clock Sovereign",
        shape: 1,
        color: [0.85, 0.7, 0.2],
        flavor: "The Clock Sovereign rules over every second you have left.",
        spare_text: "It winds down, ticking gently.",
        patterns: &[3, 8, 4, 9],
        acts: [("Wait", "You wait exactly one second. The Sovereign approves."), ("Wind", "You wind it. It stands taller."), ("Pause", "You ask for a moment. It grants one, reluctantly.")],
        intro: &["[Clock Sovereign] YOU ARE LATE. YOU HAVE ALWAYS BEEN LATE."],
        after_spare: &["[Clock Sovereign] ...On time, for once. Keep this cog.", "(You got the Sovereign Cog!)"],
        after_kill: &["(The great clock stops. One cog still turns: the Sovereign Cog.)"],
    },
    Boss {
        name: "Mire Leviathan",
        shape: 3,
        color: [0.3, 0.5, 0.3],
        flavor: "The Mire Leviathan is mostly mud, partly teeth, entirely annoyed.",
        spare_text: "It sinks back into the bog with a contented gurgle.",
        patterns: &[7, 6, 0, 2],
        acts: [("Wade", "You wade in to meet it. It respects that."), ("Sing", "You sing a marsh song. It gurgles along."), ("Scratch", "You scratch behind a fin. It melts.")],
        intro: &["[Mire Leviathan] GLRRRRRB."],
        after_spare: &["[Mire Leviathan] Glrb. (It coughs up something shiny.)", "(You got the Leviathan Scale!)"],
        after_kill: &["(The bog goes still. A scale floats up: the Leviathan Scale.)"],
    },
    Boss {
        name: "Supernova Remnant",
        shape: 2,
        color: [1.0, 0.8, 0.5],
        flavor: "The Supernova Remnant is what is left when a star burns too bright.",
        spare_text: "It dims to a gentle glow and drifts away.",
        patterns: &[2, 9, 3, 8],
        acts: [("Cool", "You shield it from its own heat. It flickers gratefully."), ("Shine", "You shine back. Two lights, for a moment."), ("Listen", "It tells you how it burned out. You listen.")],
        intro: &["[Supernova Remnant] Do not burn as bright as I did, little one. Or do. Show me."],
        after_spare: &["[Supernova Remnant] You burn kindly. Take my core. It's still warm.", "(You got the Remnant Core!)"],
        after_kill: &["(It flares one last time. Its core remains: the Remnant Core.)"],
    },
    Boss {
        name: "The Hollow Crown",
        shape: 4,
        color: [0.7, 0.6, 0.9],
        flavor: "The Hollow Crown is the shape the Hollow takes when it wants to be king.",
        spare_text: "It lowers itself to the ground, and is only a crown again.",
        patterns: &[5, 8, 9, 6, 3],
        acts: [("Kneel", "You kneel. The Crown is confused by sincerity."), ("Refuse", "You refuse to wear it. It respects you more."), ("Polish", "You polish the crown. It hums.")],
        intro: &["[The Hollow Crown] Every world needs a ruler. Will it be you? Or will it be ME?"],
        after_spare: &["[The Hollow Crown] ...You would not rule. Then carry my echo instead.", "(You got the Crown of Echoes!)"],
        after_kill: &["(The Crown splits in two. A ring of echoes remains: the Crown of Echoes.)"],
    },
];

/// Marrow's old notes, one in each hidden room.
pub const NOTES: [&str; 10] = [
    "(A scratched note:) Day one. The first star fell today. I caught it. It was so warm.",
    "(A scratched note:) The stars keep falling. Someone must hold the light. I built the lantern.",
    "(A scratched note:) I gave the lantern to the Warden. I went below, to guard the door to the sky.",
    "(A scratched note:) A thousand years. My hands have become only bone. I don't mind. Bone does not get tired.",
    "(A scratched note:) Nova asked me why the sky never answers. I did not know what to tell her.",
    "(A scratched note:) There are words that open the door. Long words. Symbols and numbers, and a day.",
    "(A scratched note:) I wrote the words down once. Then I hid the page. Then I forgot where.",
    "(A scratched note:) If someone speaks them, I must test them. The sky cannot come down for just anyone.",
    "(A scratched note:) I will give them all my strength. And then I will try very hard to take it back.",
    "(A scratched note, newer than the others:) If you're reading this, little star: I hope it's you. I've waited so long.",
];

/// Epilogue lines for the Neutral ending: (if spared, if defeated) per area boss.
pub const BOSS_EPILOGUE: [(&str, &str); 9] = [
    ("Old Mother Moss gets visitors now. She pretends to hate it.", "Mossfall Cave never glows again."),
    ("The Tidecaller hums under Glasswater Bridge every evening.", "Glasswater Bridge is very quiet now."),
    ("Cinder King Kol keeps the tunnels warm, and grumbles about it.", "The Emberroot Tunnels slowly go cold."),
    ("The Archivist writes a new book: yours.", "The Whispering Archives stop whispering."),
    ("Rimeheart melts, just a little, every spring.", "Frostlight Grotto freezes solid."),
    ("Queen Thistle's garden grows twice as bright.", "The Lumen Gardens wilt, one by one."),
    ("Grand Mainspring starts lifting stars again, slowly.", "The great machines never move again."),
    ("Bogfather Grum tells your story to the frogs. It takes years.", "The frogs of Duskmire Marsh stop singing."),
    ("Nova waits by the crater, looking up. She's smiling.", "Starfall Crater cools, and is forgotten."),
];

/// A side quest. `target` is an item index (bring), or an area (spare that
/// area's boss / visit that area's hidden room).
pub struct Quest {
    pub name: &'static str,
    pub giver: &'static str,
    pub kind: usize,
    pub target: usize,
    pub count: u32,
    pub offer: &'static [&'static str],
    pub reminder: &'static str,
    pub done: &'static [&'static str],
    pub gold: f32,
    /// index into the quest-reward accessories
    pub reward: Option<usize>,
}

pub const QUESTS: [Quest; 10] = [
    Quest { name: "A Hungry Friend", giver: "Bryn", kind: 0, target: 0, count: 1,
        offer: &["I'm SO hungry. I'd do anything for a Glowberry. Anything!", "(Bring Bryn a Glowberry.)"],
        reminder: "Still hungry... got a Glowberry?", done: &["A Glowberry! You're the best. Here, take my lucky pebble."], gold: 30.0, reward: Some(0) },
    Quest { name: "Kindness for the Tide", giver: "Marin", kind: 1, target: 1, count: 1,
        offer: &["The Tidecaller under the bridge is so lonely it hurts.", "Could you show it some kindness? Spare it, if you meet it."],
        reminder: "Have you been kind to the Tidecaller yet?", done: &["You spared it! I heard it humming. Thank you."], gold: 70.0, reward: None },
    Quest { name: "The Warm Wall", giver: "Tamsin", kind: 2, target: 2, count: 1,
        offer: &["One wall in these tunnels is warmer than the rest. Something's behind it.", "Find out what? (Look for a wall that shimmers.)"],
        reminder: "Found the warm wall yet? It's somewhere in the tunnels.", done: &["You went through? Brave. Here, wear this, it was my mother's."], gold: 60.0, reward: Some(1) },
    Quest { name: "Lost Starlight", giver: "Quillon", kind: 3, target: 0, count: 6,
        offer: &["Bits of fallen stars are scattered all over the Hollow. Little sparkles on the floor.", "Bring me news when you've found six of them."],
        reminder: "How many star fragments have you found? I need six.", done: &["Six! They'll make a lovely constellation. Thank you!"], gold: 120.0, reward: None },
    Quest { name: "A Cold Treat", giver: "Pip", kind: 0, target: 4, count: 1,
        offer: &["It's never cold enough for me. Bring me a Frost Pop?"],
        reminder: "Frost Pop? Please? Pretty please?", done: &["Brrrr, perfect! Take my scarf, I'm too warm anyway."], gold: 80.0, reward: Some(2) },
    Quest { name: "The Queen's Mercy", giver: "Fern", kind: 1, target: 5, count: 1,
        offer: &["Queen Thistle only wants someone to see her as more than thorns.", "If you meet her, spare her. Please."],
        reminder: "Have you spared Queen Thistle?", done: &["She's blooming again! Thank you, friend."], gold: 150.0, reward: None },
    Quest { name: "The Ticking Wall", giver: "Gearalda", kind: 2, target: 6, count: 1,
        offer: &["There's a wall in the Depths that ticks out of time. Find out why?"],
        reminder: "The ticking wall... have you found it?", done: &["A whole hidden room?! Here, my bell rings when danger's near. Or so I'm told."], gold: 140.0, reward: Some(3) },
    Quest { name: "Marsh Soup", giver: "Old Grob", kind: 0, target: 7, count: 1,
        offer: &["Hrrm. A Bog Brew would hit the spot. Bring me one?"],
        reminder: "Hrrm. Bog Brew. Still waiting.", done: &["Hrrm! Perfect. Take some gold, slowpoke."], gold: 250.0, reward: None },
    Quest { name: "Remember Her", giver: "Astra", kind: 1, target: 8, count: 1,
        offer: &["Nova was the first of us. She's so angry now.", "If you can, spare her. She deserves to be remembered kindly."],
        reminder: "Nova... did you spare her?", done: &["You did it. Maybe she'll look up again. Take this charm; it's made of old bone."], gold: 200.0, reward: Some(4) },
    Quest { name: "The Old Words", giver: "Hollis the Elder", kind: 4, target: 0, count: 5,
        offer: &["Someone left notes behind the walls of this world, long ago.", "Read five of them, and tell me what they say."],
        reminder: "Have you read five of the old notes? They hide behind shimmering walls.", done: &["...So it was him all along. Thank you, little star."], gold: 300.0, reward: None },
];

/// The four new endings (indices 4-7).
pub fn more_endings() -> Vec<EndingCfg> {
    let e = |title: &str, l: &[&str]| EndingCfg { title: title.into(), lines: lines(l) };
    vec![
        e("TRUE STARLIGHT", &[
            "Everyone you helped is here. Bryn, Marin, Quillon, old Grob, even Hollis the Elder.",
            "They hold up every star fragment you found, and the pieces glow together like a new sky.",
            "The Warden opens the lantern, and nobody has to choose between the Hollow and home.",
            "[Mote] You did everything. You were kind to everyone. Every single one.",
            "Two skies now, one above and one below, and you can visit both.",
        ]),
        e("TWO LIGHTS", &[
            "You rise, and something small and warm rises with you.",
            "[Mote] I'm coming too. I decided. Moths follow the brightest thing, remember?",
            "[Mote] And you're the brightest thing I've ever known.",
            "Up among the stars there's a new one. And right beside it, a tiny moth-shaped light.",
        ]),
        e("THE MOTH WHO STAYED", &[
            "The lantern is breaking. If it goes out, the Hollow goes dark.",
            "[Mote] I can hold it. Moths are good at holding onto light. Go. Go home.",
            "You rise. Below you, one small light keeps the whole Hollow glowing.",
            "Every night you look down, and every night it's still there.",
        ]),
        e("TEN TRIALS", &[
            "Ten hidden guardians tested you, and you answered every one.",
            "Their gifts glow on you like a crown of tiny stars.",
            "The Warden bows. \"You are stronger than anything that ever fell. Go where you like.\"",
            "You rise, and the hidden places of the Hollow light up, one by one, to watch you go.",
        ]),
    ]
}

/// Which ending a finished run earns. The secret ending (3) only comes from its code.
pub fn ending_for_run(run: &RunState, d: &GameData) -> usize {
    let supers = d.enemies.iter().filter(|e| e.superboss).count();
    let fragments = crate::content::fragment_count(d);
    if supers > 0 && run.supers.len() >= supers {
        7
    } else if run.killed == 0 && !d.quests.is_empty() && run.quests_done.len() >= d.quests.len() && run.fragments.len() >= fragments {
        4
    } else if run.killed == 0 && run.friendship >= 90 && run.quests_done.len() >= 3 && !run.mote_left {
        5
    } else if run.killed == 0 {
        0
    } else if run.spared == 0 {
        2
    } else if run.friendship >= 50 && !run.mote_left {
        6
    } else {
        1
    }
}

// ------------------------------------------------------------- the underworld ---

/// Played when Marrow drops the abyss key and the floor opens.
pub const DESCENT: [&str; 7] = [
    "Marrow's bones settle into the dust. Something small and black clatters out of them: an iron key, hot to the touch.",
    "[Marrow] ...No. Not that key. Little star, put it down. That door was sealed for a reason.",
    "The key burns in your hand. Beneath your feet, the floor of the abyss splits open like a mouth.",
    "You fall. Past the dark. Past the deep. Into fire.",
    "[Mote] It's so hot... where ARE we?",
    "[Mote] I don't like this place. It feels like it's been burning forever.",
    "(The way back burns shut behind you. Your progress has been saved here.)",
];

/// Words burned into the walls of the Underworld (one per room).
pub const INSCRIPTIONS: [&str; 4] = [
    "(Words burned into the stone:) HERE THE FIRE IS NEVER PUT OUT, AND THE SMOKE RISES FOREVER.",
    "(Scratched by many hands:) We wept. We ground our teeth. We called for the sky. No one came.",
    "(Carved deep:) Past the burning lake is the outer dark, where no light has ever been. Do not step into it.",
    "(Glowing letters:) The King of this pit was cast down from the highest sky. He fell first, and furthest. He has never stopped burning.",
];

/// The Demon King: ten times Marrow, in every way.
pub fn demon_king() -> EnemyCfg {
    let act = |n: &str, t: &str| ActCfg { name: n.into(), text: t.into(), mercy: 0.0 };
    let l = |v: &[&str]| v.iter().map(|s| s.to_string()).collect::<Vec<_>>();
    EnemyCfg {
        name: "Abaddon".into(),
        flavor: "Abaddon, the Demon King. The fire bends toward him like grass in the wind.".into(),
        spare_text: "The Demon King turns away.".into(),
        max_hp: 1_000_000.0,
        atk: 420.0,
        def: 0.0,
        mercy_needed: f32::MAX,
        color: [0.75, 0.08, 0.06],
        size: 64.0,
        shape: 5,
        pattern: 5,
        patterns: vec![8, 9, 3, 7, 6, 2, 1, 4, 0],
        bullet_speed: 2.4,
        bullet_rate: 3.4,
        xp: 0.0,
        gold: 0.0,
        is_boss: true,
        ends_game: false,
        abyss: true,
        acts: vec![
            act("Defy", "You stand your ground. Abaddon laughs, and the whole pit shakes."),
            act("Remember", "You remind him he was a light once. For a moment, the flames dim."),
            act("Endure", "You grit your teeth and keep shining."),
        ],
        intro: l(&[
            "[Abaddon] A star. In MY pit. How long since one of you fell this far?",
            "[Abaddon] I was a light once, brighter than all of you. I fell first, and furthest.",
            "[Abaddon] The bone-keeper lent you his strength? Then I will lend you mine. A hundred thousand. A thousand.",
            "[Abaddon] It will not be enough.",
            "[Mote] ...I'm right here. Whatever happens. I'm right here.",
        ]),
        after_spare: vec![],
        after_kill: vec![],
        superboss: false,
        music: -1,
        status: 1,
        survive_turns: 1000,
        demon: true,
        samiel: false,
    }
}

/// The ninth ending (index 8): escaping the Underworld.
pub fn underworld_ending() -> EndingCfg {
    EndingCfg {
        title: "OUT OF THE FIRE".into(),
        lines: lines(&[
            "You climb out of the Underworld, and the fire climbs with you... and turns gold.",
            "Even the deepest pit has a little light in it now. Yours.",
            "[Marrow] I have kept the abyss for ten thousand years. I never once saw anyone come back up.",
            "[Mote] We did it. We actually did it. Can we go home now? Please?",
            "The stars come down to meet you. Far below, a great fire is quietly burning down.",
        ]),
    }
}

// -------------------------------------------------------------------- Samiel ---

/// Samiel waits in the hall before the Warden, but only for a star that has
/// put out lights and spared none.
pub fn samiel_waits(run: &RunState) -> bool {
    run.spared == 0 && run.killed >= 15
}

/// Samiel, the Tallykeeper. One HP, and he has never once needed more.
pub fn samiel() -> EnemyCfg {
    let act = |n: &str, t: &str| ActCfg { name: n.into(), text: t.into(), mercy: 0.0 };
    let l = |v: &[&str]| v.iter().map(|s| s.to_string()).collect::<Vec<_>>();
    EnemyCfg {
        name: "Samiel".into(),
        flavor: "Samiel leans on his tally-staff. ATK 100. DEF 100. 1 HP. He's never needed a second one.".into(),
        spare_text: "You walk past the sleeping Tallykeeper.".into(),
        max_hp: 1.0,
        atk: 100.0,
        def: 100.0,
        mercy_needed: f32::MAX,
        color: [0.78, 0.8, 0.9],
        size: 46.0,
        shape: 6,
        pattern: 0,
        patterns: vec![],
        bullet_speed: 1.0,
        bullet_rate: 1.0,
        xp: 300.0,
        gold: 0.0,
        is_boss: true,
        ends_game: false,
        abyss: false,
        acts: vec![
            act("Count", "You try to count the marks on his staff. You lose track somewhere past forty."),
            act("Stare", "You stare at Samiel. Samiel stares back. He is much better at it."),
            act("Joke", "You tell a joke. Samiel snorts. \"...Okay, that one was decent. Still no.\""),
            act("Cheat", "\"If Samiel's going to cheat, so am I.\""),
        ],
        intro: l(&[
            "[Samiel] Hey. Little star. Hold up a second.",
            "[Samiel] I keep the tally down here. Every light that goes out, I carve a mark.",
            "[Samiel] My staff used to be smooth, you know. Then you came along.",
            "[Samiel] The Warden's too tired to stop you. Somebody's gotta try. Guess it's me.",
            "[Samiel] I've been saving up, by the way. Every mark made me a little stronger. A hundred times stronger, give or take.",
            "[Samiel] One point of life. That's all I've got. Think you can land a single hit?",
            "[Samiel] ...Yeah. Me neither.",
        ]),
        after_spare: vec![],
        after_kill: l(&[
            "[Samiel] ...Huh. So that's what it feels like. Being a mark.",
            "[Samiel] Don't worry about the tally. Somebody else will pick it up.",
            "[Samiel] ...They always do.",
            "The staff falls and rolls to your feet. Every mark on it is still glowing.",
        ]),
        superboss: false,
        music: -1,
        status: 0,
        survive_turns: 0,
        demon: false,
        samiel: true,
    }
}

/// What Samiel says after your move, before each of his attacks.
pub const SAMIEL_LINES: [&str; 49] = [
    "[Samiel] Let's skip the warm-up.",
    "[Samiel] Huh. Still shining. Most of them are dim by now.",
    "[Samiel] Blue ones only hurt if you move. Stand still. You're good at standing over things.",
    "[Samiel] These are my lanterns. They don't light much. Mostly they burn.",
    "[Samiel] You know what's heavy? Counting. Let me show you heavy.",
    "[Samiel] It's raining. Down here it's always raining something.",
    "[Samiel] Keep the beat, star. Move. Stop. Move.",
    "[Samiel] Every mark on my staff had a name. You didn't ask any of them.",
    "[Samiel] Round and round. Like the count.",
    "[Samiel] Here's a thought: what if you just... stopped?",
    "[Samiel] That was the warm-up, by the way. Now the real list.",
    "[Samiel] Two walls. One star. Simple math.",
    "[Samiel] Watch the floor. Watch the ceiling. Watch everything.",
    "[Samiel] Sideways now. Keep up.",
    "[Samiel] Blue and white, all mixed up. Good luck sorting it.",
    "[Samiel] Stay in your lane. You're good at lanes. You walked one straight through everybody.",
    "[Samiel] The box is getting smaller. Or you are.",
    "[Samiel] A little fan mail from my staff.",
    "[Samiel] These ones bounce. Like your excuses.",
    "[Samiel] Wobbly. Like your aim when it mattered.",
    "[Samiel] From the corners. There's no corner you can hide in.",
    "[Samiel] Closing in. Feels familiar? It's how they felt.",
    "[Samiel] Down you go. And up comes the rain.",
    "[Samiel] Two lanterns, both turning. Pick a direction.",
    "[Samiel] Floors falling on you. Watch for the gap.",
    "[Samiel] ...Yeah. Didn't think so.",
    "[Samiel] Mind the buttons, by the way. They're mine now.",
    "[Samiel] Hunting you now. Like you hunted them.",
    "[Samiel] Blue flood. Don't flinch.",
    "[Samiel] A grid. You're a dot on it. Same as everyone.",
    "[Samiel] Five lanterns. One for every hundred marks.",
    "[Samiel] Wall. Other wall. Wall. Other wall.",
    "[Samiel] A ring, just for you. It follows you around. Like guilt.",
    "[Samiel] Stairs. You won't be climbing these.",
    "[Samiel] Spin. Spin. Spin.",
    "[Samiel] No warning this time. You didn't give them one either.",
    "[Samiel] Two channels. Only one of you.",
    "[Samiel] Sideways rain. Down here, even the weather's mad at you.",
    "[Samiel] Left to right. Right to left. Like reading a list of names.",
    "[Samiel] Blue one way, white the other. Think fast.",
    "[Samiel] Honestly? Even I don't know what's coming next.",
    "[Samiel] Still here. Heh. I'd be impressed if I weren't so tired.",
    "[Samiel] I used to sleep twenty hours a day. You're cutting into that.",
    "[Samiel] The Warden counts stars. I count the ones that go out. Guess which job is busier.",
    "[Samiel] Ever wonder who keeps count of the counters?",
    "[Samiel] Okay. I'm actually trying now. Like, really trying.",
    "[Samiel] Almost done. Almost.",
    "[Samiel] I'll level with you. My arms are getting heavy.",
    "[Samiel] Alright. Here it comes. Everything I've got. All of it.",
];

/// Samiel's offer, shown at the start of the mercy turn.
pub const SAMIEL_OFFER: &str = "[Samiel] ...Look. I'm tired. You're tired. Let's call it here.
Spare me, and I'll let you walk on through. Promise.";

/// The turn Samiel offers his false mercy.
pub const SAMIEL_MERCY_TURN: u32 = 25;
/// From this turn on, bones cover your menu buttons.
pub const SAMIEL_MENU_TURN: u32 = 26;
/// The final attack; the turn after it is the endless "last verse".
pub const SAMIEL_FINAL_TURN: u32 = 48;

/// Said, one by one, while Samiel refuses to end his turn.
pub const SAMIEL_STALL: [&str; 8] = [
    "Here it comes. My last verse.",
    "...",
    "Notice anything? You're not getting a turn.",
    "If I never finish my turn, you never finish yours.",
    "So we just... stay here. Forever. Fine by me.",
    "...",
    "...I'm gonna close my eyes for a sec. Don't go anywhere.",
    "...zzz...",
];
