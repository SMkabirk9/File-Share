//! Other devices: what we know about them and how we talk to them.
use crate::{config::*, Node, N};
use axum::http::Method;
use percent_encoding::{utf8_percent_encode, NON_ALPHANUMERIC};
use serde::{Deserialize, Serialize};
use serde_json::json;
use std::{net::SocketAddr, sync::{atomic::Ordering, Arc}, time::{Duration, Instant}};

#[derive(Clone, Debug, Serialize, Deserialize, Default)]
pub struct Hello {
    pub id: String,
    pub name: String,
    pub os: String,
    pub mode: Mode,
    /// A password is needed before anything is listed.
    pub locked: bool,
    pub write: bool,
    pub receive: Receive,
    pub printers: usize,
    pub version: String,
    pub web: bool,
}

#[derive(Clone)]
pub struct Peer { pub hello: Hello, pub addr: SocketAddr, pub rev: u64, pub seen: Instant, pub manual: bool }

pub fn enc(s: &str) -> String { utf8_percent_encode(s, NON_ALPHANUMERIC).to_string() }

pub fn client(n: &Node, id: &str) -> anyhow::Result<reqwest::Client> {
    if let Some(c) = n.clients.lock().get(id) { return Ok(c.clone()); }
    let c = build(n.ident.client(Some(id.into()), None)?)?;
    n.clients.lock().insert(id.into(), c.clone());
    Ok(c)
}

fn build(tls: rustls::ClientConfig) -> anyhow::Result<reqwest::Client> {
    Ok(reqwest::Client::builder().use_preconfigured_tls(tls).no_proxy().http1_only().tcp_nodelay(true)
        .connect_timeout(Duration::from_secs(4)).read_timeout(Duration::from_secs(45)).pool_idle_timeout(Duration::from_secs(20)).build()?)
}

/// A request to another device that carries who we are.
pub fn request(n: &Node, id: &str, m: Method, sub: &str) -> anyhow::Result<reqwest::RequestBuilder> {
    let addr = n.peers.read().get(id).map(|p| p.addr).ok_or_else(|| anyhow::anyhow!("offline"))?;
    let c = n.cfg.read();
    let mut r = client(n, id)?.request(m, format!("https://{addr}/v1/{sub}")).header("x-fz-name", enc(&c.name));
    if let Some(t) = c.peer_tokens.get(id) { r = r.header("x-fz-token", t); }
    Ok(r)
}

pub async fn hello(n: &N, id: &str, addr: SocketAddr) -> anyhow::Result<Hello> {
    let (name, token) = { let c = n.cfg.read(); (enc(&c.name), c.peer_tokens.get(id).cloned()) };
    let mut r = client(n, id)?.get(format!("https://{addr}/v1/hello")).timeout(Duration::from_secs(6)).header("x-fz-name", name);
    if let Some(t) = token { r = r.header("x-fz-token", t); }
    let h: Hello = r.send().await?.error_for_status()?.json().await?;
    anyhow::ensure!(h.id == id, "device identity changed");
    Ok(h)
}

/// Meet a device known only by its address.
pub async fn meet(n: &N, addr: SocketAddr, wait: Duration) -> anyhow::Result<String> {
    let seen = Arc::new(parking_lot::Mutex::new(String::new()));
    let c = reqwest::Client::builder().use_preconfigured_tls(n.ident.client(None, Some(seen.clone()))?).no_proxy().http1_only()
        .connect_timeout(wait).timeout(Duration::from_secs(6)).build()?;
    let name = enc(&n.cfg.read().name);
    let h: Hello = c.get(format!("https://{addr}/v1/hello")).header("x-fz-name", name).send().await?.error_for_status()?.json().await?;
    let id = seen.lock().clone();
    anyhow::ensure!(h.id == id && id != n.ident.id, "not a Filezy device");
    refresh(n, id.clone(), addr, 0, true).await;
    Ok(id)
}

/// Ask a device about itself and put it on the list. Only verified devices get there.
pub async fn refresh(n: &N, id: String, addr: SocketAddr, rev: u64, manual: bool) -> bool {
    if id == n.ident.id { return false; }
    match hello(n, &id, addr).await {
        Ok(h) => {
            let mut p = n.peers.write();
            let manual = manual || p.get(&id).map(|o| o.manual).unwrap_or(false);
            p.insert(id, Peer { hello: h, addr, rev, seen: Instant::now(), manual });
            drop(p);
            n.emit(json!({"t":"peers"}));
            true
        }
        Err(_) => false,
    }
}

pub fn my_hello(n: &Node, authed: bool) -> Hello {
    let c = n.cfg.read();
    Hello {
        id: n.ident.id.clone(), name: c.name.clone(), os: crate::platform::os().into(),
        mode: if !c.sharing { Mode::Unset } else if n.phone() { Mode::Limited } else { c.mode }, locked: c.sharing && !n.phone() && c.mode == Mode::Password && !authed,
        write: c.sharing && c.allow_write && !n.phone(), receive: c.receive, printers: if n.phone() { 0 } else { c.printers.len() },
        version: crate::VERSION.into(), web: c.allow_browser,
    }
}

pub fn ports(n: &Node) -> (u16, u16) { (n.port.load(Ordering::Relaxed) as u16, n.web_port.load(Ordering::Relaxed) as u16) }
