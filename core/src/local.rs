//! The owner's own controls. Reachable only from this machine, with the window's key.
use crate::{api, config::*, discovery, jobs, offers, peers, platform, print, server::{err, Res}, N};
use axum::{extract::{Path as P, State}, response::{sse::{Event, KeepAlive, Sse}, IntoResponse}, routing::{get, post}, Json, Router};
use futures::StreamExt;
use serde::Deserialize;
use serde_json::{json, Value};
use std::{path::Path, time::Duration};

pub fn router(n: N) -> Router {
    Router::new()
        .route("/local/state", get(state))
        .route("/local/events", get(events))
        .route("/local/settings", post(settings))
        .route("/local/share", post(share).put(audience).delete(unshare))
        .route("/local/pin", post(pin))
        .route("/local/live", get(|State(n): State<N>| async move { Json(crate::live::view(&n)) }).post(stop))
        .route("/local/right", post(right))
        .route("/local/usb", post(usb))
        .route("/local/people", post(people))
        .route("/local/printers", get(|| async { Json(tokio::task::spawn_blocking(print::installed).await.unwrap_or_default()) }))
        .route("/local/printer", get(|n: State<N>| own_printer(n, false)).post(|n: State<N>| own_printer(n, true)))
        .route("/local/prints", get(|State(n): State<N>| async move { let mut v: Vec<_> = n.prints.lock().values().cloned().collect(); v.sort_by_key(|j| std::cmp::Reverse(j.at)); Json(v) }))
        .route("/local/jobs", get(|State(n): State<N>| async move { Json(jobs::list(&n)) }))
        .route("/local/jobs/clear", post(|State(n): State<N>| async move { jobs::clear_done(&n); Json(json!({"ok": true})) }))
        .route("/local/jobs/{id}/{what}", post(|State(n): State<N>, P((id, what)): P<(String, String)>| async move { jobs::act(&n, &id, &what)?; Res::Ok(Json(json!({"ok": true}))) }))
        .route("/local/fetch", post(fetch))
        .route("/local/send", post(send))
        .route("/local/text", post(text))
        .route("/local/offers", get(|State(n): State<N>| async move { let mut v: Vec<_> = n.offers.lock().values().map(offers::view).collect(); v.sort_by_key(|o| std::cmp::Reverse(o["at"].as_u64())); Json(v) }))
        .route("/local/offers/{id}/{what}", post(offer))
        .route("/local/add", post(add))
        .route("/local/scan", post(|State(n): State<N>| async move { let k = discovery::sweep(&n).await; Json(json!({"found": k})) }))
        .route("/local/log", get(|State(n): State<N>| async move { Json(n.log.lock().clone()) }).delete(forget))
        .route("/local/there", post(there))
        .route("/local/trash", post(bin))
        .route("/local/clip", post(clip))
        .route("/local/clip", get(pasted))
        .route("/local/qr", get(qr))
        .route("/local/open", post(open))
        .route("/local/pick", post(pick))
        .route("/local/check", get(check))
        .with_state(n)
}

fn ok() -> Res { Ok(Json(json!({"ok": true})).into_response()) }

async fn state(State(n): State<N>) -> Json<Value> {
    let c = n.cfg.read().clone();
    let drives: Vec<_> = platform::drives().into_iter().map(|d| json!({"path": d.path, "name": d.name, "serial": d.serial, "usb": d.usb, "size": d.size, "free": d.free, "shared": c.usb_shared.contains(&d.serial)})).collect();
    let (port, web) = peers::ports(&n);
    Json(json!({"name": c.name, "lang": c.lang, "theme": c.theme, "mode": c.mode, "sharing": c.sharing, "pins": c.pins, "rights": c.rights, "limit": c.limit, "updates": c.updates, "newer": *n.newer.lock(), "has_password": !c.pw_hash.is_empty(), "shares": c.shares, "allow_write": c.allow_write,
        "show_hidden": c.show_hidden, "allow_browser": c.allow_browser, "receive": c.receive, "trusted": c.trusted, "blocked": c.blocked, "printers": c.printers,
        "download_dir": n.download_dir().display().to_string(), "autostart": c.autostart, "sessions": c.sessions.iter().filter(|s| s.until > now()).map(|s| s.who.clone()).collect::<Vec<_>>(),
        "drives": drives, "phone": n.phone(), "ips": discovery::my_ips(), "port": port, "web_port": web, "url": n.web_url(), "manual": c.manual_peers, "dropped": std::mem::take(&mut *n.dropped.lock())}))
}

