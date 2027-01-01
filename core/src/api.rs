//! What one device offers to the others.
use crate::{live, config::*, fsx::{self, Entry, Loc}, offers, peers, print, server::{err, Caller, Fail, Kind, PeerId, Res}, Fails, N};
use argon2::{password_hash::{PasswordHash, SaltString}, Argon2, PasswordHasher, PasswordVerifier};
use axum::{body::Body, extract::{ConnectInfo, DefaultBodyLimit, Query, Request, State}, http::{header, HeaderMap, HeaderValue, Method, StatusCode}, middleware::{self, Next}, response::{IntoResponse, Response}, routing::{get, post, put}, Extension, Json, Router};
use bytes::Bytes;
use serde::Deserialize;
use serde_json::{json, Value};
use sha2::{Digest, Sha256};
use std::{io::{Read, Seek, SeekFrom, Write}, net::SocketAddr, sync::atomic::Ordering, time::{Duration, Instant}};

pub const BLOCK: usize = 512 * 1024;

#[derive(Deserialize, Default)]
#[serde(default)]
pub struct At { pub root: String, pub path: String, pub name: Option<String>, #[serde(deserialize_with = "flag")] pub dl: bool, pub q: String, pub items: String }

fn flag<'de, D: serde::Deserializer<'de>>(d: D) -> Result<bool, D::Error> { Ok(matches!(String::deserialize(d)?.as_str(), "1" | "true")) }

pub fn router(n: N) -> Router {
    Router::new()
        .route("/v1/hello", get(|State(n): State<N>, Extension(c): Extension<Caller>| async move { Json(peers::my_hello(&n, has_pass(&n, &c), may_write(&n, &c))) }))
        .route("/v1/auth", post(auth))
        .route("/v1/roots", get(roots))
        .route("/v1/list", get(list))
        .route("/v1/tree", get(tree))
        .route("/v1/search", get(search))
        .route("/v1/file", get(file))
        .route("/v1/thumb", get(crate::thumb::get))
        .route("/v1/zip", get(zip))
        .route("/v1/mkdir", post(mkdir))
        .route("/v1/rename", post(rename))
        .route("/v1/delete", post(delete))
        .route("/v1/printers", get(print::shared))
        .route("/v1/print", post(print::accept))
        .route("/v1/print/{id}", get(print::status).delete(print::cancel))
        .route("/v1/offer", post(offers::create))
        .route("/v1/offer/{id}", get(offers::status).delete(offers::withdraw))
        .route("/v1/offer/{id}/{i}", put(offers::upload))
        .layer(DefaultBodyLimit::max(64 << 20))
        .layer(middleware::from_fn_with_state(n.clone(), who))
        .with_state(n)
}

/// Work out who is calling, and turn away blocked devices.
async fn who(State(n): State<N>, mut q: Request, next: Next) -> Response {
    if q.extensions().get::<Caller>().is_none() {
        let Some(PeerId(id)) = q.extensions().get::<PeerId>().cloned() else { return err(401, "who").into_response() };
        let ip = q.extensions().get::<ConnectInfo<SocketAddr>>().map(|a| a.0.ip().to_string()).unwrap_or_default();
        let h = |k: &str| q.headers().get(k).and_then(|v| v.to_str().ok()).map(|v| percent_encoding::percent_decode_str(v).decode_utf8_lossy().chars().filter(|c| !c.is_control()).take(80).collect::<String>());
        let via = h("x-fz-via");
        let name = h("x-fz-name").unwrap_or_default();
        let c = Caller { kind: Kind::Peer, name: match &via { Some(v) => format!("{v} · {name}"), None => name }, id, ip, browser: via.is_some(), token: h("x-fz-token").filter(|t| !t.is_empty()) };
        q.extensions_mut().insert(c);
    }
    let c = q.extensions().get::<Caller>().unwrap().clone();
    {
        let g = n.cfg.read();
        if g.blocked.iter().any(|b| b.id == c.id) { return err(403, "blocked").into_response(); }
        if c.browser && !g.allow_browser { return err(403, "browser_off").into_response(); }
    }
    next.run(q).await
}

fn token_hash(t: &str) -> String { hex::encode(Sha256::digest(t.as_bytes())) }

pub fn has_pass(n: &N, c: &Caller) -> bool {
    if c.kind == Kind::Owner { return true; }
    let Some(t) = &c.token else { return false };
    let h = token_hash(t);
    n.cfg.read().sessions.iter().any(|s| s.hash == h && s.until > now())
}

/// Every look at files starts here.
pub fn gate(n: &N, c: &Caller) -> Res<()> {
    if c.kind == Kind::Owner || n.phone() { return Ok(()); }
    if n.cfg.read().mode == Mode::Password && !has_pass(n, c) { return Err(err(401, "password")); }
    Ok(())
}

pub fn hash_password(p: &str) -> String {
    Argon2::default().hash_password(p.as_bytes(), &SaltString::generate(&mut rand::rngs::OsRng)).unwrap().to_string()
}

#[derive(Deserialize)]
struct Pw { password: String }

async fn auth(State(n): State<N>, Extension(c): Extension<Caller>, Json(p): Json<Pw>) -> Res {
    let hash = { let g = n.cfg.read(); if g.mode != Mode::Password { return Ok(Json(json!({"token": ""})).into_response()); } g.pw_hash.clone() };
    // Counted by address: a new device id costs nothing, a new address does. The try is
    // counted before the check, so many tries at once cannot slip past the limit.
    {
        let mut f = n.fails.lock();
        if f.len() > 4096 { f.clear(); }
        let e = f.entry(c.ip.clone()).or_insert_with(Fails::default);
        if let Some(t) = e.until {
            if t > Instant::now() { return Err(Fail(StatusCode::TOO_MANY_REQUESTS, "wait", json!((t - Instant::now()).as_secs() + 1))); }
            e.until = None;
        }
        e.n += 1;
        if e.n >= 5 { e.n = 0; e.rounds += 1; e.until = Some(Instant::now() + Duration::from_secs(60u64 << e.rounds.min(7).saturating_sub(1))); }
    }
    let ok = tokio::task::spawn_blocking(move || PasswordHash::new(&hash).map(|h| Argon2::default().verify_password(p.password.as_bytes(), &h).is_ok()).unwrap_or(false)).await.unwrap_or(false);
    if !ok {
        n.note(&c.name, "wrong_password", "");
        let f = n.fails.lock();
        let left = f.get(&c.ip).map(|e| if e.until.is_some() { 0 } else { 5 - e.n }).unwrap_or(5);
        return Err(Fail(StatusCode::FORBIDDEN, "wrong", json!(left)));
    }
    n.fails.lock().remove(&c.ip);
    let t = rand_id(24);
    {
        let mut g = n.cfg.write();
        g.sessions.retain(|s| s.until > now());
        if g.sessions.len() > 200 { g.sessions.remove(0); }
        g.sessions.push(Session { hash: token_hash(&t), who: c.name.clone(), until: now() + 30 * 86400 });
        let _ = g.save(&n.dir);
    }
    n.note(&c.name, "login", "");
    Ok(Json(json!({"token": t})).into_response())
}

/// A share with names on it is for the apps of those devices. A browser cannot prove which device it
/// runs on, and one that comes in through another PC is not that PC, so browsers never see it.
pub fn sees(c: &Caller, s: &Share) -> bool { c.kind == Kind::Owner || !s.over() && (s.only.is_empty() || (c.kind == Kind::Peer && !c.browser && s.only.iter().any(|k| k.id == c.id))) }

/// The rules for this caller. In the open modes a whole drive is visible, so what is meant for others is cut out of it here.
pub fn rules(n: &N, c: &Caller) -> fsx::Rules {
    let mut r = n.rules();
    let hide: Vec<String> = n.cfg.read().shares.iter().filter(|s| !s.path.contains("://") && !sees(c, s)).map(|s| s.path.clone()).collect();
    r.barred = hide.iter().filter_map(|p| std::fs::canonicalize(p).ok()).collect();
    r
}

pub fn roots_for(n: &N, c: &Caller) -> Vec<(fsx::RootInfo, String)> {
    let g = n.cfg.read().clone();
    fsx::roots(&g, n.phone(), &n.ext, &|s| sees(c, s))
}

pub fn locate(n: &N, c: &Caller, root: &str, path: &str) -> Res<(Loc, String)> {
    let (info, real) = roots_for(n, c).into_iter().find(|r| r.0.id == root).ok_or(err(404, "not_found"))?;
    let parts = fsx::split_rel(path)?;
    let name = parts.last().map(|s| s.to_string()).unwrap_or(info.name);
    let loc = match (&n.ext, real.contains("://")) {
        (Some(x), true) => Loc::Ext { x: x.clone(), uri: real, rel: parts.join("/") },
        _ => Loc::disk(std::path::Path::new(&real), path, &rules(n, c))?,
    };
    Ok((loc, name))
}

/// Asked again whenever a setting changes while something is being read.
pub type Still = Box<dyn Fn() -> bool + Send>;
fn still(n: &N, c: &Caller, root: &str, path: &str) -> Option<Still> {
    if c.kind == Kind::Owner { return None; }
    let (n, c, root, path) = (n.clone(), c.clone(), root.to_string(), path.to_string());
    Some(Box::new(move || gate(&n, &c).is_ok() && locate(&n, &c, &root, &path).is_ok()))
}
struct Watch { n: N, rev: u64, ok: Option<Still> }
impl Watch {
    fn new(n: &N, ok: Option<Still>) -> Watch { Watch { rev: n.rev.load(Ordering::Relaxed), n: n.clone(), ok } }
    fn check(&mut self) -> std::io::Result<()> {
        let Some(ok) = &self.ok else { return Ok(()) };
        let r = self.n.rev.load(Ordering::Relaxed);
        if r != self.rev { self.rev = r; if !ok() { return Err(std::io::ErrorKind::PermissionDenied.into()); } }
        Ok(())
    }
}

async fn blocking<T: Send + 'static>(f: impl FnOnce() -> Res<T> + Send + 'static) -> Res<T> {
    tokio::task::spawn_blocking(f).await.map_err(|_| err(500, "io"))?
}

