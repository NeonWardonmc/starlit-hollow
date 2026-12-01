//! Chiptune music and sound effects, synthesized in code (no audio files).
//!
//! Sound effects are built at startup. The 16 music tracks are composed on a
//! background thread from a fixed seed per track, then handed to the mixer as
//! WAV bytes as they finish, so the game starts instantly.

use macroquad::audio::{load_sound_from_bytes, play_sound, set_sound_volume, stop_sound, PlaySoundParams, Sound};
use std::cell::RefCell;
use std::f32::consts::TAU;
use std::sync::mpsc::{channel, Receiver};

const RATE: u32 = 22050;

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Track {
    Title,
    Area(usize),
    Battle,
    Boss,
    Final,
    Ending,
    GameOver,
    /// each area boss has its own theme (0-8)
    BossTheme(usize),
    Marrow,
    Superboss,
    Underworld,
    DemonKing,
    Samiel,
}

/// Names for the admin panel's music picker, by track number.
pub const TRACK_NAMES: [&str; 30] = [
    "Title", "Mossfall Cave", "Glasswater Bridge", "Emberroot Tunnels", "Whispering Archives", "Frostlight Grotto",
    "Lumen Gardens", "Clockwork Depths", "Duskmire Marsh", "Starfall Crater", "The Hollow Spire", "Battle", "Boss",
    "Final boss", "Ending", "Game over", "Old Mother Moss", "The Tidecaller", "Cinder King Kol", "The Archivist",
    "Rimeheart", "Queen Thistle", "Grand Mainspring", "Bogfather Grum", "Nova", "Marrow", "Superboss",
    "The Underworld", "The Demon King", "Samiel",
];

impl Track {
    pub fn from_index(i: usize) -> Track {
        match i {
            0 => Track::Title,
            1..=10 => Track::Area(i - 1),
            11 => Track::Battle,
            12 => Track::Boss,
            13 => Track::Final,
            14 => Track::Ending,
            15 => Track::GameOver,
            16..=24 => Track::BossTheme(i - 16),
            25 => Track::Marrow,
            26 => Track::Superboss,
            27 => Track::Underworld,
            28 => Track::DemonKing,
            _ => Track::Samiel,
        }
    }

    fn index(self) -> usize {
        match self {
            Track::Title => 0,
            Track::Area(a) => 1 + a.min(9),
            Track::Battle => 11,
            Track::Boss => 12,
            Track::Final => 13,
            Track::Ending => 14,
            Track::GameOver => 15,
            Track::BossTheme(a) => 16 + a.min(8),
            Track::Marrow => 25,
            Track::Superboss => 26,
            Track::Underworld => 27,
            Track::DemonKing => 28,
            Track::Samiel => 29,
        }
    }
}

const TRACK_COUNT: usize = 30;

#[derive(Clone, Copy)]
pub enum Sfx {
    Blip,
    Move,
    Select,
    Back,
    Hit,
    Hurt,
    Spare,
    Heal,
    Save,
    Door,
    Buy,
    LevelUp,
    Equip,
    Encounter,
    Deny,
}

const SFX_COUNT: usize = 15;

struct Audio {
    sfx: Vec<Sound>,
    music: Vec<Option<Sound>>,
    rx: Receiver<(usize, Vec<u8>)>,
    playing: Option<usize>,
    wanted: Option<usize>,
    music_vol: f32,
    sfx_vol: f32,
    last_blip: f64,
}

thread_local! {
    static AUDIO: RefCell<Option<Audio>> = const { RefCell::new(None) };
}

fn with<R>(f: impl FnOnce(&mut Audio) -> R) -> Option<R> {
    AUDIO.with(|a| a.borrow_mut().as_mut().map(f))
}

/// Native `load_sound_from_bytes` never actually waits, so poll it once.
fn load_now(bytes: &[u8]) -> Option<Sound> {
    let mut fut = std::pin::pin!(load_sound_from_bytes(bytes));
    let mut cx = std::task::Context::from_waker(std::task::Waker::noop());
    match fut.as_mut().poll(&mut cx) {
        std::task::Poll::Ready(Ok(s)) => Some(s),
        _ => None,
    }
}

