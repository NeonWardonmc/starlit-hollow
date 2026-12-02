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
    /// the new installer, downloading in the background
    download: Option<Receiver<Result<std::path::PathBuf, String>>>,
    /// what the update is doing, for the title screen
    pub status: Option<String>,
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

/// curl, reading only from GitHub. On Windows, networks that block the
/// certificate revocation check (some proxies and firewalls) shouldn't stop it.
fn curl() -> std::process::Command {
    let mut c = command("curl");
    if cfg!(windows) {
        c.arg("--ssl-revoke-best-effort");
    }
    c.args(["-s", "-f", "-H", "User-Agent: starlit-hollow-game"]);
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
            return Self { rx: None, newer: None, download: None, status: None };
        }
        let (tx, rx) = channel();
        std::thread::spawn(move || {
            let url = format!("https://api.github.com/repos/{REPO}/releases?per_page=5");
            let out = curl().args(["-m", "8", &url]).output();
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
        Self { rx: Some(rx), newer: None, download: None, status: None }
    }

    /// Updates in place where that's possible (Windows, installed with the
    /// Setup .exe): downloads the new installer, runs it silently over this
    /// copy and quits. The installer starts the new version when it's done.
    /// Anywhere else it opens the download page instead.
    pub fn update_now(&mut self) {
        let Some(tag) = self.newer.clone() else { return };
        if self.download.is_some() {
            return;
        }
        if !can_update_in_place() {
            open_download_page();
            return;
        }
        let (tx, rx) = channel();
        std::thread::spawn(move || {
            let _ = tx.send(download_installer(&tag));
        });
        self.download = Some(rx);
        self.status = Some("Downloading the update...".into());
    }

    /// Call every frame on the title screen. Returns true just before the
    /// game should quit for the installer.
    pub fn poll_update(&mut self) -> bool {
        let Some(rx) = &self.download else { return false };
        let Ok(result) = rx.try_recv() else { return false };
        self.download = None;
        match result.and_then(|setup| {
            command(&setup.to_string_lossy())
                .args(["/SILENT", "/SUPPRESSMSGBOXES", "/NORESTART", "/CLOSEAPPLICATIONS"])
                .spawn()
                .map_err(|e| format!("couldn't start the installer ({e})"))
        }) {
            Ok(_) => {
                self.status = Some("Installing the update...".into());
                true
            }
            Err(e) => {
                self.status = Some(format!("Update failed: {e}. Press U to try again."));
                false
            }
        }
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

/// Installed with the Setup .exe on Windows: its uninstaller sits next to the game.
fn can_update_in_place() -> bool {
    cfg!(windows)
        && std::env::current_exe()
            .ok()
            .and_then(|p| p.parent().map(|d| d.join("unins000.exe").exists()))
            .unwrap_or(false)
}

/// Fetches the release's Setup .exe into the temp folder.
fn download_installer(tag: &str) -> Result<std::path::PathBuf, String> {
    let api = format!("https://api.github.com/repos/{REPO}/releases/tags/{tag}");
    let out = curl()
        .args(["-m", "15", &api])
        .output()
        .map_err(|_| "couldn't reach GitHub".to_string())?;
    let v: serde_json::Value = serde_json::from_slice(&out.stdout).map_err(|_| "couldn't reach GitHub".to_string())?;
    let asset = v["assets"]
        .as_array()
        .and_then(|a| {
            a.iter().find(|x| {
                let n = x["name"].as_str().unwrap_or("");
                n.starts_with("StarlitHollow-Setup-") && n.ends_with(".exe")
            })
        })
        .ok_or("this release has no Windows installer yet")?;
    let url = asset["browser_download_url"].as_str().ok_or("this release has no Windows installer yet")?;
    let size = asset["size"].as_u64().unwrap_or(0);
    if !url.starts_with("https://github.com/") {
        return Err("unexpected download address".into());
    }
    let path = std::env::temp_dir().join(asset["name"].as_str().unwrap_or("StarlitHollow-Setup.exe"));
    // output(), not status(): a windowed game has no console for curl to inherit
    let run = curl().args(["-S", "-L", "-m", "600", "-o"]).arg(&path).arg(url).output();
    let got = std::fs::metadata(&path).map(|m| m.len()).unwrap_or(0);
    let failed = match &run {
        Err(e) => Some(format!("couldn't run curl ({e})")),
        Ok(o) if !o.status.success() => Some(format!("curl error {}", o.status.code().unwrap_or(-1))),
        _ if got == 0 || (size > 0 && got != size) => Some(format!("got {got} of {size} bytes")),
        _ => None,
    };
    if let Some(why) = failed {
        let _ = std::fs::remove_file(&path);
        return Err(format!("the download didn't finish ({why})"));
    }
    Ok(path)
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
    /// Run by hand (it uses the network): cargo test --release -- --ignored
    #[test]
    #[ignore]
    fn downloads_the_installer() {
        let p = super::download_installer("v0.8.0").unwrap();
        assert!(std::fs::metadata(&p).unwrap().len() > 1_000_000);
        std::fs::remove_file(p).unwrap();
    }

    #[test]
    fn versions_compare() {
        assert!(super::is_newer("v0.5.0", "0.4.3"));
        assert!(super::is_newer("v0.4.10", "0.4.9"));
        assert!(!super::is_newer("v0.4.3", "0.4.3"));
        assert!(!super::is_newer("v0.4.2", "0.4.3"));
    }
}
