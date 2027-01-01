//! Files and short texts that another device wants to send here.
use crate::{api, config::*, fsx, jobs, platform, server::{err, Caller, Kind, Res}, Node, N};
use axum::{extract::{Path, Query, Request, State}, response::IntoResponse, Extension, Json};
use futures::StreamExt;
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use std::{collections::HashSet, path::PathBuf, time::{Duration, Instant}};

#[derive(Clone, Copy, PartialEq, Serialize, Debug)]
#[serde(rename_all = "lowercase")]
pub enum State_ { Waiting, Accepted, Declined, Done }

#[derive(Clone)]
pub struct OFile { pub rel: String, pub size: u64, pub mtime: u64, pub got: u64, pub done: bool, pub busy: bool, pub kept: bool, pub path: PathBuf }

pub struct Offer {
    pub id: String, pub from: String, pub from_name: String, pub ip: String, pub text: String, pub files: Vec<OFile>, pub total: u64,
    pub state: State_, pub touched: Instant, pub target: Option<PathBuf>, pub dest: PathBuf, pub at: u64,
    /// Fill up what is there instead of laying things beside it, and then leave alone what exists.
    pub merge: bool, pub skip: bool,
}

#[derive(Deserialize)]
pub struct NewFile { pub name: String, pub size: u64, #[serde(default)] pub mtime: u64 }

#[derive(Deserialize)]
#[serde(default)]
#[derive(Default)]
pub struct New { pub files: Vec<NewFile>, pub text: String, pub root: String, pub path: String, pub clash: String, pub ask: bool }

pub fn view(o: &Offer) -> Value {
    let got: u64 = o.files.iter().map(|f| f.got).sum();
    json!({"id": o.id, "from": o.from, "name": o.from_name, "text": o.text, "count": o.files.len(), "total": o.total, "got": got, "state": o.state, "at": o.at,
        "files": o.files.iter().take(5).map(|f| f.rel.clone()).collect::<Vec<_>>(), "dest": o.dest.display().to_string()})
}

pub async fn create(State(n): State<N>, Extension(c): Extension<Caller>, Json(a): Json<New>) -> Res {
    if a.files.is_empty() && a.text.is_empty() || a.files.len() > 200_000 || a.text.len() > 100_000 { return Err(err(400, "bad_path")); }
    let target = if a.root.is_empty() { None } else {
        api::writable(&n, &c)?;
        match api::locate(&n, &c, &a.root, &a.path)?.0 { fsx::Loc::Disk { full, .. } if full.is_dir() => Some(full), _ => return Err(err(403, "read_only")) }
    };
    let merge = target.is_some() && (a.ask || !a.clash.is_empty()) && a.clash != "both";
    if let (Some(dir), true) = (&target, merge) {
        // Filling up a folder that exists must not lead into what this device may not see.
        let (m, c2, dir, clash) = (n.clone(), c.clone(), dir.clone(), a.clash.clone());
        let rels: Vec<String> = a.files.iter().map(|f| f.name.clone()).collect();
        let (root, path) = (a.root.clone(), a.path.clone());
        let found = tokio::task::spawn_blocking(move || -> Res<(usize, Vec<String>)> {
            let base = match api::locate(&m, &c2, &root, &path)?.0 { fsx::Loc::Disk { base, .. } => base, _ => return Err(err(403, "read_only")) };
            let (rules, mut p, mut ok, mut v) = (api::rules(&m, &c2), jobs::Planner::merging(&dir), HashSet::new(), vec![]);
            for r in &rels { let f = p.place(r); if !rules.reach(&base, &f, &mut ok) { return Err(err(403, "read_only")); } v.push(f); }
            Ok(if clash.is_empty() { jobs::taken(&dir, v.into_iter()) } else { (0, vec![]) })
        }).await.map_err(|_| err(500, "io"))??;
        if found.0 > 0 { return Ok(Json(json!({"state": "clash", "count": found.0, "names": found.1})).into_response()); }
    }
    let (rcv, trusted) = { let g = n.cfg.read(); (g.receive, g.trusted.iter().any(|t| t.id == c.id)) };
    // A share's own write permission already covers files put straight into it.
    if target.is_none() && rcv == Receive::Off { return Err(err(403, "receive_off")); }
    let total = a.files.iter().fold(0u64, |s, f| s.saturating_add(f.size));
    let dest = target.clone().unwrap_or_else(|| n.download_dir());
    if let Some(free) = platform::free_space(&dest) { if total > free.saturating_sub(100 << 20) && total > 0 { return Err(err(507, "no_space")); } }
    let o = Offer {
        id: rand_id(12), from: c.id.clone(), from_name: c.name.clone(), ip: c.ip.clone(), text: a.text, merge, skip: a.clash == "skip", total, state: State_::Waiting, touched: Instant::now(), target, dest, at: now(),
        files: a.files.into_iter().map(|f| OFile { rel: f.name, size: f.size, mtime: f.mtime, got: 0, done: false, busy: false, kept: false, path: PathBuf::new() }).collect(),
    };
    let id = o.id.clone();
    let auto = o.target.is_some() || !o.text.is_empty() || rcv == Receive::Auto || trusted || c.kind == Kind::Owner;
    {
        let mut m = n.offers.lock();
        if m.values().filter(|x| x.state == State_::Waiting && x.ip == c.ip).count() >= 5 || m.len() > 300 { return Err(err(429, "busy")); }
        m.insert(id.clone(), o);
    }
    if auto { decide(&n, &id, true)?; } else { let v = view(&n.offers.lock()[&id]); n.emit(json!({"t":"offer","offer":v})); }
    n.emit(json!({"t":"offers"}));
    let st = n.offers.lock().get(&id).map(|o| o.state);
    Ok(Json(json!({"id": id, "state": st})).into_response())
}

/// The owner's yes or no. A yes fixes where each file will go.
pub fn decide(n: &Node, id: &str, yes: bool) -> Res<()> {
    let mut m = n.offers.lock();
    let o = m.get_mut(id).ok_or(err(404, "not_found"))?;
    if o.state != State_::Waiting { return Ok(()); }
    o.touched = Instant::now();
    if !yes { o.state = State_::Declined; drop(m); n.emit(json!({"t":"offers"})); return Ok(()); }
    if !o.text.is_empty() && o.files.is_empty() {
        o.state = State_::Done;
        let v = view(o);
        let who = o.from_name.clone();
        drop(m);
        n.note(&who, "text", "");
        n.emit(json!({"t":"text","offer":v}));
        return Ok(());
    }
    std::fs::create_dir_all(&o.dest)?;
    let mut p = if o.merge { jobs::Planner::merging(&o.dest) } else { jobs::Planner::new(&o.dest) };
    for f in &mut o.files { f.path = p.place(&f.rel); if o.skip && f.path.exists() { f.done = true; f.size = 0; f.kept = true; } }
    o.state = State_::Accepted;
    for f in &mut o.files {
        if f.size == 0 && !f.kept { if let Some(d) = f.path.parent() { std::fs::create_dir_all(d)?; } std::fs::File::create(&f.path)?; f.done = true; }
    }
    finish(n, o);
    drop(m);
    n.emit(json!({"t":"offers"}));
    Ok(())
}

/// The file itself, or the folder it came in.
pub fn top(p: &std::path::Path, dest: &std::path::Path) -> String {
    p.strip_prefix(dest).ok().and_then(|r| r.components().next()).map(|c| dest.join(c)).unwrap_or(p.into()).display().to_string()
}

fn finish(n: &Node, o: &mut Offer) {
    if o.state == State_::Accepted && o.files.iter().all(|f| f.done) {
        o.state = State_::Done;
        let mut tops: Vec<String> = vec![];
        for f in &o.files { let t = top(&f.path, &o.dest); if tops.last() != Some(&t) && tops.len() < 1000 { tops.push(t); } }
        tops.sort(); tops.dedup();
        n.log(&o.from_name, "received", &if o.files.len() == 1 { o.files[0].path.file_name().unwrap_or_default().to_string_lossy().into_owned() } else { format!("{} ({})", o.files[0].rel.split('/').next().unwrap_or(""), o.files.len()) }, tops);
        n.emit(json!({"t":"received","offer":view(o),"path":o.files[0].path.display().to_string()}));
    }
}

fn mine<'a>(m: &'a mut std::collections::HashMap<String, Offer>, id: &str, c: &Caller) -> Res<&'a mut Offer> {
    m.get_mut(id).filter(|o| o.from == c.id).ok_or(err(404, "not_found"))
}

