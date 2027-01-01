//! Settings that survive a restart, stored as one JSON file.
use serde::{Deserialize, Serialize};
use std::{collections::HashMap, path::{Path, PathBuf}};

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "lowercase")]
pub enum Mode { #[default] Unset, Open, Limited, Password }

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "lowercase")]
pub enum Receive { #[default] Ask, Auto, Off }

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Share {
    pub id: String,
    /// A file system path, or a content:// address on Android.
    pub path: String,
    pub name: String,
    #[serde(default)]
    pub dir: bool,
    /// The only devices that may see it. Empty means everyone.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub only: Vec<Known>,
    /// The moment it ends, in seconds since 1970. 0 means it stays.
    #[serde(default, skip_serializing_if = "is_zero")]
    pub until: u64,
}
fn is_zero(v: &u64) -> bool { *v == 0 }
impl Share { pub fn over(&self) -> bool { self.until != 0 && self.until <= now() } }

/// One device's own permission, whatever the rest may do.
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Right { pub id: String, pub name: String, pub write: bool }

/// A device, or a folder on it, kept at the top of the window.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, Default)]
#[serde(default)]
pub struct Pin { pub peer: String, pub root: String, pub path: String, pub name: String, pub at: String }

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Known { pub id: String, pub name: String }

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Session { pub hash: String, pub who: String, pub until: u64 }

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(default)]
pub struct Config {
    pub name: String,
    pub lang: String,
    pub theme: String,
    pub mode: Mode,
    /// Off hides every file from others without touching the choices below.
    pub sharing: bool,
    pub pw_hash: String,
    pub shares: Vec<Share>,
    pub usb_shared: Vec<String>,
    pub usb_ignored: Vec<String>,
    pub allow_write: bool,
    pub show_hidden: bool,
    pub allow_browser: bool,
    pub receive: Receive,
    pub trusted: Vec<Known>,
    pub blocked: Vec<Known>,
    pub printers: Vec<String>,
    pub download_dir: String,
    pub autostart: bool,
    pub sessions: Vec<Session>,
    pub peer_tokens: HashMap<String, String>,
    pub manual_peers: Vec<String>,
    pub pins: Vec<Pin>,
    pub rights: Vec<Right>,
    /// Bytes a second for everything together; 0 for no limit.
    pub limit: u64,
    pub updates: bool,
}

impl Default for Config {
    fn default() -> Self {
        Config {
            name: String::new(), lang: "bn".into(), theme: "auto".into(), mode: Mode::Unset, sharing: true, pw_hash: String::new(),
            shares: vec![], usb_shared: vec![], usb_ignored: vec![], allow_write: false, show_hidden: false,
            allow_browser: true, receive: Receive::Ask, trusted: vec![], blocked: vec![], printers: vec![],
            download_dir: String::new(), autostart: true, sessions: vec![], peer_tokens: HashMap::new(), manual_peers: vec![], pins: vec![], rights: vec![], limit: 0, updates: true,
        }
    }
}

impl Config {
    pub fn load(dir: &Path) -> Config {
        for f in ["config.json", "config.json.bak"] {
            if let Ok(s) = std::fs::read(dir.join(f)) {
                match serde_json::from_slice(&s) {
                    Ok(c) => return c,
                    Err(_) => { let _ = std::fs::copy(dir.join(f), dir.join(format!("{f}.broken"))); }
                }
            }
        }
        Config::default()
    }
    pub fn save(&self, dir: &Path) -> std::io::Result<()> {
        write_atomic(&dir.join("config.json"), &serde_json::to_vec_pretty(self).unwrap())
    }
}

/// Write to a side file and swap it in, so a power cut never leaves half a file.
pub fn write_atomic(path: &Path, data: &[u8]) -> std::io::Result<()> {
    use std::io::Write;
    let tmp: PathBuf = path.with_extension("tmp");
    let mut f = std::fs::File::create(&tmp)?;
    f.write_all(data)?;
    f.sync_all()?;
    drop(f);
    if path.exists() { let _ = std::fs::copy(path, format!("{}.bak", path.display())); }
    std::fs::rename(&tmp, path)
}

pub fn now() -> u64 {
    std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_secs()).unwrap_or(0)
}

pub fn rand_id(bytes: usize) -> String {
    use rand::RngCore;
    let mut b = vec![0u8; bytes];
    rand::rngs::OsRng.fill_bytes(&mut b);
    hex::encode(b)
}