async fn roots(State(n): State<N>, Extension(c): Extension<Caller>) -> Res {
    gate(&n, &c)?;
    let v = blocking(move || { Ok(roots_for(&n, &c).into_iter().map(|r| r.0).collect::<Vec<_>>()) }).await?;
    Ok(Json(v).into_response())
}

async fn list(State(n): State<N>, Extension(c): Extension<Caller>, Query(a): Query<At>) -> Res {
    gate(&n, &c)?;
    let v = blocking(move || { let (l, _) = locate(&n, &c, &a.root, &a.path)?; Ok(l.list(&rules(&n, &c))?) }).await?;
    Ok(Json(v).into_response())
}

/// Lines of JSON written by a worker thread while the other side reads them.
fn lines(f: impl FnOnce(&mut dyn FnMut(&Value) -> bool) + Send + 'static) -> Response {
    let (tx, rx) = tokio::sync::mpsc::channel::<Result<Bytes, std::io::Error>>(8);
    tokio::task::spawn_blocking(move || {
        let mut buf = Vec::with_capacity(70_000);
        let mut last = Instant::now();
        f(&mut |v| {
            let _ = serde_json::to_writer(&mut buf, v);
            buf.push(b'\n');
            if buf.len() > 65_536 || last.elapsed().as_millis() > 200 { last = Instant::now(); return tx.blocking_send(Ok(std::mem::take(&mut buf).into())).is_ok(); }
            !tx.is_closed()
        });
        let _ = tx.blocking_send(Ok(buf.into()));
    });
    Body::from_stream(tokio_stream::wrappers::ReceiverStream::new(rx)).into_response()
}