pub fn init() {
    let sfx: Vec<Sound> = (0..SFX_COUNT).filter_map(|i| load_now(&wav(&make_sfx(i)))).collect();
    if sfx.len() != SFX_COUNT {
        eprintln!("[audio] couldn't load sound effects; continuing without sound");
        return;
    }
    let (tx, rx) = channel();
    // Title first so the menu has music almost immediately.
    std::thread::spawn(move || {
        let mut order: Vec<usize> = (0..TRACK_COUNT).collect();
        order.sort_by_key(|&i| if i == 0 { 0 } else { 1 });
        for i in order {
            if tx.send((i, wav(&compose(i)))).is_err() {
                return;
            }
        }
    });
    AUDIO.with(|a| {
        *a.borrow_mut() = Some(Audio {
            sfx,
            music: (0..TRACK_COUNT).map(|_| None).collect(),
            rx,
            playing: None,
            wanted: None,
            music_vol: 0.5,
            sfx_vol: 0.7,
            last_blip: 0.0,
        })
    });
}

/// Call once a frame: loads finished tracks and starts the wanted one.
pub fn update(music_vol: f32, sfx_vol: f32) {
    with(|a| {
        while let Ok((i, bytes)) = a.rx.try_recv() {
            a.music[i] = load_now(&bytes);
        }
        a.sfx_vol = sfx_vol.clamp(0.0, 1.0);
        let vol = music_vol.clamp(0.0, 1.0);
        if (vol - a.music_vol).abs() > 0.001 {
            a.music_vol = vol;
            if let Some(Some(s)) = a.playing.map(|p| &a.music[p]) {
                set_sound_volume(s, vol);
            }
        }
        if a.wanted != a.playing {
            if let Some(Some(s)) = a.playing.map(|p| &a.music[p]) {
                stop_sound(s);
            }
            a.playing = None;
            if let Some(w) = a.wanted {
                if let Some(s) = &a.music[w] {
                    play_sound(s, PlaySoundParams { looped: true, volume: a.music_vol });
                    a.playing = Some(w);
                }
            }
        }
    });
}

pub fn music(t: Option<Track>) {
    with(|a| a.wanted = t.map(Track::index));
}

pub fn sfx(s: Sfx) {
    with(|a| {
        if matches!(s, Sfx::Blip) {
            let now = macroquad::time::get_time();
            if now - a.last_blip < 0.05 {
                return;
            }
            a.last_blip = now;
        }
        play_sound(&a.sfx[s as usize], PlaySoundParams { looped: false, volume: a.sfx_vol });
    });
}

// ------------------------------------------------------------- synthesis ---

fn wav(samples: &[f32]) -> Vec<u8> {
    let data_len = (samples.len() * 2) as u32;
    let mut v = Vec::with_capacity(44 + data_len as usize);
    v.extend_from_slice(b"RIFF");
    v.extend_from_slice(&(36 + data_len).to_le_bytes());
    v.extend_from_slice(b"WAVEfmt ");
    v.extend_from_slice(&16u32.to_le_bytes());
    v.extend_from_slice(&1u16.to_le_bytes()); // PCM
    v.extend_from_slice(&1u16.to_le_bytes()); // mono
    v.extend_from_slice(&RATE.to_le_bytes());
    v.extend_from_slice(&(RATE * 2).to_le_bytes());
    v.extend_from_slice(&2u16.to_le_bytes());
    v.extend_from_slice(&16u16.to_le_bytes());
    v.extend_from_slice(b"data");
    v.extend_from_slice(&data_len.to_le_bytes());
    for s in samples {
        let i = (s.clamp(-1.0, 1.0) * 32000.0) as i16;
        v.extend_from_slice(&i.to_le_bytes());
    }
    v
}

#[derive(Clone, Copy)]
enum Wave {
    Square(f32),
    Triangle,
    Noise,
    Sine,
}

struct Noise(u32);
impl Noise {
    fn next(&mut self) -> f32 {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 17;
        self.0 ^= self.0 << 5;
        (self.0 as f32 / u32::MAX as f32) * 2.0 - 1.0
    }
}

fn midi(n: f32) -> f32 {
    440.0 * 2f32.powf((n - 69.0) / 12.0)
}

