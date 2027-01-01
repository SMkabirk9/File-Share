//! Copying files from and to other devices. A job survives lost Wi-Fi and a restart:
//! what is already on the disk is never fetched twice.
use crate::{api, config::*, fsx::{self, Entry, Loc}, peers, Node, N};
use anyhow::{anyhow, bail, Context, Result};
use axum::http::{Method, StatusCode};
use bytes::Bytes;
use futures::{Stream, StreamExt};
use parking_lot::Mutex;
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use std::{collections::{HashMap, HashSet}, io::{Seek, Write}, path::{Path, PathBuf}, sync::{atomic::{AtomicBool, AtomicU64, Ordering}, Arc}, time::{Duration, Instant}};
use tokio_util::sync::CancellationToken;

pub const PART: &str = ".filezy-part";
pub fn part(p: &Path) -> PathBuf { let mut s = p.as_os_str().to_owned(); s.push(PART); s.into() }

#[derive(Clone, Copy, PartialEq, Debug, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum St { Clash, Queued, Running, Waiting, Asking, Paused, Done, Error, Cancelled }

#[derive(Clone, Serialize, Deserialize)]
pub struct JFile { pub src: String, #[serde(default)] pub sub: String, pub rel: String, pub to: PathBuf, pub size: u64, pub mtime: u64, #[serde(default)] pub done: bool, #[serde(default)] pub fail: String }

#[derive(Clone, Serialize, Deserialize)]
pub struct Spec {
    pub id: String, pub get: bool, pub peer: String, pub peer_name: String, pub title: String, pub items: Vec<String>,
    pub root: String, pub path: String, pub dest: PathBuf, pub files: Vec<JFile>, pub scanned: bool, pub state: St, pub error: String,
    pub total: u64, pub at: u64, pub offer: String,
    /// What to do with names that are taken: "" asks, then "replace", "skip" or "both".
    #[serde(default)] pub clash: String,
    #[serde(default)] pub taken: Vec<String>, #[serde(default)] pub taken_n: usize,
    /// Only to be looked at: opened when it is here, and not kept.
    #[serde(default)] pub open: bool,
}

pub struct Job { pub s: Mutex<Spec>, pub got: AtomicU64, pub speed: AtomicU64, pub stop: Mutex<CancellationToken>, pub live: AtomicBool }

pub struct Jobs { pub map: Mutex<HashMap<String, Arc<Job>>>, slots: Arc<tokio::sync::Semaphore>, outs: Arc<tokio::sync::Semaphore>, file: PathBuf, dirty: AtomicBool }

impl Jobs {
    pub fn load(dir: &Path) -> Jobs {
        let file = dir.join("transfers.json");
        let v: Vec<Spec> = std::fs::read(&file).ok().and_then(|b| serde_json::from_slice(&b).ok()).unwrap_or_default();
        let map = v.into_iter().map(|s| (s.id.clone(), Arc::new(Job::new(s)))).collect();
        Jobs { map: Mutex::new(map), slots: Arc::new(tokio::sync::Semaphore::new(3)), outs: Arc::new(tokio::sync::Semaphore::new(20)), file, dirty: AtomicBool::new(false) }
    }
    pub fn active(&self) -> usize { self.map.lock().values().filter(|j| j.live.load(Ordering::Relaxed)).count() }
    pub fn save(&self) {
        let v: Vec<Spec> = self.map.lock().values().map(|j| j.s.lock().clone()).collect();
        if let Err(e) = write_atomic(&self.file, &serde_json::to_vec(&v).unwrap()) { eprintln!("transfers not saved: {e}"); }
    }
}

impl Job {
    fn new(s: Spec) -> Job {
        let got = s.files.iter().map(|f| if f.done { f.size } else if s.get { std::fs::metadata(part(&f.to)).map(|m| m.len()).unwrap_or(0) } else { 0 }).sum();
        Job { s: Mutex::new(s), got: AtomicU64::new(got), speed: AtomicU64::new(0), stop: Mutex::new(CancellationToken::new()), live: AtomicBool::new(false) }
    }
    pub fn view(&self) -> Value {
        let s = self.s.lock();
        let failed: Vec<_> = s.files.iter().filter(|f| !f.fail.is_empty()).collect();
        json!({"id": s.id, "get": s.get, "peer": s.peer, "peer_name": s.peer_name, "title": s.title, "state": s.state, "error": s.error, "total": s.total,
            "got": self.got.load(Ordering::Relaxed), "speed": self.speed.load(Ordering::Relaxed), "count": s.files.len(), "done": s.files.iter().filter(|f| f.done).count(),
            "failed": failed.len(), "failed_names": failed.iter().take(5).map(|f| f.rel.clone()).collect::<Vec<_>>(), "at": s.at, "scanned": s.scanned, "taken": s.taken, "taken_n": s.taken_n, "open": s.open, "dest": s.dest.display().to_string()})
    }
}

pub fn list(n: &Node) -> Vec<Value> {
    let mut v: Vec<_> = n.jobs.map.lock().values().map(|j| j.view()).collect();
    v.sort_by_key(|j| std::cmp::Reverse(j["at"].as_u64()));
    v
}

/// Gives every incoming file a safe place that nothing else uses.
pub struct Planner { dest: PathBuf, merge: bool, tops: HashMap<String, String>, used: HashSet<String> }
impl Planner {
    pub fn new(dest: &Path) -> Planner { Planner { dest: dest.into(), merge: false, tops: HashMap::new(), used: HashSet::new() } }
    /// Puts things where they belong even when that name is taken, instead of beside it.
    pub fn merging(dest: &Path) -> Planner { Planner { merge: true, ..Planner::new(dest) } }
    pub fn place(&mut self, rel: &str) -> PathBuf {
        let clean = fsx::clean_rel(rel);
        if self.merge {
            let used = &self.used;
            let p = fsx::free_name(&self.dest.join(clean), &|p| used.contains(&low(p)) || part(p).exists());
            self.used.insert(low(&p));
            return p;
        }
        let mut it = clean.components();
        let first = it.next().map(|c| c.as_os_str().to_string_lossy().into_owned()).unwrap_or("_".into());
        let rest = it.as_path().to_path_buf();
        let deep = !rest.as_os_str().is_empty();
        let top = match self.tops.get(&first) {
            Some(t) if deep => t.clone(),
            _ => {
                let used = &self.used;
                let p = fsx::free_name(&self.dest.join(&first), &|p| p.exists() || part(p).exists() || used.contains(&low(p)));
                let t = p.file_name().unwrap().to_string_lossy().into_owned();
                self.used.insert(low(&p));
                if deep { self.tops.insert(first, t.clone()); }
                t
            }
        };
        let mut p = self.dest.join(top);
        if deep {
            p.push(rest);
            // Two names that differ only in case would overwrite each other on Windows.
            let used = &self.used;
            p = fsx::free_name(&p, &|p| used.contains(&low(p)));
            self.used.insert(low(&p));
        }
        p
    }
}
fn low(p: &Path) -> String { p.to_string_lossy().to_lowercase() }

pub fn disk_full(e: &std::io::Error) -> bool { matches!(e.raw_os_error(), Some(28) if cfg!(unix)) || matches!(e.raw_os_error(), Some(112 | 39) if cfg!(windows)) }

/// Writes a stream into a file from `at` on. Disk work stays on its own thread, so the
/// network never waits for it needlessly. Returns the full length written so far.
pub async fn pump<S>(s: S, to: &Path, at: u64, max: u64, pace: Option<&Node>, on: impl Fn(u64) -> bool) -> Result<u64> where S: Stream<Item = Result<Bytes>> {
    let (tx, mut rx) = tokio::sync::mpsc::channel::<Bytes>(64);
    let to = to.to_path_buf();
    let w = tokio::task::spawn_blocking(move || -> std::io::Result<u64> {
        if let Some(d) = to.parent() { std::fs::create_dir_all(d)?; }
        let mut f = std::fs::OpenOptions::new().create(true).write(true).truncate(false).open(&to)?;
        f.set_len(at)?;
        f.seek(std::io::SeekFrom::Start(at))?;
        let mut b = std::io::BufWriter::with_capacity(1 << 20, f);
        let mut n = at;
        while let Some(x) = rx.blocking_recv() { b.write_all(&x)?; n += x.len() as u64; }
        b.flush()?;
        Ok(n)
    });
    let mut res = Ok(());
    let mut n = at;
    let mut s = std::pin::pin!(s);
    while let Some(x) = s.next().await {
        match x {
            Ok(b) => {
                n += b.len() as u64;
                if n > max { res = Err(anyhow!("more data than announced")); break; }
                let l = b.len() as u64;
                if tx.send(b).await.is_err() { break; }
                if let Some(n) = pace { let d = n.pace.after(l, n.cfg.read().limit); if !d.is_zero() { tokio::time::sleep(d).await; } }
                if !on(l) { res = Err(anyhow!("stopped")); break; }
            }
            Err(e) => { res = Err(e); break; }
        }
    }
    drop(tx);
    let wrote = w.await.context("writer")??;
    res?;
    Ok(wrote)
}

/// The finished file gets its real name only when it is complete.
pub fn seal(to: &Path, mtime: u64) -> std::io::Result<()> {
    let p = part(to);
    if mtime > 0 { let _ = filetime::set_file_mtime(&p, filetime::FileTime::from_unix_time(mtime as i64, 0)); }
    // What it replaces can still be had back from the recycle bin.
    #[cfg(not(target_os = "android"))]
    if to.is_file() { let _ = trash::delete(to); }
    std::fs::rename(&p, to)
}

/// How many of these places are taken, and the first few of them.
pub fn taken(dest: &Path, v: impl Iterator<Item = PathBuf>) -> (usize, Vec<String>) {
    let (mut k, mut names) = (0, vec![]);
    for p in v { if p.exists() { k += 1; if names.len() < 5 { names.push(p.strip_prefix(dest).unwrap_or(&p).display().to_string()); } } }
    (k, names)
}

/// Marks a file as coming from elsewhere, so that Office opens it in its protected view, and as not to be written.
fn foreign(p: &Path) {
    #[cfg(windows)]
    { let mut s = p.as_os_str().to_owned(); s.push(":Zone.Identifier"); let _ = std::fs::write(s, "[ZoneTransfer]\r\nZoneId=3\r\n"); }
    if let Ok(m) = std::fs::metadata(p) { let mut r = m.permissions(); r.set_readonly(true); let _ = std::fs::set_permissions(p, r); }
}

pub fn open_local(n: &N, path: &str) -> Result<(std::fs::File, Entry)> {
    let l = local_loc(n, path)?;
    let e = l.stat()?;
    if e.dir { bail!("bad path"); }
    Ok((l.open()?, e))
}

fn local_loc(n: &N, path: &str) -> Result<Loc> {
    Ok(match (&n.ext, path.contains("://")) {
        (Some(x), true) => Loc::Ext { x: x.clone(), uri: path.into(), rel: String::new() },
        _ => { let p = std::fs::canonicalize(path)?; Loc::Disk { base: p.clone(), full: p } }
    })
}

// ---------- starting and steering ----------

fn add(n: &N, s: Spec) -> String {
    let id = s.id.clone();
    let j = Arc::new(Job::new(s));
    n.jobs.map.lock().insert(id.clone(), j.clone());
    n.jobs.save();
    launch(n.clone(), j);
    id
}

pub fn fetch(n: &N, peer: &str, root: &str, items: Vec<String>, names: Vec<String>, dest: Option<PathBuf>, open: bool) -> Result<String> {
    let name = n.peers.read().get(peer).map(|p| p.hello.name.clone()).ok_or_else(|| anyhow!("offline"))?;
    if items.is_empty() { bail!("bad path"); }
    let title = if items.len() == 1 { names.first().cloned().unwrap_or_default() } else { format!("{} +{}", names.first().cloned().unwrap_or_default(), items.len() - 1) };
    let files = items.iter().zip(names.iter().chain(std::iter::repeat(&String::new()))).map(|(p, nm)| JFile { src: p.clone(), sub: String::new(), rel: if nm.is_empty() { p.rsplit('/').next().unwrap_or("").into() } else { nm.clone() }, to: PathBuf::new(), size: 0, mtime: 0, done: false, fail: String::new() }).collect();
    Ok(add(n, Spec { id: rand_id(8), get: true, peer: peer.into(), peer_name: name, title, items, root: root.into(), path: String::new(), dest: dest.unwrap_or_else(|| n.download_dir()), files, scanned: false, state: St::Queued, error: String::new(), total: 0, at: now(), offer: String::new(), clash: String::new(), taken: vec![], taken_n: 0, open }))
}

pub fn send(n: &N, peer: &str, items: Vec<String>, root: String, path: String) -> Result<String> {
    let name = n.peers.read().get(peer).map(|p| p.hello.name.clone()).ok_or_else(|| anyhow!("offline"))?;
    let first = items.first().ok_or_else(|| anyhow!("bad path"))?;
    let t = local_loc(n, first)?.stat()?.name;
    let title = if items.len() == 1 { t } else { format!("{t} +{}", items.len() - 1) };
    Ok(add(n, Spec { id: rand_id(8), get: false, peer: peer.into(), peer_name: name, title, items, root, path, dest: PathBuf::new(), files: vec![], scanned: false, state: St::Queued, error: String::new(), total: 0, at: now(), offer: String::new(), clash: String::new(), taken: vec![], taken_n: 0, open: false }))
}

pub fn act(n: &N, id: &str, what: &str) -> Result<()> {
    let j = n.jobs.map.lock().get(id).cloned().ok_or_else(|| anyhow!("bad path"))?;
    match what {
        "pause" => { { let mut s = j.s.lock(); if !matches!(s.state, St::Done | St::Cancelled | St::Error | St::Clash) { s.state = St::Paused; } } j.stop.lock().cancel(); }
        "resume" | "retry" => {
            { let mut s = j.s.lock(); if matches!(s.state, St::Done) && s.files.iter().all(|f| f.fail.is_empty()) { return Ok(()); } if j.live.load(Ordering::Relaxed) && s.state != St::Paused { return Ok(()); } s.state = St::Queued; s.error.clear(); for f in &mut s.files { f.fail.clear(); } }
            launch(n.clone(), j);
        }
        "replace" | "skip" | "both" => {
            { let mut s = j.s.lock(); if s.state != St::Clash { return Ok(()); } s.clash = what.into(); s.state = St::Queued; }
            launch(n.clone(), j);
        }
        "cancel" | "remove" => {
            let was = { let mut s = j.s.lock(); let w = s.state; if w != St::Done { s.state = St::Cancelled; } w };
            j.stop.lock().cancel();
            let (n, j, gone) = (n.clone(), j.clone(), what == "remove");
            tokio::spawn(async move {
                for _ in 0..100 { if !j.live.load(Ordering::Relaxed) { break; } tokio::time::sleep(Duration::from_millis(50)).await; }
                let s = j.s.lock().clone();
                if was != St::Done {
                    if s.get { for f in s.files.iter().filter(|f| !f.done && f.to.as_os_str().len() > 0) { let _ = std::fs::remove_file(part(&f.to)); } }
                    else if !s.offer.is_empty() { if let Ok(r) = peers::request(&n, &s.peer, Method::DELETE, &format!("offer/{}", s.offer)) { let _ = r.send().await; } }
                }
                if gone { n.jobs.map.lock().remove(&s.id); }
                n.jobs.save();
                n.emit(json!({"t":"jobs"}));
            });
        }
        _ => bail!("bad path"),
    }
    n.jobs.save();
    n.emit(json!({"t":"jobs"}));
    Ok(())
}

pub fn clear_done(n: &N) {
    n.jobs.map.lock().retain(|_, j| !matches!(j.s.lock().state, St::Done | St::Cancelled) || j.live.load(Ordering::Relaxed));
    n.jobs.save();
    n.emit(json!({"t":"jobs"}));
}

pub fn resume_all(n: &N) {
    let v: Vec<_> = n.jobs.map.lock().values().cloned().collect();
    for j in v { if matches!(j.s.lock().state, St::Queued | St::Running | St::Waiting | St::Asking) { j.s.lock().state = St::Queued; launch(n.clone(), j.clone()); } }
}

/// Why a job stopped. A network fault waits and tries again by itself; the rest needs the owner.
enum Halt { Clash, Net, Fatal(&'static str), Stopped }
impl From<anyhow::Error> for Halt {
    fn from(e: anyhow::Error) -> Halt {
        if let Some(i) = e.downcast_ref::<std::io::Error>() { return if disk_full(i) { Halt::Fatal("no_space") } else { Halt::Fatal("write") }; }
        Halt::Net
    }
}
impl From<reqwest::Error> for Halt { fn from(_: reqwest::Error) -> Halt { Halt::Net } }

fn launch(n: N, j: Arc<Job>) {
    tokio::spawn(async move {
        // A paused run may still be winding down.
        while j.live.swap(true, Ordering::SeqCst) { tokio::time::sleep(Duration::from_millis(50)).await; }
        let stop = CancellationToken::new();
        *j.stop.lock() = stop.clone();
        if j.s.lock().state != St::Queued { j.live.store(false, Ordering::SeqCst); return; }
        n.emit(json!({"t":"jobs"}));
        // What is sent often waits for a person, so it has room of its own.
        let pool = if j.s.lock().get { &n.jobs.slots } else { &n.jobs.outs };
        let slot = tokio::select! { s = pool.clone().acquire_owned() => s.ok(), _ = stop.cancelled() => None };
        let meter = tokio::spawn(meter(n.clone(), j.clone()));
        let mut tries = 0u32;
        while slot.is_some() && !stop.is_cancelled() {
            set(&n, &j, St::Running, "");
            let before = j.got.load(Ordering::Relaxed);
            let r = tokio::select! { r = run(&n, &j) => r, _ = stop.cancelled() => Err(Halt::Stopped) };
            match r {
                Ok(()) => {
                    set(&n, &j, St::Done, "");
                    let (get, who, title, files) = { let s = j.s.lock(); (s.get, s.peer_name.clone(), s.title.clone(), if s.get { let mut v: Vec<_> = s.files.iter().filter(|f| f.done).map(|f| crate::offers::top(&f.to, &s.dest)).collect(); v.sort(); v.dedup(); v } else { s.items.iter().filter(|p| !p.contains("://")).cloned().collect() }) };
                    if j.s.lock().open {
                        let f = j.s.lock().files.first().filter(|f| f.done).map(|f| f.to.clone());
                        let ok = match (f, n.native.clone()) { (Some(f), Some(x)) => { foreign(&f); tokio::task::spawn_blocking(move || x.launch(&f.display().to_string())).await.unwrap_or(false) } _ => false };
                        n.log(&who, "opened", &title, vec![]);
                        if ok { n.jobs.map.lock().remove(&j.s.lock().id.clone()); } else { set(&n, &j, St::Error, "no_program"); n.emit(json!({"t":"failed","job":j.view()})); }
                        break;
                    }
                    n.log(&who, if get { "got" } else { "gave" }, &title, files);
                    n.emit(json!({"t":"finished","job":j.view()})); break; }
                Err(Halt::Stopped) => break,
                Err(Halt::Clash) => { set(&n, &j, St::Clash, ""); n.emit(json!({"t":"clash","job":j.view()})); break; }
                Err(Halt::Fatal(c)) => { set(&n, &j, St::Error, c); n.emit(json!({"t":"failed","job":j.view()})); break; }
                Err(Halt::Net) => {
                    if j.got.load(Ordering::Relaxed) > before { tries = 0; }
                    tries += 1;
                    set(&n, &j, St::Waiting, "offline");
                    if tries > 2000 { set(&n, &j, St::Error, "offline"); break; }
                    tokio::select! { _ = tokio::time::sleep(Duration::from_secs((tries as u64).min(10))) => {}, _ = stop.cancelled() => break }
                }
            }
        }
        meter.abort();
        j.speed.store(0, Ordering::Relaxed);
        j.live.store(false, Ordering::SeqCst);
        n.jobs.save();
        n.emit(json!({"t":"jobs"}));
    });
}

fn set(n: &N, j: &Job, st: St, e: &str) {
    { let mut s = j.s.lock(); if matches!(s.state, St::Paused | St::Cancelled) { return; } s.state = st; s.error = e.into(); }
    n.jobs.dirty.store(true, Ordering::Relaxed);
    n.emit(json!({"t":"jobs"}));
}

async fn meter(n: N, j: Arc<Job>) {
    let (mut last, mut avg, mut k) = (j.got.load(Ordering::Relaxed), 0f64, 0);
    let mut at = Instant::now();
    loop {
        tokio::time::sleep(Duration::from_millis(500)).await;
        let g = j.got.load(Ordering::Relaxed);
        let now = g.saturating_sub(last) as f64 / at.elapsed().as_secs_f64();
        at = Instant::now();
        last = g;
        avg = if avg == 0.0 { now } else { avg * 0.7 + now * 0.3 };
        j.speed.store(avg as u64, Ordering::Relaxed);
        n.emit(json!({"t":"job","job":j.view()}));
        k += 1;
        if k % 10 == 0 && n.jobs.dirty.swap(false, Ordering::Relaxed) { n.jobs.save(); }
    }
}

async fn run(n: &N, j: &Arc<Job>) -> Result<(), Halt> { let get = j.s.lock().get; if get { run_get(n, j).await } else { run_send(n, j).await } }

fn refused(s: StatusCode, code: &str) -> Halt {
    match (s.as_u16(), code) {
        (401, _) => Halt::Fatal("password"),
        (_, "stopped") => Halt::Fatal("stopped"),
        (_, "blocked") => Halt::Fatal("blocked"),
        (_, "receive_off") => Halt::Fatal("receive_off"),
        (_, "read_only") => Halt::Fatal("read_only"),
        (507, _) => Halt::Fatal("no_space"),
        (404, _) => Halt::Fatal("not_found"),
        (400..=499, _) => Halt::Fatal("refused"),
        _ => Halt::Net,
    }
}
async fn check(r: reqwest::Response) -> Result<reqwest::Response, Halt> {
    if r.status().is_success() { return Ok(r); }
    let s = r.status();
    let v: Value = r.json().await.unwrap_or_default();
    Err(refused(s, v["error"].as_str().unwrap_or("")))
}

fn off(_: anyhow::Error) -> Halt { Halt::Net }

/// Everything inside one shared thing: its files, and its folders with a "/" after the topmost.
async fn walk(n: &N, peer: &str, root: &str, src: &str, top: &str) -> Result<(Vec<JFile>, Vec<String>), Halt> {
    let (mut out, mut dirs) = (vec![], vec![]);
    let r = check(peers::request(n, peer, Method::GET, &format!("tree?root={}&path={}", peers::enc(root), peers::enc(src))).map_err(off)?.send().await?).await?;
    let (mut st, mut buf, mut end) = (r.bytes_stream(), Vec::<u8>::new(), false);
    while let Some(b) = st.next().await {
        buf.extend_from_slice(&b?);
        while let Some(i) = buf.iter().position(|c| *c == b'\n') {
            let l: Vec<u8> = buf.drain(..=i).collect();
            let Ok(v) = serde_json::from_slice::<Value>(&l) else { continue };
            if v["end"] == true { end = true; continue; }
            let p = v["p"].as_str().unwrap_or("");
            let (size, mtime) = (v["s"].as_u64().unwrap_or(0), v["m"].as_u64().unwrap_or(0));
            let rel = fsx::join(top, p);
            if v["d"] == true { if !p.is_empty() { dirs.push(rel); } else { dirs.push(format!("{top}/")); } }
            else { out.push(JFile { src: fsx::join(src, p), sub: String::new(), rel, to: PathBuf::new(), size, mtime, done: false, fail: String::new() }); }
        }
    }
    if end { Ok((out, dirs)) } else { Err(Halt::Net) }
}
pub async fn tree(n: &N, peer: &str, root: &str, src: &str, top: &str) -> Result<(Vec<JFile>, Vec<String>), &'static str> {
    walk(n, peer, root, src, top).await.map_err(|h| if let Halt::Fatal(c) = h { c } else { "offline" })
}

async fn scan(n: &N, j: &Arc<Job>) -> Result<(), Halt> {
    let (peer, root, items, dest) = { let s = j.s.lock(); (s.peer.clone(), s.root.clone(), s.files.clone(), s.dest.clone()) };
    std::fs::create_dir_all(&dest).map_err(|_| Halt::Fatal("write"))?;
    let clash = j.s.lock().clash.clone();
    let (mut out, mut dirs) = (vec![], vec![]);
    for it in &items { let (f, d) = walk(n, &peer, &root, &it.src, &it.rel).await?; out.extend(f); dirs.extend(d); }
    // Nothing that is already here is touched before the owner has said what to do with it.
    if clash.is_empty() {
        let mut p = Planner::merging(&dest);
        let (k, names) = taken(&dest, out.iter().map(|f| p.place(&f.rel)));
        if k > 0 { let mut s = j.s.lock(); s.taken = names; s.taken_n = k; return Err(Halt::Clash); }
    }
    // A folder of the same name without any file of the same name is simply filled up.
    let mut plan = if clash == "both" { Planner::new(&dest) } else { Planner::merging(&dest) };
    // Folders first: a folder that happens to be empty must arrive too.
    let mut tops: HashMap<String, PathBuf> = HashMap::new();
    for d in &dirs {
        let top = d.split('/').next().unwrap_or("").to_string();
        let base = tops.entry(top.clone()).or_insert_with(|| {
            if plan.merge { return dest.join(fsx::clean_rel(&top)); }
            let p = plan.place(&format!("{top}/x"));
            plan.used.remove(&low(&p));
            p.parent().unwrap().to_path_buf()
        }).clone();
        let rest = fsx::clean_rel(d.split_once('/').map(|x| x.1).unwrap_or(""));
        std::fs::create_dir_all(base.join(rest)).map_err(|e| Halt::from(anyhow::Error::from(e)))?;
    }
    for f in &mut out { f.to = plan.place(&f.rel); }
    if clash == "skip" { out.retain(|f| !f.to.exists()); }
    let total = out.iter().map(|f| f.size).sum::<u64>();
    if let Some(free) = crate::platform::free_space(&dest) { if total > free { return Err(Halt::Fatal("no_space")); } }
    { let mut s = j.s.lock(); s.files = out; s.total = total; s.scanned = true; }
    j.got.store(0, Ordering::Relaxed);
    n.jobs.save();
    Ok(())
}

async fn run_get(n: &N, j: &Arc<Job>) -> Result<(), Halt> {
    if !j.s.lock().scanned { scan(n, j).await?; }
    let (peer, root, todo) = { let s = j.s.lock(); (s.peer.clone(), s.root.clone(), s.files.iter().enumerate().filter(|(_, f)| !f.done && f.fail.is_empty()).map(|(i, f)| (i, f.clone())).collect::<Vec<_>>()) };
    let have: u64 = j.s.lock().files.iter().map(|f| if f.done { f.size } else { 0 }).sum();
    j.got.store(have, Ordering::Relaxed);
    let mut st = futures::stream::iter(todo).map(|(i, f)| { let (peer, root) = (peer.clone(), root.clone()); async move { (i, get_one(n, j, &peer, &root, &f).await) } }).buffer_unordered(6);
    while let Some((i, r)) = st.next().await {
        let mut s = j.s.lock();
        match r { Ok(None) => s.files[i].done = true, Ok(Some(why)) => s.files[i].fail = why.into(), Err(e) => return Err(e) }
        n.jobs.dirty.store(true, Ordering::Relaxed);
    }
    let s = j.s.lock();
    if !s.files.is_empty() && s.files.iter().all(|f| !f.fail.is_empty()) { return Err(Halt::Fatal(if s.files[0].fail == "write" { "write" } else { "not_found" })); }
    Ok(())
}

/// Ok(None) is a finished file, Ok(Some) one that cannot be copied; the others still go on.
async fn get_one(n: &N, j: &Arc<Job>, peer: &str, root: &str, f: &JFile) -> Result<Option<&'static str>, Halt> {
    let p = part(&f.to);
    // Named already but not marked as done: the program stopped in between.
    if let Ok(m) = std::fs::metadata(&f.to) { if m.len() == f.size && fsx::mtime(&m) == f.mtime { j.got.fetch_add(f.size, Ordering::Relaxed); return Ok(None); } }
    let mut have = std::fs::metadata(&p).map(|m| m.len()).unwrap_or(0);
    if have > f.size { have = 0; }
    j.got.fetch_add(have, Ordering::Relaxed);
    if have < f.size || f.size == 0 {
        let mut r = peers::request(n, peer, Method::GET, &format!("file?root={}&path={}", peers::enc(root), peers::enc(&f.src))).map_err(off)?
            .header("x-fz-job", "1").header("x-fz-same", api::etag(&Entry { name: String::new(), dir: false, size: f.size, mtime: f.mtime }));
        if have > 0 { r = r.header("range", format!("bytes={have}-")); }
        let r = r.send().await?;
        match r.status().as_u16() {
            200 | 206 => {}
            401 => return Err(Halt::Fatal("password")),
            403 => return match check(r).await { Err(Halt::Fatal(c @ ("stopped" | "blocked"))) => Err(Halt::Fatal(c)), _ => { let _ = std::fs::remove_file(&p); Ok(Some("not_found")) } },
            404 | 500 | 412 => { let _ = std::fs::remove_file(&p); return Ok(Some(if r.status() == 412 { "changed" } else { "not_found" })); }
            _ => return Err(Halt::Net),
        }
        let at = if r.status() == 206 { have } else { j.got.fetch_sub(have, Ordering::Relaxed); 0 };
        let got = pump(r.bytes_stream().map(|b| b.map_err(anyhow::Error::from)), &p, at, f.size, Some(n), |b| { j.got.fetch_add(b, Ordering::Relaxed); true }).await;
        match got {
            Ok(g) if g == f.size => {}
            Ok(_) => return Err(Halt::Net),
            Err(e) => {
                if e.downcast_ref::<std::io::Error>().map(|i| !disk_full(i)).unwrap_or(false) { return Ok(Some("write")); }
                return Err(e.into());
            }
        }
    }
    match seal(&f.to, f.mtime) { Ok(()) => Ok(None), Err(_) => Ok(Some("write")) }
}

async fn run_send(n: &N, j: &Arc<Job>) -> Result<(), Halt> {
    let (peer, items, scanned) = { let s = j.s.lock(); (s.peer.clone(), s.items.clone(), s.scanned) };
    if !scanned {
        let m = n.clone();
        let files = tokio::task::spawn_blocking(move || -> Result<Vec<JFile>> {
            let mut v = vec![];
            let rules = fsx::Rules { show_hidden: true, private: m.rules().private, barred: vec![] };
            for it in items {
                let l = local_loc(&m, &it)?;
                let name = l.stat()?.name;
                l.walk(&name, &rules, &mut |rel, l, e| {
                    if !e.dir {
                        let (src, sub) = match l { Loc::Disk { full, .. } => (full.display().to_string(), String::new()), Loc::Ext { uri, rel, .. } => (uri.clone(), rel.clone()) };
                        v.push(JFile { src, sub, rel: rel.into(), to: PathBuf::new(), size: e.size, mtime: e.mtime, done: false, fail: String::new() });
                    }
                    true
                })?;
            }
            Ok(v)
        }).await.map_err(|_| Halt::Fatal("write"))?.map_err(|_| Halt::Fatal("not_found"))?;
        if files.is_empty() { return Err(Halt::Fatal("empty")); }
        let mut s = j.s.lock();
        s.total = files.iter().map(|f| f.size).sum();
        s.files = files;
        s.scanned = true;
    }
    let mut offer = j.s.lock().offer.clone();
    if offer.is_empty() {
        let body = { let s = j.s.lock(); json!({"root": s.root, "path": s.path, "clash": s.clash, "ask": true, "files": s.files.iter().map(|f| json!({"name": f.rel, "size": f.size, "mtime": f.mtime})).collect::<Vec<_>>()}) };
        let v: Value = check(peers::request(n, &peer, Method::POST, "offer").map_err(off)?.json(&body).send().await?).await?.json().await?;
        if v["state"] == "clash" { let mut s = j.s.lock(); s.taken_n = v["count"].as_u64().unwrap_or(1) as usize; s.taken = v["names"].as_array().into_iter().flatten().filter_map(|x| x.as_str().map(Into::into)).take(5).collect(); return Err(Halt::Clash); }
        offer = v["id"].as_str().unwrap_or("").into();
        j.s.lock().offer = offer.clone();
        if v["state"] == "waiting" { set(n, j, St::Asking, ""); }
        n.jobs.save();
    }
    let gots: HashMap<u64, (u64, bool)> = loop {
        let r = peers::request(n, &peer, Method::GET, &format!("offer/{offer}")).map_err(off)?.send().await?;
        // The other side was restarted and no longer knows this offer: ask again.
        if r.status() == 404 { j.s.lock().offer.clear(); return Err(Halt::Net); }
        let v: Value = check(r).await?.json().await?;
        match v["state"].as_str() {
            Some("waiting") => { set(n, j, St::Asking, ""); }
            Some("declined") => return Err(Halt::Fatal("declined")),
            _ => break v["files"].as_array().cloned().unwrap_or_default().iter().map(|f| (f[0].as_u64().unwrap_or(0), (f[1].as_u64().unwrap_or(0), f[2] == true))).collect(),
        }
    };
    set(n, j, St::Running, "");
    let todo = {
        let mut s = j.s.lock();
        let mut sum = 0;
        for (i, f) in s.files.iter_mut().enumerate() { let g = gots.get(&(i as u64)).copied().unwrap_or((0, false)); f.done = g.1 || f.size == 0; sum += if f.done { f.size } else { g.0 }; }
        j.got.store(sum, Ordering::Relaxed);
        s.files.iter().enumerate().filter(|(_, f)| !f.done && f.fail.is_empty()).map(|(i, f)| (i, f.clone(), gots.get(&(i as u64)).map(|g| g.0).unwrap_or(0))).collect::<Vec<_>>()
    };
    let mut st = futures::stream::iter(todo).map(|(i, f, at)| { let (peer, offer) = (peer.clone(), offer.clone()); async move { (i, put_one(n, j, &peer, &offer, i, &f, at).await) } }).buffer_unordered(4);
    while let Some((i, r)) = st.next().await {
        let mut s = j.s.lock();
        match r? { None => s.files[i].done = true, Some(w) => s.files[i].fail = w.into() }
    }
    Ok(())
}

async fn put_one(n: &N, j: &Arc<Job>, peer: &str, offer: &str, i: usize, f: &JFile, at: u64) -> Result<Option<&'static str>, Halt> {
    let (m, src, sub) = (n.clone(), f.src.clone(), f.sub.clone());
    let o = tokio::task::spawn_blocking(move || -> Result<_> { let mut l = local_loc(&m, &src)?; if let Loc::Ext { rel, .. } = &mut l { *rel = sub; } Ok((l.stat()?, l.open()?)) }).await.map_err(|_| Halt::Fatal("write"))?;
    let Ok((e, file)) = o else { return Ok(Some("not_found")) };
    if e.size != f.size { return Ok(Some("changed")); }
    let j2 = j.clone();
    let body = api::read_stream(n.clone(), file, at, f.size - at, None, None, true).inspect(move |b| { if let Ok(b) = b { j2.got.fetch_add(b.len() as u64, Ordering::Relaxed); } });
    let r = peers::request(n, peer, Method::PUT, &format!("offer/{offer}/{i}?offset={at}")).map_err(off)?.header("content-length", f.size - at).body(reqwest::Body::wrap_stream(body)).send().await?;
    if r.status() == 409 { tokio::time::sleep(Duration::from_millis(500)).await; return Err(Halt::Net); }
    let v: Value = check(r).await?.json().await?;
    if v["done"] == true { Ok(None) } else { Err(Halt::Net) }
}


#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn planner_never_overwrites() {
        let t = tempfile::tempdir().unwrap();
        std::fs::write(t.path().join("a.txt"), "").unwrap();
        std::fs::create_dir(t.path().join("pics")).unwrap();
        let mut p = Planner::new(t.path());
        let r = |p: PathBuf| p.strip_prefix(t.path()).unwrap().to_string_lossy().replace('\\', "/");
        assert_eq!(r(p.place("a.txt")), "a (2).txt");
        assert_eq!(r(p.place("a.txt")), "a (3).txt");
        assert_eq!(r(p.place("pics/1.jpg")), "pics (2)/1.jpg");
        assert_eq!(r(p.place("pics/sub/2.jpg")), "pics (2)/sub/2.jpg");
        assert_eq!(r(p.place("pics/1.JPG")), "pics (2)/1 (2).JPG");
        assert_eq!(r(p.place("../../x")), "_/_/x");
    }
}