/// Everything inside a folder, one line per file. The last line proves the list is complete.
async fn tree(State(n): State<N>, Extension(c): Extension<Caller>, Query(a): Query<At>) -> Res {
    gate(&n, &c)?;
    let (m, d, r, p) = (n.clone(), c.clone(), a.root.clone(), a.path.clone());
    let (loc, name) = blocking(move || locate(&m, &d, &r, &p)).await?;
    n.log(&c.name, "copy", &name, loc.place());
    Ok(lines(move |out| {
        let rules = rules(&n, &c);
        let done = loc.walk("", &rules, &mut |rel, _, e: &Entry| out(&json!({"p": rel, "s": e.size, "m": e.mtime, "d": e.dir})));
        if matches!(done, Ok(true)) { out(&json!({"end": true})); }
    }))
}

async fn search(State(n): State<N>, Extension(c): Extension<Caller>, Query(a): Query<At>) -> Res {
    gate(&n, &c)?;
    let want = a.q.trim().to_lowercase();
    if want.is_empty() { return Err(err(400, "bad_path")); }
    let roots: Vec<String> = if a.root.is_empty() {
        // The home folder is on a drive that is searched anyway.
        let v = roots_for(&n, &c);
        let drives = v.iter().any(|r| r.0.kind == "drive");
        v.into_iter().filter(|r| !(drives && r.0.kind == "home")).map(|r| r.0.id).collect()
    } else { vec![a.root.clone()] };
    Ok(lines(move |out| {
        let (rules, start, mut hits) = (rules(&n, &c), Instant::now(), 0);
        for r in roots {
            let Ok((loc, name)) = locate(&n, &c, &r, &a.path) else { continue };
            let go = loc.walk("", &rules, &mut |rel, _, e| {
                if start.elapsed().as_secs() > 30 || hits >= 500 { return false; }
                let nm = if rel.is_empty() { &name } else { &e.name };
                if nm.to_lowercase().contains(&want) && !(rel.is_empty() && e.dir) {
                    hits += 1;
                    return out(&json!({"root": r, "p": fsx::join(&a.path, rel), "n": nm, "s": e.size, "m": e.mtime, "d": e.dir}));
                }
                true
            });
            if matches!(go, Ok(false)) { break; }
        }
    }))
}