/// Adds one note to `buf`. `slide` is the frequency multiplier reached by the end.
#[allow(clippy::too_many_arguments)]
fn note(buf: &mut [f32], start: f32, dur: f32, freq: f32, slide: f32, wave: Wave, vol: f32, decay: f32) {
    let s0 = (start * RATE as f32) as usize;
    let n = (dur * RATE as f32) as usize;
    let mut phase = 0.0f32;
    let mut noise = Noise(0x9E37_79B9 ^ (s0 as u32).wrapping_mul(2654435761) | 1);
    let mut held = 0.0;
    for i in 0..n {
        let Some(out) = buf.get_mut(s0 + i) else { break };
        let t = i as f32 / RATE as f32;
        let k = i as f32 / n as f32;
        let f = freq * (1.0 + (slide - 1.0) * k);
        phase = (phase + f / RATE as f32).fract();
        let v = match wave {
            Wave::Square(d) => {
                if phase < d {
                    1.0
                } else {
                    -1.0
                }
            }
            Wave::Triangle => 1.0 - 4.0 * (phase - 0.5).abs(),
            Wave::Sine => (phase * TAU).sin(),
            Wave::Noise => {
                // Sample-and-hold noise; `freq` sets how often it changes.
                if phase < f / RATE as f32 || i == 0 {
                    held = noise.next();
                }
                held
            }
        };
        let attack = (t / 0.004).min(1.0);
        let release = ((n - i) as f32 / (0.012 * RATE as f32)).min(1.0);
        let env = attack * release * (-t * decay).exp();
        *out += v * vol * env;
    }
}

fn make_sfx(i: usize) -> Vec<f32> {
    let len = [0.03, 0.05, 0.12, 0.12, 0.2, 0.3, 0.45, 0.4, 0.6, 0.2, 0.2, 0.7, 0.15, 0.3, 0.2][i];
    let mut b = vec![0.0; (len * RATE as f32) as usize + 1];
    let sq = Wave::Square(0.5);
    match i {
        0 => note(&mut b, 0.0, 0.03, 880.0, 1.0, Wave::Square(0.5), 0.25, 30.0),
        1 => note(&mut b, 0.0, 0.05, 660.0, 1.0, Wave::Square(0.25), 0.25, 20.0),
        2 => {
            note(&mut b, 0.0, 0.05, 660.0, 1.0, sq, 0.25, 5.0);
            note(&mut b, 0.05, 0.07, 990.0, 1.0, sq, 0.25, 5.0);
        }
        3 => {
            note(&mut b, 0.0, 0.05, 880.0, 1.0, sq, 0.22, 5.0);
            note(&mut b, 0.05, 0.07, 587.0, 1.0, sq, 0.22, 5.0);
        }
        4 => {
            note(&mut b, 0.0, 0.2, 1800.0, 1.0, Wave::Noise, 0.35, 18.0);
            note(&mut b, 0.0, 0.15, 300.0, 0.3, sq, 0.3, 12.0);
        }
        5 => {
            note(&mut b, 0.0, 0.3, 420.0, 0.35, Wave::Square(0.3), 0.35, 6.0);
            note(&mut b, 0.0, 0.12, 2500.0, 1.0, Wave::Noise, 0.2, 20.0);
        }
        6 => {
            for (k, m) in [72.0, 76.0, 79.0, 84.0].iter().enumerate() {
                note(&mut b, k as f32 * 0.07, 0.2, midi(*m), 1.0, Wave::Square(0.25), 0.2, 6.0);
            }
        }
        7 => {
            for (k, m) in [67.0, 71.0, 74.0, 79.0].iter().enumerate() {
                note(&mut b, k as f32 * 0.06, 0.22, midi(*m), 1.0, Wave::Triangle, 0.45, 5.0);
            }
        }
        8 => {
            note(&mut b, 0.0, 0.6, midi(84.0), 1.0, Wave::Triangle, 0.4, 4.0);
            note(&mut b, 0.12, 0.48, midi(91.0), 1.0, Wave::Triangle, 0.3, 4.0);
            note(&mut b, 0.0, 0.6, midi(96.0), 1.0, Wave::Sine, 0.12, 6.0);
        }
        9 => note(&mut b, 0.0, 0.2, 500.0, 0.4, Wave::Noise, 0.25, 8.0),
        10 => {
            note(&mut b, 0.0, 0.06, 988.0, 1.0, sq, 0.22, 4.0);
            note(&mut b, 0.06, 0.14, 1319.0, 1.0, sq, 0.22, 6.0);
        }
        11 => {
            for (k, m) in [67.0, 72.0, 76.0, 79.0, 84.0].iter().enumerate() {
                let d = if k == 4 { 0.3 } else { 0.09 };
                note(&mut b, k as f32 * 0.09, d, midi(*m), 1.0, Wave::Square(0.25), 0.22, 3.0);
            }
        }
        12 => {
            note(&mut b, 0.0, 0.15, 220.0, 2.0, Wave::Square(0.125), 0.22, 10.0);
            note(&mut b, 0.0, 0.08, 4000.0, 1.0, Wave::Noise, 0.12, 30.0);
        }
        13 => {
            for k in 0..3 {
                note(&mut b, k as f32 * 0.08, 0.07, 700.0 + k as f32 * 250.0, 1.0, sq, 0.22, 2.0);
            }
        }
        _ => note(&mut b, 0.0, 0.2, 110.0, 0.9, Wave::Square(0.5), 0.25, 4.0),
    }
    b
}

