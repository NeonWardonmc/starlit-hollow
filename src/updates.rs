//! Checks GitHub once at launch for a newer release (can be turned off in
//! settings). Uses the system's curl (built into Windows 10+, Mac and most
//! Linux systems), so no extra libraries. Nothing
//! about the player is sent; it only reads the public release list.

use std::sync::mpsc::{channel, Receiver};

pub const REPO: &str = "NeonWardonmc/starlit-hollow";
pub const RELEASES_URL: &str = "https://github.com/NeonWardonmc/starlit-hollow/releases";

pub struct Checker {
    rx: Option<Receiver<Option<String>>>,
    /// a newer version's tag, once found
    pub newer: Option<String>,
}

fn command(program: &str) -> std::process::Command {
    let mut c = std::process::Command::new(program);
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        c.creation_flags(0x0800_0000); // no console window
    }
    c.stdin(std::process::Stdio::null()).stderr(std::process::Stdio::null());
    c
}

/// "v0.4.3" -> [0, 4, 3]
fn parse(v: &str) -> Vec<u32> {
    v.trim_start_matches('v').split('.').map(|p| p.trim().parse().unwrap_or(0)).collect()
}

pub fn is_newer(tag: &str, current: &str) -> bool {
    parse(tag) > parse(current)
}

impl Checker {
    pub fn start(enabled: bool) -> Self {
        if !enabled {
            return Self { rx: None, newer: None };
        }
        let (tx, rx) = channel();
        std::thread::spawn(move || {
            let url = format!("https://api.github.com/repos/{REPO}/releases?per_page=5");
            let out = command("curl").args(["-s", "-m", "8", "-H", "User-Agent: starlit-hollow-game", &url]).output();
            let tag = out.ok().and_then(|o| {
                let v: serde_json::Value = serde_json::from_slice(&o.stdout).ok()?;
                v.as_array()?
                    .iter()
                    .filter(|r| !r["draft"].as_bool().unwrap_or(false))
                    .filter_map(|r| r["tag_name"].as_str().map(str::to_string))
                    .max_by(|a, b| parse(a).cmp(&parse(b)))
            });
            let _ = tx.send(tag);
        });
        Self { rx: Some(rx), newer: None }
    }

    pub fn poll(&mut self) {
        if let Some(rx) = &self.rx {
            if let Ok(tag) = rx.try_recv() {
                self.rx = None;
                if let Some(t) = tag.filter(|t| is_newer(t, env!("CARGO_PKG_VERSION"))) {
                    self.newer = Some(t);
                }
            }
        }
    }
}

/// Opens the releases page in the default browser.
pub fn open_download_page() {
    let _ = if cfg!(windows) {
        command("cmd").args(["/c", "start", "", RELEASES_URL]).spawn()
    } else if cfg!(target_os = "macos") {
        command("open").arg(RELEASES_URL).spawn()
    } else {
        command("xdg-open").arg(RELEASES_URL).spawn()
    };
}

#[cfg(test)]
mod tests {
    #[test]
    fn versions_compare() {
        assert!(super::is_newer("v0.5.0", "0.4.3"));
        assert!(super::is_newer("v0.4.10", "0.4.9"));
        assert!(!super::is_newer("v0.4.3", "0.4.3"));
        assert!(!super::is_newer("v0.4.2", "0.4.3"));
    }
}