async fn events(State(n): State<N>) -> impl IntoResponse {
    struct Open(N);
    impl Drop for Open { fn drop(&mut self) { self.0.windows.fetch_sub(1, std::sync::atomic::Ordering::Relaxed); } }
    let s = tokio_stream::wrappers::BroadcastStream::new(n.events.subscribe());
    n.windows.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
    let open = Open(n);
    // After a gap the window simply reloads everything.
    Sse::new(s.map(move |e| { let _ = &open; Event::default().json_data(e.unwrap_or_else(|_| json!({"t":"all"}))) })).keep_alive(KeepAlive::new().interval(Duration::from_secs(15)))
}

#[derive(Deserialize, Default)]
#[serde(default)]
struct Set { name: Option<String>, lang: Option<String>, theme: Option<String>, mode: Option<Mode>, sharing: Option<bool>, limit: Option<u64>, updates: Option<bool>, password: Option<String>, allow_write: Option<bool>, show_hidden: Option<bool>, allow_browser: Option<bool>, receive: Option<Receive>, printers: Option<Vec<String>>, download_dir: Option<String>, autostart: Option<bool> }

async fn settings(State(n): State<N>, Json(s): Json<Set>) -> Res {
    if let Some(d) = &s.download_dir {
        if !d.is_empty() && (!Path::new(d).is_absolute() || std::fs::create_dir_all(d).is_err()) { return Err(err(400, "bad_folder")); }
    }
    let hash = match &s.password {
        Some(p) if p.chars().count() < 4 => return Err(err(400, "short")),
        Some(p) => { let p = p.clone(); Some(tokio::task::spawn_blocking(move || api::hash_password(&p)).await.map_err(|_| err(500, "io"))?) }
        None => None,
    };
    if s.mode == Some(Mode::Password) && hash.is_none() && n.cfg.read().pw_hash.is_empty() { return Err(err(400, "need_password")); }
    n.update(|c| {
        if let Some(v) = s.name { let v: String = v.trim().chars().filter(|c| !c.is_control()).take(40).collect(); if !v.is_empty() { c.name = v; } }
        if let Some(v) = s.lang { c.lang = v; }
        if let Some(v) = s.theme { c.theme = v; }
        if let Some(v) = s.mode { c.mode = v; }
        if let Some(v) = s.sharing { c.sharing = v; }
        if let Some(v) = s.limit { c.limit = if v == 0 { 0 } else { v.max(100_000) }; }
        if let Some(v) = s.updates { c.updates = v; }
        // A new password signs everybody out.
        if let Some(v) = hash { c.pw_hash = v; c.sessions.clear(); }
        if let Some(v) = s.allow_write { c.allow_write = v; }
        if let Some(v) = s.show_hidden { c.show_hidden = v; }
        if let Some(v) = s.allow_browser { c.allow_browser = v; }
        if let Some(v) = s.receive { c.receive = v; }
        if let Some(v) = s.printers { c.printers = v; }
        if let Some(v) = s.download_dir { c.download_dir = v; }
        if let Some(v) = s.autostart { c.autostart = v; }
    });
    if let (Some(v), Some(x)) = (s.autostart, &n.native) { x.autostart(v); }
    ok()
}