// ----------------------------------------------------------------- music ---

const MAJOR: [i32; 7] = [0, 2, 4, 5, 7, 9, 11];
const MINOR: [i32; 7] = [0, 2, 3, 5, 7, 8, 10];
const DORIAN: [i32; 7] = [0, 2, 3, 5, 7, 9, 10];
const LYDIAN: [i32; 7] = [0, 2, 4, 6, 7, 9, 11];
const PHRYGIAN: [i32; 7] = [0, 1, 3, 5, 7, 8, 10];

struct Style {
    bpm: f32,
    root: i32,
    scale: [i32; 7],
    prog: [i32; 4],
    /// 0 none, 1 soft, 2 full, 3 driving
    drums: u8,
    arp: bool,
    lead: Wave,
    /// how many melody notes per bar, roughly
    busy: f32,
}

fn style(i: usize) -> Style {
    let s = |bpm, root, scale, prog, drums, arp, lead, busy| Style { bpm, root, scale, prog, drums, arp, lead, busy };
    match i {
        0 => s(84.0, 62, LYDIAN, [0, 3, 4, 2], 0, true, Wave::Triangle, 0.35),
        1 => s(96.0, 60, MAJOR, [0, 5, 3, 4], 1, false, Wave::Square(0.25), 0.45),
        2 => s(88.0, 65, LYDIAN, [0, 1, 0, 4], 0, true, Wave::Triangle, 0.35),
        3 => s(120.0, 57, MINOR, [0, 5, 6, 4], 2, false, Wave::Square(0.25), 0.5),
        4 => s(76.0, 62, DORIAN, [0, 3, 0, 4], 1, true, Wave::Square(0.125), 0.3),
        5 => s(80.0, 64, MINOR, [0, 3, 5, 4], 0, true, Wave::Triangle, 0.35),
        6 => s(104.0, 67, MAJOR, [0, 3, 4, 0], 1, false, Wave::Square(0.25), 0.5),
        7 => s(126.0, 59, DORIAN, [0, 0, 3, 4], 3, true, Wave::Square(0.125), 0.45),
        8 => s(82.0, 55, MINOR, [0, 6, 5, 4], 1, false, Wave::Square(0.5), 0.35),
        9 => s(92.0, 61, LYDIAN, [0, 4, 5, 3], 1, true, Wave::Triangle, 0.4),
        10 => s(70.0, 58, MINOR, [0, 5, 3, 4], 0, true, Wave::Square(0.25), 0.3),
        11 => s(150.0, 57, MINOR, [0, 5, 6, 4], 3, true, Wave::Square(0.25), 0.6),
        12 => s(160.0, 52, PHRYGIAN, [0, 1, 5, 4], 3, true, Wave::Square(0.25), 0.65),
        13 => s(132.0, 50, MINOR, [0, 5, 3, 4], 3, true, Wave::Square(0.5), 0.6),
        14 => s(72.0, 60, MAJOR, [0, 4, 5, 3], 0, true, Wave::Triangle, 0.35),
        15 => s(60.0, 57, MINOR, [0, 5, 3, 4], 0, false, Wave::Triangle, 0.25),
        // area boss themes
        16 => s(140.0, 50, DORIAN, [0, 3, 4, 0], 3, true, Wave::Square(0.25), 0.55),
        17 => s(136.0, 53, MINOR, [0, 5, 4, 6], 3, true, Wave::Triangle, 0.55),
        18 => s(152.0, 52, PHRYGIAN, [0, 1, 0, 4], 3, true, Wave::Square(0.5), 0.6),
        19 => s(128.0, 57, DORIAN, [0, 2, 3, 4], 3, true, Wave::Square(0.125), 0.5),
        20 => s(144.0, 56, MINOR, [0, 6, 5, 4], 3, true, Wave::Triangle, 0.6),
        21 => s(148.0, 55, MAJOR, [0, 3, 5, 4], 3, true, Wave::Square(0.25), 0.6),
        22 => s(160.0, 47, DORIAN, [0, 0, 1, 4], 3, true, Wave::Square(0.125), 0.65),
        23 => s(120.0, 45, MINOR, [0, 5, 6, 4], 3, false, Wave::Square(0.5), 0.5),
        24 => s(156.0, 54, LYDIAN, [0, 4, 5, 3], 3, true, Wave::Square(0.25), 0.65),
        // Marrow, and the superbosses
        25 => s(172.0, 46, PHRYGIAN, [0, 1, 5, 1], 3, true, Wave::Square(0.5), 0.7),
        26 => s(166.0, 49, MINOR, [0, 6, 3, 1], 3, true, Wave::Square(0.25), 0.7),
        // the Underworld: slow and low; the Demon King: as fast and harsh as it gets
        27 => s(64.0, 40, PHRYGIAN, [0, 1, 0, 6], 1, true, Wave::Square(0.5), 0.3),
        28 => s(188.0, 38, PHRYGIAN, [0, 1, 4, 1], 3, true, Wave::Square(0.5), 0.75),
        // Samiel: quick, bouncy and a little too relaxed for what's happening
        _ => s(176.0, 50, DORIAN, [0, 0, 3, 6], 3, true, Wave::Triangle, 0.8),
    }
}

