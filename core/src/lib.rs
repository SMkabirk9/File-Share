//! Filezy: share files and printers between the devices of one local network.
#![allow(deprecated)]
pub mod live;
pub mod update;
pub mod thumb;
pub mod api;
pub mod clip;
pub mod config;
pub mod discovery;
pub mod fsx;
pub mod jobs;
pub mod local;
pub mod offers;
pub mod peers;
pub mod platform;
pub mod print;
pub mod server;
pub mod tls;

use config::*;
use parking_lot::{Mutex, RwLock};
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use std::{collections::{HashMap, VecDeque}, path::PathBuf, sync::{atomic::{AtomicU64, Ordering}, Arc}, time::Instant};
use tokio::sync::broadcast;

pub const VERSION: &str = env!("CARGO_PKG_VERSION");
pub const PORT: u16 = 47800;
pub const WEB_PORT: u16 = 47801;

#[derive(Clone, Serialize, Deserialize)]
pub struct LogRow {
    #[serde(default)] pub id: String, pub t: u64, pub who: String, pub what: String, pub item: String,
    /// Full paths on this device.
    #[serde(default, skip_serializing_if = "Vec::is_empty")] pub files: Vec<String>,
}

pub struct Guest { pub tokens: HashMap<String, String>, pub seen: Instant }

#[derive(Default)]
pub struct Fails { pub n: u32, pub until: Option<Instant>, pub rounds: u32 }

/// What only the surrounding app can do: system dialogs, notifications, start with the system.
pub trait Native: Send + Sync {
    /// "files" and "folder" are to be shared, "send" and "sendfolder" are read once. Blocks until the person has chosen; empty when they close the dialog.
    fn pick(&self, kind: &str) -> Vec<String>;
    fn autostart(&self, _on: bool) {}
    /// The owner changed something; the window's frame and the icon's menu follow.
    fn changed(&self, _c: &Config) {}
    /// Put these on the system's clipboard, or say that this system cannot.
    fn copy(&self, _c: Arc<clip::Clip>) -> bool { false }
    /// The files that another program put there.
    fn copied(&self) -> Vec<String> { vec![] }
    /// Open a copied file. False when this system has no own way to do it.
    fn open(&self, _path: &str) -> bool { false }
    /// Filezy's own printer, for the print menus of other programs: whether it is there, after adding it if asked. None where there can be none.
    fn printer(&self, _add: bool) -> Option<bool> { None }
    /// Show a file in the program that this system uses for its kind.
    fn launch(&self, path: &str) -> bool { self.open(path) }
}

pub struct Options {
    pub dir: PathBuf,
    pub port: u16,
    pub web_port: u16,
    pub external: Option<Arc<dyn fsx::External>>,
    pub native: Option<Arc<dyn Native>>,
    pub discover: bool,
    /// A fixed name for the first start, used when the system name is not useful.
    pub name: Option<String>,
}

pub struct Node {
    pub dir: PathBuf,
    pub ident: tls::Identity,
    pub cfg: RwLock<Config>,
    pub rev: AtomicU64,
    pub events: broadcast::Sender<Value>,
    pub peers: RwLock<HashMap<String, peers::Peer>>,
    pub clients: Mutex<HashMap<String, reqwest::Client>>,
    pub ext: Option<Arc<dyn fsx::External>>,
    pub native: Option<Arc<dyn Native>>,
    pub offers: Mutex<HashMap<String, offers::Offer>>,
    pub jobs: jobs::Jobs,
    pub prints: Mutex<HashMap<String, print::Job>>,
    pub print_lock: tokio::sync::Mutex<()>,
    pub log: Mutex<VecDeque<LogRow>>,
    pub log_new: std::sync::atomic::AtomicBool,
    pub guests: Mutex<HashMap<String, Guest>>,
    pub fails: Mutex<HashMap<String, Fails>>,
    pub owner_token: String,
    pub port: AtomicU64,
    pub web_port: AtomicU64,
    pub owner_port: AtomicU64,
    pub streams: AtomicU64,
    pub live: Mutex<live::Live>,
    pub pace: live::Pace,
    /// A newer version, once one is out.
    pub newer: Mutex<Value>,
    pub thumbs: tokio::sync::Semaphore,
    pub usb_seen: Mutex<Vec<String>>,
    pub poke: tokio::sync::Notify,
    pub dropped: Mutex<Value>,
    /// How many interface windows are listening.
    pub windows: AtomicU64,
}

