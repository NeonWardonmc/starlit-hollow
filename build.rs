//! Reads private values from `secret.txt` (git-ignored) into the build:
//! the seeds the secret codes are made from, and the admin password hash.
//!
//! If the file is missing (for example a fresh clone from GitHub), one is
//! created with random seeds, so that build gets its own private codes, and
//! the admin password starts as "starlit" until it's changed in the panel.

use std::collections::HashMap;
use std::fs;
use std::time::{SystemTime, UNIX_EPOCH};

const FILE: &str = "secret.txt";
/// Hash of "starlit", used only when secret.txt has no admin_hash.
const FALLBACK_HASH: &str = "b6584404c4dc32a8d6357158ed8be8ae44360e01480b854b076c4aec71b0e5ff";

fn random_hex(salt: u64) -> String {
    let t = SystemTime::now().duration_since(UNIX_EPOCH).map_or(0, |d| d.as_nanos() as u64);
    let mut x = t ^ salt.wrapping_mul(0x9E37_79B9_7F4A_7C15) ^ (std::process::id() as u64) << 32;
    for _ in 0..8 {
        x ^= x << 13;
        x ^= x >> 7;
        x ^= x << 17;
    }
    format!("{:016x}", x | 1)
}

fn main() {
    println!("cargo:rerun-if-changed={FILE}");
    if fs::metadata(FILE).is_err() {
        let text = format!(
            "# Private build secrets. Never commit this file (it is in .gitignore).\n\
             # Changing a seed changes that set of secret codes.\n\
             code_seed={}\nextra_seed={}\n",
            random_hex(1),
            random_hex(2)
        );
        let _ = fs::write(FILE, text);
    }
    let text = fs::read_to_string(FILE).unwrap_or_default();
    let vals: HashMap<&str, &str> = text
        .lines()
        .filter(|l| !l.trim_start().starts_with('#'))
        .filter_map(|l| l.split_once('='))
        .map(|(k, v)| (k.trim(), v.trim()))
        .collect();
    let seed = |k: &str, salt: u64| {
        vals.get(k)
            .filter(|v| u64::from_str_radix(v, 16).is_ok())
            .map_or_else(|| random_hex(salt), |v| v.to_string())
    };
    let hash = vals
        .get("admin_hash")
        .filter(|h| h.len() == 64 && h.chars().all(|c| c.is_ascii_hexdigit()))
        .map_or(FALLBACK_HASH.to_string(), |h| h.to_string());
    println!("cargo:rustc-env=STARLIT_CODE_SEED={}", seed("code_seed", 1));
    println!("cargo:rustc-env=STARLIT_EXTRA_SEED={}", seed("extra_seed", 2));
    println!("cargo:rustc-env=STARLIT_ADMIN_HASH={hash}");
}