/// Waits up to 20 seconds for an answer, so the sender hears it at once.
pub async fn status(State(n): State<N>, Extension(c): Extension<Caller>, Path(id): Path<String>) -> Res {
    let start = Instant::now();
    loop {
        {
            let mut m = n.offers.lock();
            let o = mine(&mut m, &id, &c)?;
            if o.state != State_::Waiting || start.elapsed().as_secs() >= 20 {
                let open: Vec<_> = o.files.iter().enumerate().filter(|(_, f)| f.got > 0 || f.done).map(|(i, f)| json!([i, f.got, f.done])).collect();
                return Ok(Json(json!({"state": o.state, "files": open})).into_response());
            }
            o.touched = Instant::now();
        }
        tokio::time::sleep(Duration::from_millis(250)).await;
    }
}

pub async fn withdraw(State(n): State<N>, Extension(c): Extension<Caller>, Path(id): Path<String>) -> Res {
    { let mut m = n.offers.lock(); mine(&mut m, &id, &c)?; if let Some(o) = m.remove(&id) { clear(&o); } }
    n.emit(json!({"t":"offers"}));
    Ok(Json(json!({"ok": true})).into_response())
}

pub fn clear(o: &Offer) { for f in &o.files { if !f.done && f.got > 0 { let _ = std::fs::remove_file(jobs::part(&f.path)); } } }