struct Rng(u64);
impl Rng {
    fn next(&mut self) -> u64 {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 7;
        self.0 ^= self.0 << 17;
        self.0
    }
    fn f(&mut self) -> f32 {
        (self.next() % 10_000) as f32 / 10_000.0
    }
    fn range(&mut self, lo: i32, hi: i32) -> i32 {
        lo + (self.next() % (hi - lo).max(1) as u64) as i32
    }
}

fn pitch(st: &Style, degree: i32, octave: i32) -> f32 {
    let o = degree.div_euclid(7);
    let s = st.scale[degree.rem_euclid(7) as usize];
    midi((st.root + s + 12 * (o + octave)) as f32)
}

/// One 2-bar phrase: (step, length in steps, scale degree).
fn phrase(rng: &mut Rng, st: &Style, bar0: usize) -> Vec<(usize, usize, i32)> {
    let mut v = vec![];
    let mut step = 0;
    let mut deg = st.prog[bar0 % 4] + [0, 2, 4][rng.range(0, 3) as usize];
    while step < 32 {
        let strong = step % 8 == 0;
        let len = if rng.f() < st.busy { 2 } else if rng.f() < 0.6 { 4 } else { 6 };
        let len = len.min(32 - step);
        if strong || rng.f() < 0.85 {
            let chord = st.prog[(bar0 + step / 16) % 4];
            if strong {
                // land on a chord tone
                let tones = [chord, chord + 2, chord + 4];
                deg = *tones.iter().min_by_key(|t| (*t - deg).abs()).unwrap();
            } else {
                deg += [-2, -1, -1, 1, 1, 2, 0][rng.range(0, 7) as usize];
                deg = deg.clamp(-2, 11);
            }
            v.push((step, len, deg));
        }
        step += len;
    }
    v
}

