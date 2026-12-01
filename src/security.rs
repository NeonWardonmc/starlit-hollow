//! Admin panel password. Only a salted, stretched SHA-256 hash is stored:
//! the built-in default below, or a replacement in `data/admin.json` after
//! the password is changed from the admin panel.

use crate::data::{load_json, save_json};
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};

const ADMIN_FILE: &str = "data/admin.json";
const SALT: &str = "starlit-hollow/admin/v1";
const ROUNDS: u32 = 20_000;

/// Hash of the starting password, from the private secret.txt (see build.rs).
const DEFAULT_HASH: &str = env!("STARLIT_ADMIN_HASH");

#[derive(Default, Serialize, Deserialize)]
#[serde(default)]
struct AdminFile {
    password_hash: String,
}

pub fn hash(password: &str) -> String {
    let mut h: [u8; 32] = Sha256::digest(format!("{SALT}:{password}")).into();
    for _ in 0..ROUNDS {
        let mut s = Sha256::new();
        s.update(h);
        s.update(password.as_bytes());
        h = s.finalize().into();
    }
    h.iter().map(|b| format!("{b:02x}")).collect()
}

fn current_hash() -> String {
    load_json::<AdminFile>(ADMIN_FILE)
        .map(|f| f.password_hash)
        .filter(|h| h.len() == 64)
        .unwrap_or_else(|| DEFAULT_HASH.to_string())
}

pub fn check(password: &str) -> bool {
    hash(password) == current_hash()
}

/// Stores a new password hash (already hashed by the admin panel).
pub fn set_hash(h: &str) -> Result<(), String> {
    if h.len() != 64 || !h.chars().all(|c| c.is_ascii_hexdigit()) {
        return Err("invalid password hash".into());
    }
    save_json(ADMIN_FILE, &AdminFile { password_hash: h.to_string() })
}