pub type N = Arc<Node>;

impl Node {
    pub fn phone(&self) -> bool { cfg!(target_os = "android") || self.ext.is_some() }
    pub fn emit(&self, v: Value) { let _ = self.events.send(v); }
    /// Change settings, save them, and tell the window and the other devices.
    pub fn update<R>(&self, f: impl FnOnce(&mut Config) -> R) -> R {
        let r = {
            let mut c = self.cfg.write();
            let r = f(&mut c);
            if let Err(e) = c.save(&self.dir) { eprintln!("settings not saved: {e}"); }
            r
        };
        self.rev.fetch_add(1, Ordering::Relaxed);
        self.poke.notify_waiters();
        self.emit(json!({"t":"settings"}));
        if let Some(x) = &self.native { let c = self.cfg.read().clone(); x.changed(&c); }
        r
    }
    pub fn rules(&self) -> fsx::Rules {
        fsx::Rules { show_hidden: self.cfg.read().show_hidden, private: vec![std::fs::canonicalize(&self.dir).unwrap_or(self.dir.clone())], barred: vec![] }
    }
    pub fn note(&self, who: &str, what: &str, item: &str) { self.log(who, what, item, vec![]) }
    pub fn log(&self, who: &str, what: &str, item: &str, mut files: Vec<String>) {
        files.truncate(1000);
        let row = LogRow { id: rand_id(6), t: now(), who: who.into(), what: what.into(), item: item.into(), files };
        let mut l = self.log.lock();
        // Reading one folder of many files should be one line, not hundreds.
        if let Some(last) = l.front() { if last.who == row.who && last.what == row.what && last.item == row.item && last.files == row.files && row.t < last.t + 60 { return; } }
        l.push_front(row);
        l.truncate(3000);
        drop(l);
        self.log_new.store(true, Ordering::Relaxed);
        self.emit(json!({"t":"log"}));
    }
    /// Written at most every few seconds, so a folder of photos looked at from a phone costs nothing.
    pub fn save_log(&self) {
        if self.log_new.swap(false, Ordering::Relaxed) { let _ = write_atomic(&self.dir.join("activity.json"), &serde_json::to_vec(&*self.log.lock()).unwrap()); }
    }
    pub fn download_dir(&self) -> PathBuf {
        let d = self.cfg.read().download_dir.clone();
        if d.is_empty() { platform::downloads() } else { d.into() }
    }
    pub fn owner_url(&self) -> String { format!("http://127.0.0.1:{}/?k={}", self.owner_port.load(Ordering::Relaxed), self.owner_token) }
    pub fn web_url(&self) -> Option<String> {
        discovery::my_ips().first().map(|ip| format!("http://{}:{}", ip, self.web_port.load(Ordering::Relaxed)))
    }
    /// Files or a text that another program handed over. Kept until the window is there to ask where to send them.
    /// `how` is "send" when it was chosen to send, "print" for something to be printed (`text` is then its name), or empty to ask.
    pub fn hand_over(&self, items: Vec<String>, text: &str, how: &str) {
        let v = json!({"t": "dropped", "items": items, "text": text, "how": how});
        if self.windows.load(Ordering::Relaxed) > 0 { self.emit(v); } else { *self.dropped.lock() = v; }
    }
    /// Something is held above the window.
    pub fn hovering(&self, count: usize) { self.emit(json!({"t": "over", "n": count})); }
    pub fn busy(&self) -> bool { self.streams.load(Ordering::Relaxed) > 0 || self.jobs.active() > 0 }
}

fn wipe(dir: &std::path::Path) {
    for e in std::fs::read_dir(dir).into_iter().flatten().flatten() {
        let p = e.path();
        if p.is_dir() { wipe(&p); let _ = std::fs::remove_dir(&p); continue; }
        #[allow(clippy::permissions_set_readonly_false)]
        if let Ok(m) = e.metadata() { let mut r = m.permissions(); r.set_readonly(false); let _ = std::fs::set_permissions(&p, r); }
        let _ = std::fs::remove_file(&p);
    }
}