/// "a.txt, b.txt, c.txt +4"
pub fn few<'a>(v: impl ExactSizeIterator<Item = &'a str>) -> String {
    let more = v.len().saturating_sub(3);
    v.take(3).collect::<Vec<_>>().join(", ") + &if more > 0 { format!(" +{more}") } else { String::new() }
}

pub fn etag(e: &Entry) -> String { format!("\"{}-{}\"", e.size, e.mtime) }

/// "bytes=5-", "bytes=5-9" or "bytes=-3", as (start, length). None means the range cannot be met.
fn range(h: &str, size: u64) -> Option<(u64, u64)> {
    let (a, b) = h.strip_prefix("bytes=")?.split(',').next()?.split_once('-')?;
    let (s, e) = match (a.trim(), b.trim()) {
        ("", b) => (size.saturating_sub(b.parse().ok()?), size.checked_sub(1)?),
        (a, "") => (a.parse().ok()?, size.checked_sub(1)?),
        (a, b) => (a.parse().ok()?, b.parse::<u64>().ok()?.min(size.checked_sub(1)?)),
    };
    (s <= e && s < size).then(|| (s, e - s + 1))
}

pub fn read_stream(n: N, f: std::fs::File, start: u64, len: u64, ok: Option<Still>, hold: Option<live::Hold>, pace: bool) -> impl futures::Stream<Item = std::io::Result<Bytes>> {
    let (tx, rx) = tokio::sync::mpsc::channel(4);
    n.streams.fetch_add(1, Ordering::Relaxed);
    tokio::task::spawn_blocking(move || {
        let mut w = Watch::new(&n, ok);
        let run = || -> std::io::Result<()> {
            let mut f = f;
            if start > 0 { f.seek(SeekFrom::Start(start))?; }
            let mut left = len;
            while left > 0 {
                // Turning sharing off, or taking a file off the list, also ends what is being read right now.
                w.check()?;
                if hold.as_ref().is_some_and(|h| h.stopped()) { return Err(std::io::ErrorKind::PermissionDenied.into()); }
                let want = left.min(BLOCK as u64) as usize;
                let mut b = Vec::with_capacity(want);
                (&mut f).take(want as u64).read_to_end(&mut b)?;
                // The file got shorter while we were reading it.
                if b.is_empty() { return Err(std::io::ErrorKind::UnexpectedEof.into()); }
                left -= b.len() as u64;
                let k = b.len() as u64;
                if tx.blocking_send(Ok(Bytes::from(b))).is_err() { break; }
                if let Some(h) = &hold { h.add(k); }
                if pace { let max = n.cfg.read().limit; std::thread::sleep(n.pace.after(k, max)); }
            }
            Ok(())
        };
        if let Err(e) = run() { let _ = tx.blocking_send(Err(e)); }
        n.streams.fetch_sub(1, Ordering::Relaxed);
    });
    tokio_stream::wrappers::ReceiverStream::new(rx)
}

