//! Who is taking what right now, and how fast it may go.
use crate::{config::*, server::{Caller, Kind}, Node, N};
use serde::Serialize;
use serde_json::{json, Value};
use std::{collections::HashMap, sync::atomic::Ordering, time::{Duration, Instant}};

#[derive(Clone, Serialize)]
pub struct Row {
    pub id: String,
    /// The device, and its name as it calls itself.
    pub from: String,
    pub who: String,
    pub item: String,
    pub path: String,
    /// copy, view or zip
    pub what: &'static str,
    pub size: u64,
    pub got: u64,
    pub speed: u64,
    pub at: u64,
    pub end: u64,
    /// run, done or cut
    pub state: &'static str,
    #[serde(skip)] open: u32,
    #[serde(skip)] last: Option<Instant>,
    #[serde(skip)] was: u64,
}

#[derive(Default)]
pub struct Live { rows: HashMap<String, Row>, key: HashMap<(String, String), String>, old: std::collections::VecDeque<Row>, barred: HashMap<String, Instant>, dirty: bool }

/// Held while one file is being read. Letting go of it ends the row.
pub struct Hold { n: N, id: String }
impl Hold {
    pub fn add(&self, k: u64) { if let Some(r) = self.n.live.lock().rows.get_mut(&self.id) { r.got += k; r.last = Some(Instant::now()); } }
    pub fn stopped(&self) -> bool { let l = self.n.live.lock(); l.rows.get(&self.id).map(|r| r.state == "cut").unwrap_or(true) }
}
impl Drop for Hold { fn drop(&mut self) { let mut l = self.n.live.lock(); if let Some(r) = l.rows.get_mut(&self.id) { r.open -= 1; r.last = Some(Instant::now()); } } }

pub fn begin(n: &N, c: &Caller, item: &str, path: String, what: &'static str, size: u64, start: u64) -> Option<Hold> {
    if c.kind == Kind::Owner { return None; }
    let mut l = n.live.lock();
    let k = (c.id.clone() + &c.name, if path.is_empty() { item.to_string() } else { path.clone() });
    // A player asks for a video piece by piece; that is still one row.
    let id = l.key.get(&k).filter(|i| l.rows.get(*i).is_some_and(|r| r.state == "run")).cloned().unwrap_or_else(|| rand_id(6));
    let r = l.rows.entry(id.clone()).or_insert_with(|| Row { id: id.clone(), from: c.id.clone(), who: c.name.clone(), item: item.into(), path, what, size, got: 0, speed: 0, at: now(), end: 0, state: "run", open: 0, last: None, was: start });
    r.open += 1;
    r.got = start;
    r.last = Some(Instant::now());
    l.key.insert(k, id.clone());
    l.dirty = true;
    Some(Hold { n: n.clone(), id })
}

/// True while this device may not start again, right after the owner stopped it.
pub fn stopped(n: &Node, c: &Caller) -> bool { c.kind != Kind::Owner && n.live.lock().barred.get(&(c.id.clone() + &c.name)).is_some_and(|t| *t > Instant::now()) }

/// Ends everything this device is taking now. It can ask again after a short while; to keep it out for good there is the block.
pub fn stop(n: &Node, from: &str, who: &str) {
    let mut l = n.live.lock();
    l.barred.retain(|_, t| *t > Instant::now());
    l.barred.insert(from.to_string() + who, Instant::now() + Duration::from_secs(10));
    for r in l.rows.values_mut().filter(|r| r.from == from && r.who == who) { r.state = "cut"; }
    l.dirty = true;
}

pub fn view(n: &Node) -> Value {
    let l = n.live.lock();
    let mut v: Vec<_> = l.rows.values().collect();
    v.sort_by(|a, b| b.at.cmp(&a.at).then(a.item.cmp(&b.item)));
    json!({"now": v.iter().take(200).collect::<Vec<_>>(), "count": v.len(), "old": l.old.iter().take(100).collect::<Vec<_>>()})
}

/// Once a second: speeds, and rows that have come to their end.
pub fn run(n: N) {
    tokio::spawn(async move {
        let mut t = tokio::time::interval(Duration::from_secs(1));
        t.set_missed_tick_behavior(tokio::time::MissedTickBehavior::Delay);
        loop {
            t.tick().await;
            let tell = {
                let mut l = n.live.lock();
                let l = &mut *l;
                if l.rows.is_empty() && !l.dirty { continue; }
                let mut ended = vec![];
                for r in l.rows.values_mut() {
                    let now_speed = r.got.saturating_sub(r.was);
                    r.was = r.got;
                    r.speed = if r.speed == 0 { now_speed } else { (r.speed * 6 + now_speed * 4) / 10 };
                    let idle = r.last.map(|t| t.elapsed().as_secs()).unwrap_or(0);
                    let whole = r.size > 0 && r.got >= r.size;
                    if r.open == 0 && (r.state == "cut" || whole || r.size == 0 && r.what != "view" || idle >= 8) { ended.push(r.id.clone()); }
                }
                for id in ended {
                    let mut r = l.rows.remove(&id).unwrap();
                    r.end = now(); r.speed = 0;
                    if r.state == "run" { r.state = if r.what != "copy" || r.size == 0 || r.got >= r.size { "done" } else { "cut" }; }
                    l.old.push_front(r);
                }
                l.old.truncate(100);
                let rows = &l.rows;
                l.key.retain(|_, id| rows.contains_key(id));
                l.dirty = false;
                true
            };
            if tell && n.windows.load(Ordering::Relaxed) > 0 { let v = view(&n); n.emit(json!({"t":"live","live":v})); }
        }
    });
}

/// One budget for everything this device sends and takes, so a big copy leaves room for the others on the network.
#[derive(Default)]
pub struct Pace(parking_lot::Mutex<Option<Instant>>);
impl Pace {
    /// How long to wait after moving this many bytes. `limit` is in bytes a second, 0 for none.
    pub fn after(&self, bytes: u64, limit: u64) -> Duration {
        if limit == 0 { *self.0.lock() = None; return Duration::ZERO; }
        let now = Instant::now();
        let mut g = self.0.lock();
        let from = g.filter(|t| *t > now).unwrap_or(now);
        let to = from + Duration::from_secs_f64(bytes as f64 / limit as f64);
        *g = Some(to);
        // A pause never outlasts a changed setting by much.
        (to - now).min(Duration::from_secs(5))
    }
}