pub async fn start(o: Options) -> anyhow::Result<N> {
    std::fs::create_dir_all(&o.dir)?;
    let ident = tls::Identity::load_or_create(&o.dir)?;
    let mut cfg = Config::load(&o.dir);
    if cfg.name.is_empty() { cfg.name = o.name.clone().unwrap_or_else(platform::hostname); }
    cfg.sessions.retain(|s| s.until > now());
    cfg.save(&o.dir)?;
    let mut log: VecDeque<LogRow> = std::fs::read(o.dir.join("activity.json")).ok().and_then(|b| serde_json::from_slice(&b).ok()).unwrap_or_default();
    for r in log.iter_mut().filter(|r| r.id.is_empty()) { r.id = rand_id(6); }
    // Files that were only looked at the last time.
    wipe(&o.dir.join("open"));
    let node = Arc::new(Node {
        jobs: jobs::Jobs::load(&o.dir), dir: o.dir, ident, cfg: RwLock::new(cfg), rev: AtomicU64::new(now()), events: broadcast::channel(256).0,
        peers: Default::default(), clients: Default::default(), ext: o.external, native: o.native, offers: Default::default(), prints: Default::default(),
        print_lock: Default::default(), log: Mutex::new(log), log_new: Default::default(), guests: Default::default(), fails: Default::default(), owner_token: rand_id(24),
        port: AtomicU64::new(0), web_port: AtomicU64::new(0), owner_port: AtomicU64::new(0), streams: AtomicU64::new(0), live: Default::default(), pace: Default::default(), newer: Default::default(), thumbs: tokio::sync::Semaphore::new(3),
        usb_seen: Mutex::new(platform::drives().into_iter().filter(|d| d.usb).map(|d| d.serial).collect()), poke: Default::default(), dropped: Default::default(), windows: Default::default(),
    });
    server::listen(node.clone(), o.port, o.web_port).await?;
    discovery::run(node.clone(), o.discover).await;
    jobs::resume_all(&node);
    housekeeping(node.clone());
    live::run(node.clone());
    update::watch(node.clone());
    Ok(node)
}

fn housekeeping(node: N) {
    let n = node.clone();
    tokio::spawn(async move {
        let mut t = tokio::time::interval(std::time::Duration::from_secs(3));
        let mut mark = platform::drive_mark();
        let mut before = config::now();
        loop {
            t.tick().await;
            let now = platform::drive_mark();
            if now != mark {
                mark = now;
                // A drive that was just plugged in needs a moment before it answers.
                tokio::time::sleep(std::time::Duration::from_secs(1)).await;
                let m = n.clone();
                let _ = tokio::task::spawn_blocking(move || usb_watch(&m)).await;
            }
            // Shares whose time is up stay on the list, closed, until the owner extends or removes them.
            let at = config::now();
            let ended: Vec<String> = n.cfg.read().shares.iter().filter(|s| s.until > before && s.until <= at).map(|s| s.name.clone()).collect();
            before = at;
            if !ended.is_empty() { n.note("", "ended", &api::few(ended.iter().map(String::as_str))); n.update(|_| ()); }
            n.save_log();
            offers::expire(&n);
            n.guests.lock().retain(|_, g| g.seen.elapsed().as_secs() < 86400 * 7);
        }
    });
    // The keep-awake flag belongs to the thread that set it, so one thread owns it.
    let w = Arc::downgrade(&node);
    std::thread::spawn(move || {
        let mut on = false;
        while let Some(n) = w.upgrade() {
            let b = n.busy();
            drop(n);
            if b != on { platform::stay_awake(b); on = b; }
            std::thread::sleep(std::time::Duration::from_secs(2));
        }
    });
}

fn usb_watch(n: &Node) {
    let now: Vec<_> = platform::drives().into_iter().filter(|d| d.usb).collect();
    let ids: Vec<String> = now.iter().map(|d| d.serial.clone()).collect();
    let mut seen = n.usb_seen.lock();
    if *seen == ids { return; }
    let fresh: Vec<_> = now.iter().filter(|d| !seen.contains(&d.serial)).cloned().collect();
    *seen = ids;
    drop(seen);
    n.rev.fetch_add(1, Ordering::Relaxed);
    n.poke.notify_waiters();
    n.emit(json!({"t":"settings"}));
    let c = n.cfg.read();
    if c.mode != Mode::Limited { return; }
    for d in fresh {
        if !c.usb_shared.contains(&d.serial) && !c.usb_ignored.contains(&d.serial) {
            n.emit(json!({"t":"usb","serial":d.serial,"name":d.name}));
        }
    }
}