async fn file(State(n): State<N>, Extension(c): Extension<Caller>, Query(a): Query<At>, m: Method, h: HeaderMap) -> Res {
    gate(&n, &c)?;
    if live::stopped(&n, &c) { return Err(err(403, "stopped")); }
    let (n2, c2) = (n.clone(), c.clone());
    let (ok, a_dl) = (still(&n, &c, &a.root, &a.path), a.dl);
    let (f, e, name, at) = blocking(move || {
        let (l, name) = locate(&n2, &c2, &a.root, &a.path)?;
        let e = l.stat()?;
        if e.dir { return Err(err(400, "is_folder")); }
        Ok((l.open()?, e, name, l.place()))
    }).await?;
    let (tag, place) = (etag(&e), at.first().cloned().unwrap_or_default());
    // A copy that is being continued must be of the same version of the file.
    if let Some(w) = h.get("x-fz-same").and_then(|v| v.to_str().ok()) { if w != tag { return Err(err(412, "changed")); } }
    let (mut start, mut len, mut st) = (0, e.size, StatusCode::OK);
    if let Some(r) = h.get(header::RANGE).and_then(|v| v.to_str().ok()) {
        match range(r, e.size) {
            Some((s, l)) => { start = s; len = l; st = StatusCode::PARTIAL_CONTENT; }
            None => return Ok((StatusCode::RANGE_NOT_SATISFIABLE, [(header::CONTENT_RANGE, format!("bytes */{}", e.size))]).into_response()),
        }
    }
    if start == 0 && c.kind != Kind::Owner && !h.contains_key("x-fz-job") { n.log(&c.name, "copy", &name, at); }
    let hold = if m == Method::HEAD { None } else { live::begin(&n, &c, &name, place, if h.contains_key("x-fz-job") || a_dl { "copy" } else { "view" }, e.size, start) };
    let pace = c.kind != Kind::Owner;
    let mut r = Response::builder().status(st).header(header::CONTENT_LENGTH, len).header(header::ACCEPT_RANGES, "bytes").header(header::ETAG, tag);
    if st == StatusCode::PARTIAL_CONTENT { r = r.header(header::CONTENT_RANGE, format!("bytes {}-{}/{}", start, start + len - 1, e.size)); }
    Ok(r.body(if m == Method::HEAD { Body::empty() } else { Body::from_stream(read_stream(n, f, start, len, ok, hold, pace)) }).unwrap())
}

/// Only harmless kinds open in the page. Everything else downloads.
pub fn file_headers(h: &mut HeaderMap, name: &str, dl: bool) {
    let mt = mime_guess::from_path(name).first_or_octet_stream();
    let t = mt.type_().as_str();
    let (ct, show) = match (t, mt.subtype().as_str()) {
        ("image", s) if !s.starts_with("svg") => (mt.essence_str().to_string(), true),
        ("video" | "audio", _) => (mt.essence_str().to_string(), true),
        ("application", "pdf") => ("application/pdf".into(), true),
        ("text", _) | ("application", "json" | "javascript" | "xml") => ("text/plain; charset=utf-8".into(), true),
        _ => ("application/octet-stream".into(), false),
    };
    h.insert(header::CONTENT_TYPE, HeaderValue::from_str(&ct).unwrap());
    h.insert(header::CONTENT_DISPOSITION, HeaderValue::from_str(&format!("{}; filename*=UTF-8''{}", if show && !dl { "inline" } else { "attachment" }, peers::enc(name))).unwrap());
    if ct != "application/pdf" { h.insert(header::CONTENT_SECURITY_POLICY, HeaderValue::from_static("sandbox; default-src 'none'; img-src 'self'; media-src 'self'; style-src 'unsafe-inline'")); }
}

