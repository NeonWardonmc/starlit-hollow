//! Connection between the game and the separate admin window.
//!
//! The admin window is this same executable started with `--admin <port> <token>`.
//! They talk over a localhost socket using one JSON message per line. A random
//! token, passed on the command line, means only the window the game opened
//! itself can connect.

use crate::data::*;
use serde::{Deserialize, Serialize};
use std::io::{BufRead, BufReader, Write};
use std::net::{TcpListener, TcpStream};
use std::process::{Child, Command};
use std::sync::mpsc::{channel, Receiver};

#[derive(Clone, Copy, Default, PartialEq, Serialize, Deserialize)]
pub struct BattleInfo {
    pub enemy: usize,
    pub hp: f32,
    pub mercy: f32,
}

#[derive(Clone, Copy, Serialize, Deserialize)]
pub enum Req {
    StartBattle(usize),
    Teleport(usize),
    SaveData,
    ReloadData,
    ResetData,
    RefreshContent,
    SaveGame,
    LoadGame,
    DeleteSave,
    ResetRecords,
    NewGame,
    EndBattle(bool),
    FullHeal,
}

/// Admin window -> game
#[derive(Serialize, Deserialize)]
pub enum ToGame {
    Hello(String),
    Data(GameData),
    Run(RunState),
    Cheats(Cheats),
    Battle(BattleInfo),
    Pause(bool),
    Req(Req),
    /// New admin password, already hashed.
    SetPassword(String),
    /// Scripted events from the admin panel's Live tab.
    Event(GameEvent),
}

#[derive(Clone, Serialize, Deserialize)]
pub enum GameEvent {
    /// play these lines as a cutscene ("[Name] text" sets the speaker)
    Dialogue(Vec<String>),
    Toast(String),
    /// put this enemy on the map next to the player
    SpawnHere(usize),
    /// play this music track (-1 = back to normal)
    Music(i32),
    Flash,
}

/// Game -> admin window, sent ~10 times a second.
#[derive(Default, Serialize, Deserialize)]
pub struct Snapshot {
    /// Only included when the game's copy changed (connect, reload, reset).
    pub data: Option<GameData>,
    pub run: RunState,
    pub cheats: Cheats,
    pub battle: Option<BattleInfo>,
    pub scene: String,
    pub presence: String,
    pub status: String,
    pub paused: bool,
    pub max_hp: f32,
    pub lv: u32,
}

pub struct AdminHost {
    listener: Option<TcpListener>,
    port: u16,
    token: String,
    child: Option<Child>,
    writer: Option<TcpStream>,
    rx: Option<Receiver<Option<ToGame>>>,
    authed: bool,
    pub pause: bool,
    pub send_data: bool,
    last_send: f64,
    pub status: String,
}

impl AdminHost {
    pub fn new() -> Self {
        let listener = TcpListener::bind("127.0.0.1:0").ok();
        let port = listener.as_ref().and_then(|l| l.local_addr().ok()).map_or(0, |a| a.port());
        if let Some(l) = &listener {
            let _ = l.set_nonblocking(true);
        }
        let nanos = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map_or(0, |d| d.as_nanos() as u64);
        let token = format!("{:016x}{:08x}", nanos.wrapping_mul(0x9E37_79B9_7F4A_7C15), std::process::id());
        Self {
            listener,
            port,
            token,
            child: None,
            writer: None,
            rx: None,
            authed: false,
            pause: true,
            send_data: false,
            last_send: 0.0,
            status: String::new(),
        }
    }

    pub fn connected(&self) -> bool {
        self.writer.is_some() && self.authed
    }

    pub fn paused(&self) -> bool {
        self.connected() && self.pause
    }

    /// Opens the admin window, unless it is already open.
    pub fn open_window(&mut self) -> Result<bool, String> {
        if let Some(c) = &mut self.child {
            if matches!(c.try_wait(), Ok(None)) {
                return Ok(false);
            }
        }
        if self.listener.is_none() {
            return Err("couldn't open a local port for the admin window".into());
        }
        let exe = std::env::current_exe().map_err(|e| e.to_string())?;
        let mut cmd = Command::new(exe);
        cmd.args(["--admin", &self.port.to_string(), &self.token]);
        // The game may have closed its console, so don't hand those handles on.
        cmd.stdin(std::process::Stdio::null()).stdout(std::process::Stdio::null()).stderr(std::process::Stdio::null());
        #[cfg(windows)]
        {
            // no extra console window for the panel
            use std::os::windows::process::CommandExt;
            cmd.creation_flags(0x0800_0000);
        }
        let child = cmd.spawn().map_err(|e| e.to_string())?;
        self.child = Some(child);
        Ok(true)
    }

    fn disconnect(&mut self) {
        self.writer = None;
        self.rx = None;
        self.authed = false;
    }

    /// Accepts a new connection and returns any messages that arrived.
    pub fn poll(&mut self) -> Vec<ToGame> {
        if self.writer.is_none() {
            if let Some(Ok((stream, _))) = self.listener.as_ref().map(|l| l.accept()) {
                let _ = stream.set_nonblocking(false);
                let _ = stream.set_nodelay(true);
                if let Ok(read_half) = stream.try_clone() {
                    let (tx, rx) = channel();
                    std::thread::spawn(move || {
                        for line in BufReader::new(read_half).lines() {
                            let Ok(line) = line else { break };
                            if let Ok(msg) = serde_json::from_str::<ToGame>(&line) {
                                if tx.send(Some(msg)).is_err() {
                                    return;
                                }
                            }
                        }
                        let _ = tx.send(None);
                    });
                    self.writer = Some(stream);
                    self.rx = Some(rx);
                    self.authed = false;
                }
            }
        }

        let mut out = Vec::new();
        let mut dropped = false;
        if let Some(rx) = &self.rx {
            while let Ok(m) = rx.try_recv() {
                match m {
                    None => {
                        dropped = true;
                        break;
                    }
                    Some(ToGame::Hello(t)) if !self.authed => {
                        if t == self.token {
                            self.authed = true;
                            self.send_data = true;
                            self.pause = true;
                        } else {
                            dropped = true;
                            break;
                        }
                    }
                    Some(_) if !self.authed => {
                        dropped = true;
                        break;
                    }
                    Some(msg) => out.push(msg),
                }
            }
        }
        if dropped {
            self.disconnect();
        }
        out
    }

    /// Returns true when it's time to send a snapshot.
    pub fn due(&mut self, now: f64) -> bool {
        if !self.connected() || now - self.last_send < 0.1 {
            return false;
        }
        self.last_send = now;
        true
    }

    pub fn send(&mut self, snap: &Snapshot) {
        let Some(w) = &mut self.writer else { return };
        let Ok(mut s) = serde_json::to_string(snap) else { return };
        s.push('\n');
        if w.write_all(s.as_bytes()).is_err() {
            self.disconnect();
        }
    }
}

impl Drop for AdminHost {
    fn drop(&mut self) {
        // Closing the game closes the admin window too.
        if let Some(c) = &mut self.child {
            let _ = c.kill();
        }
    }
}