fn compose(i: usize) -> Vec<f32> {
    let st = style(i);
    let mut rng = Rng(0xC0FFEE ^ (i as u64 + 1).wrapping_mul(0x9E37_79B9_7F4A_7C15));
    let step_t = 60.0 / st.bpm / 4.0;
    let bars = 8;
    let total = bars as f32 * 16.0 * step_t;
    let mut buf = vec![0.0f32; (total * RATE as f32) as usize];

    // melody: A A' B A
    let a = phrase(&mut rng, &st, 0);
    let mut a2 = a.clone();
    if let Some(last) = a2.last_mut() {
        last.2 = st.prog[1];
    }
    let b = phrase(&mut rng, &st, 2);
    let mut a3 = a.clone();
    if let Some(last) = a3.last_mut() {
        last.2 = 7;
    }
    for (p, ph) in [a, a2, b, a3].iter().enumerate() {
        for &(s, len, d) in ph {
            let start = (p * 32 + s) as f32 * step_t;
            let dur = len as f32 * step_t * 0.92;
            note(&mut buf, start, dur, pitch(&st, d, 1), 1.0, st.lead, 0.16, 1.5);
            // soft echo for calm tracks
            if st.drums <= 1 {
                note(&mut buf, start + step_t * 3.0, dur, pitch(&st, d, 1), 1.0, st.lead, 0.05, 2.0);
            }
        }
    }

    for bar in 0..bars {
        let chord = st.prog[bar % 4];
        let t0 = bar as f32 * 16.0 * step_t;
        // bass
        let pattern: &[usize] = match st.drums {
            3 => &[0, 2, 4, 6, 8, 10, 12, 14],
            2 => &[0, 4, 6, 8, 12],
            _ => &[0, 8],
        };
        for (k, &s) in pattern.iter().enumerate() {
            let len = if st.drums >= 2 { 2.0 } else { 8.0 };
            let d = if k % 4 == 3 { chord + 4 } else { chord };
            note(&mut buf, t0 + s as f32 * step_t, len * step_t * 0.9, pitch(&st, d, -1), 1.0, Wave::Triangle, 0.32, 0.8);
        }
        // arpeggio
        if st.arp {
            for s in 0..16 {
                let d = chord + [0, 2, 4, 7][s % 4];
                note(&mut buf, t0 + s as f32 * step_t, step_t * 0.8, pitch(&st, d, 0), 1.0, Wave::Square(0.125), 0.045, 6.0);
            }
        } else {
            // sustained pad chord
            for d in [chord, chord + 2, chord + 4] {
                note(&mut buf, t0, 16.0 * step_t * 0.98, pitch(&st, d, 0), 1.0, Wave::Triangle, 0.05, 0.3);
            }
        }
        // drums
        for s in 0..16 {
            let t = t0 + s as f32 * step_t;
            let kick = match st.drums {
                1 => s == 0 || s == 8,
                2 => s == 0 || s == 8 || s == 10,
                3 => s % 4 == 0,
                _ => false,
            };
            if kick {
                note(&mut buf, t, 0.14, 150.0, 0.3, Wave::Sine, 0.5, 14.0);
            }
            if st.drums >= 2 && (s == 4 || s == 12) {
                note(&mut buf, t, 0.12, 6000.0, 1.0, Wave::Noise, 0.16, 22.0);
            }
            if st.drums >= 1 && s % 2 == 0 {
                let v = if st.drums == 1 { 0.03 } else { 0.05 };
                note(&mut buf, t, 0.03, 11000.0, 1.0, Wave::Noise, v, 60.0);
            }
        }
    }

    // gentle limiter
    let peak = buf.iter().fold(0.0f32, |m, s| m.max(s.abs())).max(0.01);
    let g = (0.8 / peak).min(1.0);
    buf.iter_mut().for_each(|s| *s *= g);
    buf
}

#[cfg(test)]
mod tests {
    #[test]
    fn all_tracks_compose() {
        for i in 0..super::TRACK_COUNT {
            let b = super::compose(i);
            assert!(b.len() > 22050 * 5, "track {i} too short");
            assert!(b.iter().all(|s| s.is_finite()));
        }
        for i in 0..super::SFX_COUNT {
            assert!(!super::make_sfx(i).is_empty());
        }
    }
}