struct Pipe(tokio::sync::mpsc::Sender<Result<Bytes, std::io::Error>>, Vec<u8>);
impl Write for Pipe {
    fn write(&mut self, b: &[u8]) -> std::io::Result<usize> { self.1.extend_from_slice(b); if self.1.len() >= BLOCK { self.flush()?; } Ok(b.len()) }
    fn flush(&mut self) -> std::io::Result<()> {
        if self.1.is_empty() { return Ok(()); }
        self.0.blocking_send(Ok(std::mem::take(&mut self.1).into())).map_err(|_| std::io::ErrorKind::BrokenPipe.into())
    }
}

/// Several files or whole folders as one zip, made on the fly for browsers.
async fn zip(State(n): State<N>, Extension(c): Extension<Caller>, Query(a): Query<At>) -> Res {
    gate(&n, &c)?;
    let items: Vec<String> = if a.items.is_empty() { vec![a.path.clone()] } else { serde_json::from_str(&a.items).map_err(|_| err(400, "bad_path"))? };
    let (m, d, r) = (n.clone(), c.clone(), a.root.clone());
    let locs = blocking(move || items.iter().map(|p| locate(&m, &d, &r, p).map(|l| (l.0, l.1, p.clone()))).collect::<Res<Vec<_>>>()).await?;
    n.log(&c.name, "copy", &few(locs.iter().map(|l| l.1.as_str())), locs.iter().flat_map(|l| l.0.place()).collect());
    if live::stopped(&n, &c) { return Err(err(403, "stopped")); }
    let hold = live::begin(&n, &c, &few(locs.iter().map(|l| l.1.as_str())), locs.first().and_then(|l| l.0.place().first().cloned()).unwrap_or_default(), "zip", 0, 0);
    let (tx, rx) = tokio::sync::mpsc::channel(4);
    n.streams.fetch_add(1, Ordering::Relaxed);
    tokio::task::spawn_blocking(move || {
        let rules = rules(&n, &c);
        let mut z = zip::ZipWriter::new_stream(Pipe(tx.clone(), vec![]));
        let mut bad: Option<std::io::Error> = None;
        for (loc, name, p) in &locs {
            let mut w = Watch::new(&n, still(&n, &c, &a.root, p));
            let _ = loc.walk(name, &rules, &mut |rel, l, e| {
                let mut one = || -> std::io::Result<()> {
                    w.check()?;
                    let o = zip::write::SimpleFileOptions::default().compression_method(zip::CompressionMethod::Stored).large_file(e.size >= u32::MAX as u64);
                    if e.dir { z.add_directory(rel, o)?; return Ok(()); }
                    // A file that is locked by another program is left out.
                    let Ok(mut f) = l.open() else { return Ok(()) };
                    z.start_file(rel, o)?;
                    let mut b = vec![0u8; BLOCK];
                    loop { let k = f.read(&mut b)?; if k == 0 { break; } z.write_all(&b[..k])?; w.check()?;
                        if let Some(h) = &hold { if h.stopped() { return Err(std::io::ErrorKind::PermissionDenied.into()); } h.add(k as u64); }
                        if c.kind != Kind::Owner { let max = n.cfg.read().limit; std::thread::sleep(n.pace.after(k as u64, max)); } }
                    Ok(())
                };
                match one() { Ok(()) => true, Err(e) => { bad = Some(e); false } }
            });
        }
        if bad.is_none() { bad = match z.finish() { Ok(mut p) => p.flush().err(), Err(e) => Some(e.into()) }; } else { std::mem::forget(z); }
        if let Some(e) = bad { let _ = tx.blocking_send(Err(e)); }
        n.streams.fetch_sub(1, Ordering::Relaxed);
    });
    Ok(Body::from_stream(tokio_stream::wrappers::ReceiverStream::new(rx)).into_response())
}

// ---------- changes, only when the owner allows them ----------

/// A device's own permission goes before the general one. A browser behind a device gets no more than both allow.
pub fn may_write(n: &N, c: &Caller) -> bool {
    if n.phone() { return false; }
    let g = n.cfg.read();
    let own = g.rights.iter().find(|r| c.kind == Kind::Peer && r.id == c.id).map(|r| r.write);
    if c.browser { g.allow_write && own != Some(false) } else { own.unwrap_or(g.allow_write) }
}