#[derive(Deserialize)]
pub struct Off { #[serde(default)] offset: u64 }

/// Marks the file free again however the upload ends, including a dropped connection.
struct Busy(N, String, usize);
impl Drop for Busy {
    fn drop(&mut self) { if let Some(o) = self.0.offers.lock().get_mut(&self.1) { o.files[self.2].busy = false; o.touched = Instant::now(); } }
}

pub async fn upload(State(n): State<N>, Extension(c): Extension<Caller>, Path((id, i)): Path<(String, usize)>, Query(a): Query<Off>, q: Request) -> Res {
    let f = {
        let mut m = n.offers.lock();
        let o = mine(&mut m, &id, &c)?;
        if o.state != State_::Accepted && o.state != State_::Done { return Err(err(403, "declined")); }
        let f = o.files.get_mut(i).ok_or(err(404, "not_found"))?;
        if f.done { return Ok(Json(json!({"done": true, "got": f.size})).into_response()); }
        if f.busy { return Err(err(409, "busy")); }
        if a.offset != f.got { return Err(crate::server::Fail(axum::http::StatusCode::CONFLICT, "offset", json!(f.got))); }
        f.busy = true;
        f.clone()
    };
    let _busy = Busy(n.clone(), id.clone(), i);
    n.streams.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
    let (m, id2) = (n.clone(), id.clone());
    let tick = parking_lot::Mutex::new(Instant::now());
    let r = jobs::pump(q.into_body().into_data_stream().map(|r| r.map_err(anyhow::Error::from)), &jobs::part(&f.path), f.got, f.size, Some(&n), |b| {
        if let Some(o) = m.offers.lock().get_mut(&id2) { o.files[i].got += b; o.touched = Instant::now(); } else { return false; }
        let mut t = tick.lock();
        if t.elapsed().as_millis() > 400 { *t = Instant::now(); m.emit(json!({"t":"offers"})); }
        true
    }).await;
    n.streams.fetch_sub(1, std::sync::atomic::Ordering::Relaxed);
    let got = r.map_err(|e| { sync_got(&n, &id, i); if e.downcast_ref::<std::io::Error>().map(jobs::disk_full).unwrap_or(false) { err(507, "no_space") } else { e.into() } })?;
    let mut m = n.offers.lock();
    let o = mine(&mut m, &id, &c)?;
    if got == f.size {
        jobs::seal(&f.path, f.mtime)?;
        o.files[i].done = true;
        finish(&n, o);
    } else { o.files[i].got = got; }
    drop(m);
    n.emit(json!({"t":"offers"}));
    Ok(Json(json!({"done": got == f.size, "got": got})).into_response())
}

/// After a broken upload, trust what is really on the disk.
fn sync_got(n: &Node, id: &str, i: usize) {
    if let Some(o) = n.offers.lock().get_mut(id) { let f = &mut o.files[i]; f.got = std::fs::metadata(jobs::part(&f.path)).map(|m| m.len()).unwrap_or(0); }
}

pub fn expire(n: &Node) {
    let mut m = n.offers.lock();
    let dead: HashSet<String> = m.values().filter(|o| {
        let idle = o.touched.elapsed().as_secs();
        match o.state { State_::Waiting => idle > 180, State_::Accepted => idle > 86400, State_::Declined => idle > 60, State_::Done => idle > 86400 && o.text.is_empty() || idle > 7 * 86400 }
    }).map(|o| o.id.clone()).collect();
    for id in &dead { if let Some(o) = m.remove(id) { clear(&o); } }
    drop(m);
    if !dead.is_empty() { n.emit(json!({"t":"offers"})); }
}
