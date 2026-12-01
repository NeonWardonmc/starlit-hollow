//! Discord Rich Presence. Runs on a background thread so a missing or slow
//! Discord client never stalls the game; it retries every few seconds.

use discord_rich_presence::activity::{Activity, Assets, Timestamps};
use discord_rich_presence::{DiscordIpc, DiscordIpcClient};
use std::sync::mpsc::{channel, Receiver, RecvTimeoutError, Sender};
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

pub const BETA_TAG: &str = "(beta - unreleased)";

#[derive(Clone, PartialEq, Default)]
pub struct Status {
    pub app_id: String,
    pub details: String,
    pub state: String,
}

pub struct Presence {
    tx: Sender<Status>,
    last: Option<Status>,
    connected_rx: Receiver<bool>,
    pub connected: bool,
}

impl Presence {
    pub fn start() -> Self {
        let (tx, rx) = channel();
        let (ctx, connected_rx) = channel();
        std::thread::spawn(move || worker(rx, ctx));
        Self { tx, last: None, connected_rx, connected: false }
    }

    /// Cheap to call every frame: only forwards changes.
    pub fn set(&mut self, s: Status) {
        while let Ok(c) = self.connected_rx.try_recv() {
            self.connected = c;
        }
        if self.last.as_ref() != Some(&s) {
            let _ = self.tx.send(s.clone());
            self.last = Some(s);
        }
    }
}

fn worker(rx: Receiver<Status>, connected: Sender<bool>) {
    let start_ms = SystemTime::now().duration_since(UNIX_EPOCH).map(|d| d.as_millis() as i64).unwrap_or(0);
    let mut client: Option<(String, DiscordIpcClient)> = None;
    let mut want: Option<Status> = None;
    let mut dirty = false;
    let mut last_try: Option<Instant> = None;
    let mut last_send: Option<Instant> = None;

    let drop_client = |client: &mut Option<(String, DiscordIpcClient)>| {
        if let Some((_, mut c)) = client.take() {
            let _ = c.clear_activity();
            let _ = c.close();
            let _ = connected.send(false);
        }
    };

    loop {
        match rx.recv_timeout(Duration::from_millis(500)) {
            Ok(s) => {
                want = Some(s);
                while let Ok(s) = rx.try_recv() {
                    want = Some(s);
                }
                dirty = true;
            }
            Err(RecvTimeoutError::Disconnected) => {
                drop_client(&mut client);
                return;
            }
            Err(RecvTimeoutError::Timeout) => {}
        }
        let Some(s) = want.clone() else { continue };
        let id = s.app_id.trim().to_string();

        if id.is_empty() || client.as_ref().is_some_and(|(cur, _)| *cur != id) {
            drop_client(&mut client);
            last_try = None;
            if id.is_empty() {
                continue;
            }
        }

        if client.is_none() {
            if last_try.is_some_and(|t| t.elapsed() < Duration::from_secs(8)) {
                continue;
            }
            last_try = Some(Instant::now());
            let mut c = DiscordIpcClient::new(&id);
            if c.connect().is_err() {
                continue;
            }
            client = Some((id.clone(), c));
            let _ = connected.send(true);
            dirty = true;
        }

        // Discord rate-limits presence updates, so batch rapid changes.
        if !dirty || last_send.is_some_and(|t| t.elapsed() < Duration::from_secs(4)) {
            continue;
        }
        let Some((_, c)) = client.as_mut() else { continue };
        let act = Activity::new()
            .details(s.details.as_str())
            .state(s.state.as_str())
            .timestamps(Timestamps::new().start(start_ms))
            .assets(Assets::new().large_image("logo").large_text(format!("Starlit Hollow {BETA_TAG}")));
        if c.set_activity(act).is_ok() {
            eprintln!("[discord] presence: {} | {}", s.details, s.state);
            dirty = false;
            last_send = Some(Instant::now());
        } else {
            // Discord was closed; reconnect on the next pass.
            drop_client(&mut client);
        }
    }
}