pub fn writable(n: &N, c: &Caller) -> Res<()> {
    gate(n, c)?;
    if !may_write(n, c) { return Err(err(403, "read_only")); }
    Ok(())
}

#[derive(Deserialize)]
struct Change { root: String, path: String, #[serde(default)] name: String }

fn disk(l: Loc) -> Res<(std::path::PathBuf, std::path::PathBuf)> { match l { Loc::Disk { base, full } => Ok((base, full)), _ => Err(err(403, "read_only")) } }

async fn mkdir(State(n): State<N>, Extension(c): Extension<Caller>, Json(a): Json<Change>) -> Res {
    writable(&n, &c)?;
    let who = c.name.clone();
    blocking(move || {
        let (_, dir) = disk(locate(&n, &c, &a.root, &a.path)?.0)?;
        let p = dir.join(fsx::clean_name(&a.name));
        if p.exists() { return Err(err(409, "exists")); }
        std::fs::create_dir(&p)?;
        n.note(&who, "mkdir", &a.name);
        Ok(())
    }).await?;
    Ok(Json(json!({"ok": true})).into_response())
}

async fn rename(State(n): State<N>, Extension(c): Extension<Caller>, Json(a): Json<Change>) -> Res {
    writable(&n, &c)?;
    let who = c.name.clone();
    blocking(move || {
        let (base, p) = disk(locate(&n, &c, &a.root, &a.path)?.0)?;
        if base == p || rules(&n, &c).holds_hidden(&p) { return Err(err(403, "denied")); }
        let to = p.with_file_name(fsx::clean_name(&a.name));
        // On Windows a.txt and A.txt are the same file, and changing only the case is fine.
        let same = to.to_string_lossy().to_lowercase() == p.to_string_lossy().to_lowercase();
        if to.exists() && !same { return Err(err(409, "exists")); }
        std::fs::rename(&p, &to)?;
        n.note(&who, "rename", &format!("{} → {}", p.file_name().unwrap_or_default().to_string_lossy(), a.name));
        Ok(())
    }).await?;
    Ok(Json(json!({"ok": true})).into_response())
}

async fn delete(State(n): State<N>, Extension(c): Extension<Caller>, Json(a): Json<Change>) -> Res {
    writable(&n, &c)?;
    let who = c.name.clone();
    blocking(move || {
        let (base, p) = disk(locate(&n, &c, &a.root, &a.path)?.0)?;
        if base == p || rules(&n, &c).holds_hidden(&p) { return Err(err(403, "denied")); }
        #[cfg(not(target_os = "android"))]
        // To the recycle bin, so a mistake can be undone.
        trash::delete(&p).map_err(|e| Fail(StatusCode::INTERNAL_SERVER_ERROR, "io", json!(e.to_string())))?;
        n.note(&who, "delete", &p.file_name().unwrap_or_default().to_string_lossy());
        Ok(())
    }).await?;
    Ok(Json(json!({"ok": true})).into_response())
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn ranges() {
        assert_eq!(range("bytes=0-", 10), Some((0, 10)));
        assert_eq!(range("bytes=3-5", 10), Some((3, 3)));
        assert_eq!(range("bytes=3-500", 10), Some((3, 7)));
        assert_eq!(range("bytes=-4", 10), Some((6, 4)));
        assert_eq!(range("bytes=10-", 10), None);
        assert_eq!(range("bytes=0-", 0), None);
        assert_eq!(range("bytes=6-3", 10), None);
        assert_eq!(range("junk", 10), None);
    }
    #[test]
    fn risky_files_only_download() {
        for (n, inline, ct) in [("a.html", true, "text/plain"), ("a.svg", false, "application/octet"), ("a.jpg", true, "image/jpeg"), ("a.exe", false, "application/octet"), ("ছবি.png", true, "image/png")] {
            let mut h = HeaderMap::new();
            file_headers(&mut h, n, false);
            assert_eq!(h["content-disposition"].to_str().unwrap().starts_with("inline"), inline, "{n}");
            assert!(h["content-type"].to_str().unwrap().starts_with(ct), "{n}");
        }
    }
}