#[derive(Deserialize)]
struct NewShare { #[serde(default)] items: Vec<String>, #[serde(default)] back: Vec<Share>, #[serde(default)] ids: Vec<String>, only: Option<Vec<Known>>, until: Option<u64> }

async fn share(State(n): State<N>, Json(a): Json<NewShare>) -> Res {
    let mut add = vec![];
    let only = a.only.clone().unwrap_or_default();
    for p in a.items {
        let (name, dir) = match (&n.ext, p.contains("://")) {
            (Some(x), true) => { let e = x.stat(&p, "")?; (e.name, e.dir) }
            _ => {
                let m = std::fs::metadata(&p)?;
                let nm = Path::new(&p).file_name().map(|s| s.to_string_lossy().into_owned()).unwrap_or_else(|| p.trim_end_matches(['\\', '/']).to_string());
                (nm, m.is_dir())
            }
        };
        add.push(Share { id: rand_id(6), path: p, name, dir, only: only.clone(), until: a.until.unwrap_or(0) });
    }
    if !add.is_empty() { n.log(&names(&only), "share", &api::few(add.iter().map(|s| s.name.as_str())), add.iter().filter(|s| !s.path.contains("://")).map(|s| s.path.clone()).collect()); }
    // "back" undoes a removal with the same names and addresses as before.
    add.extend(a.back);
    n.update(|c| for s in add {
        match c.shares.iter_mut().find(|x| x.path == s.path) {
            // Shared once more with a new choice: the new choice counts.
            Some(x) => { if a.only.is_some() { x.only = s.only; } if let Some(t) = a.until { x.until = t; } }
            None => c.shares.push(s),
        }
    });
    ok()
}
fn names(v: &[Known]) -> String { v.iter().map(|k| k.name.as_str()).collect::<Vec<_>>().join(", ") }

/// Who may see these from now on.
async fn audience(State(n): State<N>, Json(a): Json<NewShare>) -> Res {
    let only = a.only.ok_or(err(400, "bad_path"))?;
    let until = a.until;
    let ids: std::collections::HashSet<_> = a.ids.into_iter().collect();
    let v: Vec<Share> = n.update(|c| c.shares.iter_mut().filter(|s| ids.contains(&s.id)).map(|s| { s.only = only.clone(); if let Some(t) = until { s.until = t; } s.clone() }).collect());
    if !v.is_empty() { n.log(&names(&only), "audience", &api::few(v.iter().map(|s| s.name.as_str())), v.iter().filter(|s| !s.path.contains("://")).map(|s| s.path.clone()).collect()); }
    ok()
}

#[derive(Deserialize)]
struct Taker { from: String, who: String }
async fn stop(State(n): State<N>, Json(a): Json<Taker>) -> Res { crate::live::stop(&n, &a.from, &a.who); ok() }

#[derive(Deserialize)]
struct NewRight { id: String, name: String, write: Option<bool> }
async fn right(State(n): State<N>, Json(a): Json<NewRight>) -> Res {
    n.update(|c| { c.rights.retain(|r| r.id != a.id); if let Some(write) = a.write { c.rights.push(Right { id: a.id, name: a.name, write }); } });
    ok()
}

#[derive(Deserialize)]
struct NewPin { pin: Pin, on: bool }
async fn pin(State(n): State<N>, Json(a): Json<NewPin>) -> Res {
    n.update(|c| {
        let same = |x: &Pin| x.peer == a.pin.peer && x.root == a.pin.root && x.path == a.pin.path;
        if !a.on { c.pins.retain(|x| !same(x)); } else if !c.pins.iter().any(same) { c.pins.push(a.pin); }
    });
    ok()
}

/// Only the sharing ends. The files stay where they are.
async fn unshare(State(n): State<N>, Json(a): Json<NewShare>) -> Res {
    let ids: std::collections::HashSet<_> = a.ids.into_iter().collect();
    let gone: Vec<Share> = n.update(|c| { let (out, keep) = std::mem::take(&mut c.shares).into_iter().partition(|s| ids.contains(&s.id)); c.shares = keep; out });
    if !gone.is_empty() { n.log("", "unshare", &api::few(gone.iter().map(|s| s.name.as_str())), gone.iter().filter(|s| !s.path.contains("://")).map(|s| s.path.clone()).collect()); }
    Ok(Json(gone).into_response())
}

#[derive(Deserialize, Default)]
struct Ids { #[serde(default)] ids: Vec<String> }
/// Takes lines out of the history, or all of them. Never touches a file.
async fn forget(State(n): State<N>, Json(a): Json<Ids>) -> Res {
    { let mut l = n.log.lock(); if a.ids.is_empty() { l.clear() } else { let ids: std::collections::HashSet<_> = a.ids.into_iter().collect(); l.retain(|r| !ids.contains(&r.id)); } }
    n.log_new.store(true, std::sync::atomic::Ordering::Relaxed);
    n.save_log();
    n.emit(json!({"t":"log"}));
    ok()
}

#[derive(Deserialize)]
struct Paths { paths: Vec<String> }
/// Which of these still exist.
async fn there(State(n): State<N>, Json(a): Json<Paths>) -> Res {
    let v = tokio::task::spawn_blocking(move || a.paths.iter().map(|p| match (&n.ext, p.contains("://")) { (Some(x), true) => x.stat(p, "").is_ok(), _ => Path::new(p).exists() }).collect::<Vec<_>>()).await.map_err(|_| err(500, "io"))?;
    Ok(Json(v).into_response())
}

/// Deletes files that the history names: to the recycle bin on a PC, for good on a phone, which has none.
async fn bin(State(n): State<N>, Json(a): Json<Paths>) -> Res {
    {
        let l = n.log.lock();
        let known: std::collections::HashSet<&str> = l.iter().flat_map(|r| r.files.iter().map(String::as_str)).collect();
        if !a.paths.iter().all(|p| known.contains(p.as_str())) { return Err(err(403, "denied")); }
    }
    let (m, paths) = (n.clone(), a.paths.clone());
    let done = tokio::task::spawn_blocking(move || {
        let mut v = vec![];
        for p in &paths {
            let f = Path::new(p);
            // A drive or the personal folder itself is never thrown away.
            if f.parent().is_none() || platform::home().is_some_and(|h| h.starts_with(f)) { continue; }
            #[cfg(not(target_os = "android"))]
            let ok = trash::delete(f).is_ok();
            #[cfg(target_os = "android")]
            let ok = if f.is_dir() { std::fs::remove_dir_all(f) } else { std::fs::remove_file(f) }.is_ok();
            if ok { v.push(p.clone()); }
        }
        if m.cfg.read().shares.iter().any(|s| v.contains(&s.path)) { m.update(|c| c.shares.retain(|s| !v.contains(&s.path))); }
        v
    }).await.map_err(|_| err(500, "io"))?;
    if !done.is_empty() { n.note("", "binned", &api::few(done.iter().map(|p| p.rsplit(['/', '\\']).next().unwrap_or(p)))); }
    if done.is_empty() { return Err(err(500, "cannot_delete")); }
    Ok(Json(json!({"done": done.len(), "left": a.paths.len() - done.len()})).into_response())
}

#[derive(Deserialize)]
struct ToClip { peer: String, parts: Vec<crate::clip::Part> }
async fn clip(State(n): State<N>, Json(a): Json<ToClip>) -> Res {
    let x = n.native.clone().ok_or(err(501, "no_clip"))?;
    let c = crate::clip::make(&n, &a.peer, a.parts).await.map_err(|c| err(502, c))?;
    let k = c.items.iter().filter(|i| !i.dir).count();
    // Windows gives a pasted path 259 characters. Longer ones go the normal way.
    if c.items.iter().any(|i| i.rel.encode_utf16().count() > 259) || c.items.len() > 50_000 { return Err(err(501, "no_clip")); }
    if !tokio::task::spawn_blocking(move || x.copy(std::sync::Arc::new(c))).await.unwrap_or(false) { return Err(err(501, "no_clip")); }
    Ok(Json(json!({"files": k})).into_response())
}
async fn pasted(State(n): State<N>) -> Res {
    let v = match n.native.clone() { Some(x) => tokio::task::spawn_blocking(move || x.copied()).await.unwrap_or_default(), None => vec![] };
    Ok(Json(v).into_response())
}

#[derive(Deserialize)]
struct Usb { serial: String, on: bool, #[serde(default)] forget: bool }
async fn usb(State(n): State<N>, Json(a): Json<Usb>) -> Res {
    n.update(|c| {
        c.usb_shared.retain(|s| *s != a.serial);
        c.usb_ignored.retain(|s| *s != a.serial);
        if a.on { c.usb_shared.push(a.serial); } else if a.forget { c.usb_ignored.push(a.serial); }
    });
    ok()
}

#[derive(Deserialize)]
struct Person { id: String, #[serde(default)] name: String, what: String }
async fn people(State(n): State<N>, Json(a): Json<Person>) -> Res {
    let k = Known { id: a.id.clone(), name: a.name };
    n.update(|c| match a.what.as_str() {
        "trust" => { c.trusted.retain(|x| x.id != k.id); c.trusted.push(k); }
        "untrust" => c.trusted.retain(|x| x.id != k.id),
        "block" => { c.trusted.retain(|x| x.id != k.id); c.blocked.retain(|x| x.id != k.id); c.blocked.push(k); }
        "unblock" => c.blocked.retain(|x| x.id != k.id),
        "signout" => c.sessions.clear(),
        "forget" => { c.peer_tokens.remove(&k.id); }
        _ => {}
    });
    ok()
}

/// What may be opened in the PC's own program without copying it first: documents, pictures and media, nothing that runs.
const OPENS: &[&str] = &["pdf", "doc", "docx", "odt", "rtf", "xls", "xlsx", "ods", "csv", "ppt", "pptx", "odp", "pps", "ppsx", "txt", "log", "md", "epub", "xps", "jpg", "jpeg", "png", "gif", "webp", "bmp", "tif", "tiff", "heic", "heif", "avif", "psd", "ai", "eps", "raw", "cr2", "nef", "dng",
    "mp4", "m4v", "webm", "mov", "mkv", "avi", "3gp", "wmv", "flv", "mpg", "mpeg", "ts", "vob", "mp3", "m4a", "aac", "wav", "ogg", "opus", "flac", "wma", "amr", "mid", "zip", "rar", "7z", "dwg", "dxf", "pub", "vsdx", "srt", "json", "xml"];

#[derive(Deserialize)]
struct Fetch { peer: String, root: String, items: Vec<String>, names: Vec<String>, #[serde(default)] dest: String, #[serde(default)] open: bool }
async fn fetch(State(n): State<N>, Json(a): Json<Fetch>) -> Res {
    let dest = if a.open {
        // Programs are never started straight from another device.
        let e = a.names.first().and_then(|s| Path::new(s).extension()).map(|e| e.to_string_lossy().to_lowercase()).unwrap_or_default();
        if a.items.len() != 1 || !OPENS.contains(&e.as_str()) { return Err(err(415, "no_open")); }
        Some(n.dir.join("open").join(rand_id(6)))
    } else if a.dest.is_empty() { None } else { Some(a.dest.into()) };
    let id = jobs::fetch(&n, &a.peer, &a.root, a.items, a.names, dest, a.open)?;
    Ok(Json(json!({"id": id})).into_response())
}
#[derive(Deserialize)]
struct Send { peer: String, items: Vec<String>, #[serde(default)] root: String, #[serde(default)] path: String }
async fn send(State(n): State<N>, Json(a): Json<Send>) -> Res {
    let id = jobs::send(&n, &a.peer, a.items, a.root, a.path)?;
    Ok(Json(json!({"id": id})).into_response())
}
#[derive(Deserialize)]
struct Text { peer: String, text: String }
async fn text(State(n): State<N>, Json(a): Json<Text>) -> Res {
    let r = peers::request(&n, &a.peer, axum::http::Method::POST, "offer")?.json(&json!({"text": a.text})).send().await.map_err(anyhow::Error::from)?;
    if !r.status().is_success() { return Err(err(403, "receive_off")); }
    ok()
}

async fn offer(State(n): State<N>, P((id, what)): P<(String, String)>) -> Res {
    match what.as_str() {
        "accept" => offers::decide(&n, &id, true)?,
        "always" => {
            let who = n.offers.lock().get(&id).map(|o| Known { id: o.from.clone(), name: o.from_name.clone() });
            if let Some(k) = who { n.update(|c| { c.trusted.retain(|x| x.id != k.id); c.trusted.push(k); }); }
            offers::decide(&n, &id, true)?
        }
        "decline" => offers::decide(&n, &id, false)?,
        _ => { if let Some(o) = n.offers.lock().remove(&id) { offers::clear(&o); } n.emit(json!({"t":"offers"})); }
    }
    ok()
}

#[derive(Deserialize)]
struct Addr { addr: String, #[serde(default)] remove: bool }
async fn add(State(n): State<N>, Json(a): Json<Addr>) -> Res {
    if a.remove { n.update(|c| c.manual_peers.retain(|x| *x != a.addr)); return ok(); }
    let ad = discovery::parse_addr(&a.addr).ok_or(err(400, "bad_address"))?;
    let id = peers::meet(&n, ad, Duration::from_secs(4)).await.map_err(|_| err(404, "nobody"))?;
    n.update(|c| { let s = ad.to_string(); if !c.manual_peers.contains(&s) { c.manual_peers.push(s); } });
    Ok(Json(json!({"id": id})).into_response())
}

async fn qr(State(n): State<N>) -> Res {
    let u = n.web_url().ok_or(err(503, "offline"))?;
    let s = qrcode::QrCode::new(u.as_bytes()).map_err(|_| err(500, "io"))?.render::<qrcode::render::svg::Color>().min_dimensions(240, 240).quiet_zone(true).build();
    Ok(([("content-type", "image/svg+xml")], s).into_response())
}

#[derive(Deserialize)]
struct Open { #[serde(default)] path: String }
async fn open(State(n): State<N>, Json(a): Json<Open>) -> Res {
    if a.path == "private" {
        // Windows asks the person for permission before this runs.
        let _ = tokio::task::spawn_blocking(platform::make_private).await;
        return ok();
    }
    let p = if a.path.is_empty() { n.download_dir() } else { a.path.into() };
    if a_dir(&p) { let _ = std::fs::create_dir_all(&p); }
    if !n.native.as_ref().map(|x| x.open(&p.display().to_string())).unwrap_or(false) { platform::reveal(&p, p.is_file()); }
    ok()
}
fn a_dir(p: &Path) -> bool { !p.exists() && p.extension().is_none() }

/// Answers "why do I not see the other PC?".
async fn check(State(n): State<N>) -> Json<Value> {
    let prof = tokio::task::spawn_blocking(platform::network_profile).await.unwrap_or_default();
    Json(json!({"profile": prof, "ips": discovery::my_ips(), "peers": n.peers.read().len(), "url": n.web_url()}))
}


async fn own_printer(State(n): State<N>, add: bool) -> Json<Value> {
    let v = match n.native.clone() { Some(x) => tokio::task::spawn_blocking(move || x.printer(add)).await.unwrap_or(None), None => None };
    Json(json!({"can": v.is_some(), "on": v.unwrap_or(false)}))
}

#[derive(Deserialize)]
struct Pick { kind: String }
async fn pick(State(n): State<N>, Json(a): Json<Pick>) -> Res {
    let x = n.native.clone().ok_or(err(501, "no_dialog"))?;
    let v = tokio::task::spawn_blocking(move || x.pick(&a.kind)).await.map_err(|_| err(500, "io"))?;
    let v: Vec<_> = v.into_iter().map(|p| {
        let e = match (&n.ext, p.contains("://")) {
            (Some(x), true) => x.stat(&p, "").ok().map(|e| (e.name, e.size)),
            _ => std::fs::metadata(&p).ok().map(|m| (Path::new(&p).file_name().map(|s| s.to_string_lossy().into_owned()).unwrap_or(p.clone()), m.len())),
        };
        let (name, size) = e.unwrap_or((p.clone(), 0));
        json!({"path": p, "name": name, "size": size})
    }).collect();
    Ok(Json(v).into_response())
}
