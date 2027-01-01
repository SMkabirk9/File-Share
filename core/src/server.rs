//! Three doors: an encrypted one for Filezy devices, a plain one for phone browsers,
//! and a private one, only on this machine, for the owner's own window.
use crate::{api, config::rand_id, jobs, local, peers, Guest, Node, N};
use axum::{body::Body, extract::{ConnectInfo, Path, Query, Request, State}, http::{header, HeaderMap, HeaderValue, Method, StatusCode}, middleware::{self, Next}, response::{IntoResponse, Response}, routing::{any, get, post}, Extension, Json, Router};
use hyper_util::{rt::{TokioExecutor, TokioIo, TokioTimer}, service::TowerToHyperService};
use include_dir::{include_dir, Dir};
use serde_json::{json, Value};
use std::{net::{IpAddr, SocketAddr}, sync::atomic::Ordering, time::{Duration, Instant}};
use tokio::net::TcpListener;
use tower::ServiceExt;

static UI: Dir = include_dir!("$CARGO_MANIFEST_DIR/../ui/dist");

#[derive(Clone, Debug, PartialEq)]
pub enum Kind { Owner, Peer, Browser }

/// Who is asking. For a device the id is proven by its certificate.
#[derive(Clone, Debug)]
pub struct Caller { pub kind: Kind, pub id: String, pub name: String, pub ip: String, pub browser: bool, pub token: Option<String> }

pub struct Fail(pub StatusCode, pub &'static str, pub Value);
pub type Res<T = Response> = Result<T, Fail>;
pub fn err(s: u16, code: &'static str) -> Fail { Fail(StatusCode::from_u16(s).unwrap(), code, Value::Null) }
impl IntoResponse for Fail {
    fn into_response(self) -> Response { (self.0, Json(json!({"error": self.1, "info": self.2}))).into_response() }
}
impl From<std::io::Error> for Fail {
    fn from(e: std::io::Error) -> Self {
        match e.kind() { std::io::ErrorKind::NotFound => err(404, "not_found"), std::io::ErrorKind::PermissionDenied => err(403, "denied"), _ => Fail(StatusCode::INTERNAL_SERVER_ERROR, "io", json!(e.to_string())) }
    }
}
impl From<anyhow::Error> for Fail {
    fn from(e: anyhow::Error) -> Self {
        if let Some(i) = e.downcast_ref::<std::io::Error>() { return std::io::Error::new(i.kind(), i.to_string()).into(); }
        if e.to_string() == "bad path" { return err(400, "bad_path"); }
        if e.to_string() == "offline" { return err(503, "offline"); }
        Fail(StatusCode::BAD_GATEWAY, "failed", json!(format!("{e:#}")))
    }
}

async fn bind(ip: [u8; 4], want: u16, tries: u16) -> anyhow::Result<TcpListener> {
    let mut last = None;
    for p in 0..tries.max(1) {
        match TcpListener::bind(SocketAddr::from((ip, if want == 0 { 0 } else { want + p * 10 }))).await { Ok(l) => return Ok(l), Err(e) => last = Some(e) }
    }
    Err(last.unwrap().into())
}

pub async fn listen(n: N, port: u16, web: u16) -> anyhow::Result<()> {
    let tls = bind([0, 0, 0, 0], port, 5).await?;
    let webl = bind([0, 0, 0, 0], web, 5).await?;
    let own = bind([127, 0, 0, 1], 0, 1).await?;
    n.port.store(tls.local_addr()?.port() as u64, Ordering::Relaxed);
    n.web_port.store(webl.local_addr()?.port() as u64, Ordering::Relaxed);
    n.owner_port.store(own.local_addr()?.port() as u64, Ordering::Relaxed);

    let acceptor = tokio_rustls::TlsAcceptor::from(n.ident.server()?);
    let router = api::router(n.clone());
    tokio::spawn(accept(tls, move |s, addr| {
        let (acceptor, router) = (acceptor.clone(), router.clone());
        async move {
            let Ok(Ok(t)) = tokio::time::timeout(Duration::from_secs(8), acceptor.accept(s)).await else { return };
            let Some(id) = t.get_ref().1.peer_certificates().and_then(|c| c.first()).map(|c| crate::tls::fingerprint(c)) else { return };
            serve(t, router.layer(Extension(PeerId(id))).layer(Extension(ConnectInfo(addr)))).await;
        }
    }));
    for (l, owner) in [(webl, false), (own, true)] {
        let app = app(n.clone(), owner);
        tokio::spawn(accept(l, move |s, addr| { let app = app.clone(); async move { serve(s, app.layer(Extension(ConnectInfo(addr)))).await } }));
    }
    Ok(())
}

async fn accept<F, Fut>(l: TcpListener, f: F) where F: Fn(tokio::net::TcpStream, SocketAddr) -> Fut + Send + 'static, Fut: std::future::Future<Output = ()> + Send + 'static {
    let limit = std::sync::Arc::new(tokio::sync::Semaphore::new(1024));
    loop {
        let permit = limit.clone().acquire_owned().await.unwrap();
        match l.accept().await {
            Ok((s, a)) => { let _ = s.set_nodelay(true); let fut = f(s, a); tokio::spawn(async move { fut.await; drop(permit); }); }
            Err(_) => tokio::time::sleep(Duration::from_millis(100)).await,
        }
    }
}

async fn serve<S: tokio::io::AsyncRead + tokio::io::AsyncWrite + Unpin + Send + 'static>(s: S, app: Router) {
    let mut b = hyper_util::server::conn::auto::Builder::new(TokioExecutor::new()).http1_only();
    b.http1().timer(TokioTimer::new()).header_read_timeout(Duration::from_secs(60)).max_buf_size(1 << 20);
    let _ = b.serve_connection(TokioIo::new(s), TowerToHyperService::new(app)).await;
}

#[derive(Clone)]
pub struct PeerId(pub String);

// ---------- the app served to the owner's window and to phone browsers ----------

#[derive(Clone)]
struct App { n: N, owner: bool }

fn app(n: N, owner: bool) -> Router {
    let st = App { n: n.clone(), owner };
    let mut r = Router::new()
        .route("/x/me", get(me))
        .route("/x/peers", get(peer_list))
        .route("/x/print", post(print_from))
        .route("/x/p/{id}/{*rest}", any(through))
        .with_state(st.clone());
    if owner { r = r.merge(local::router(n)); }
    r.fallback(asset).layer(middleware::from_fn_with_state(st, guard))
}

fn cookie(h: &HeaderMap, k: &str) -> Option<String> {
    h.get_all(header::COOKIE).iter().filter_map(|v| v.to_str().ok()).flat_map(|v| v.split(';')).filter_map(|p| p.trim().split_once('=')).find(|(a, _)| *a == k).map(|(_, v)| v.to_string())
}

fn same(a: &str, b: &str) -> bool { a.len() == b.len() && a.bytes().zip(b.bytes()).fold(0, |x, (a, b)| x | (a ^ b)) == 0 }

async fn guard(State(a): State<App>, ConnectInfo(from): ConnectInfo<SocketAddr>, mut q: Request, next: Next) -> Response {
    let host = q.headers().get(header::HOST).and_then(|h| h.to_str().ok()).unwrap_or("").to_string();
    let name = host.rsplit_once(':').map(|x| x.0).unwrap_or(&host);
    // A web page elsewhere can point its own name at this address. Only plain addresses are accepted.
    if name.parse::<IpAddr>().is_err() { return err(403, "bad_host").into_response(); }
    let path = q.uri().path().to_string();
    let mut fresh = None;
    let caller = if a.owner {
        let key = format!("k={}", a.n.owner_token);
        if path == "/" && q.uri().query().map(|s| same(s, &key)).unwrap_or(false) {
            let mut r = StatusCode::SEE_OTHER.into_response();
            r.headers_mut().insert(header::LOCATION, HeaderValue::from_static("/"));
            r.headers_mut().insert(header::SET_COOKIE, HeaderValue::from_str(&format!("fzo={}; HttpOnly; SameSite=Strict; Path=/", a.n.owner_token)).unwrap());
            return r;
        }
        if !cookie(q.headers(), "fzo").map(|c| same(&c, &a.n.owner_token)).unwrap_or(false) { return err(401, "owner_only").into_response(); }
        Caller { kind: Kind::Owner, id: a.n.ident.id.clone(), name: a.n.cfg.read().name.clone(), ip: "127.0.0.1".into(), browser: false, token: None }
    } else {
        if !a.n.cfg.read().allow_browser { return err(403, "browser_off").into_response(); }
        let ip = from.ip().to_string();
        let sid = cookie(q.headers(), "fzg").filter(|s| a.n.guests.lock().contains_key(s)).unwrap_or_else(|| {
            let s = rand_id(16);
            let mut g = a.n.guests.lock();
            if g.len() > 500 { if let Some(k) = g.iter().min_by_key(|x| x.1.seen).map(|x| x.0.clone()) { g.remove(&k); } }
            g.insert(s.clone(), Guest { tokens: Default::default(), seen: Instant::now() });
            fresh = Some(s.clone());
            s
        });
        if let Some(g) = a.n.guests.lock().get_mut(&sid) { g.seen = Instant::now(); }
        let ua = q.headers().get(header::USER_AGENT).and_then(|h| h.to_str().ok()).unwrap_or("");
        let dev = ["iPhone", "iPad", "Android", "Windows", "Mac", "Linux"].iter().find(|d| ua.contains(**d)).unwrap_or(&"Browser");
        q.extensions_mut().insert(Sid(sid));
        Caller { kind: Kind::Browser, id: format!("ip:{ip}"), name: format!("{dev} ({ip})"), ip, browser: true, token: None }
    };
    // Other sites cannot add this header, so they cannot act through the visitor's browser.
    if q.method() != Method::GET && q.method() != Method::HEAD && !q.headers().contains_key("x-fz") { return err(403, "bad_origin").into_response(); }
    if caller.kind == Kind::Browser && a.n.cfg.read().blocked.iter().any(|b| b.id == caller.id) { return err(403, "blocked").into_response(); }
    q.extensions_mut().insert(caller);
    let mut r = next.run(q).await;
    let h = r.headers_mut();
    h.insert(header::X_CONTENT_TYPE_OPTIONS, HeaderValue::from_static("nosniff"));
    h.insert(header::REFERRER_POLICY, HeaderValue::from_static("no-referrer"));
    h.entry(header::CACHE_CONTROL).or_insert(HeaderValue::from_static("no-store"));
    if let Some(s) = fresh { h.insert(header::SET_COOKIE, HeaderValue::from_str(&format!("fzg={s}; HttpOnly; SameSite=Lax; Path=/; Max-Age=604800")).unwrap()); }
    r
}

#[derive(Clone)]
struct Sid(String);

async fn asset(q: Request) -> Response {
    let p = q.uri().path().trim_start_matches('/');
    let p = if p.is_empty() { "index.html" } else { p };
    let Some(f) = UI.get_file(p) else { return err(404, "not_found").into_response() };
    let mut r = Response::new(Body::from(f.contents()));
    let h = r.headers_mut();
    h.insert(header::CONTENT_TYPE, HeaderValue::from_str(mime_guess::from_path(p).first_or_octet_stream().as_ref()).unwrap());
    if p.starts_with("assets/") { h.insert(header::CACHE_CONTROL, HeaderValue::from_static("public, max-age=31536000, immutable")); }
    h.insert(header::CONTENT_SECURITY_POLICY, HeaderValue::from_static("default-src 'self'; img-src 'self' data: blob:; media-src 'self' blob:; style-src 'self' 'unsafe-inline'; object-src 'none'; frame-src 'self'; frame-ancestors 'none'; base-uri 'none'"));
    r
}

async fn me(State(a): State<App>, Extension(c): Extension<Caller>) -> Json<Value> {
    let g = a.n.cfg.read();
    Json(json!({"owner": a.owner, "name": g.name, "id": a.n.ident.id, "me": c.name, "lang": g.lang, "theme": g.theme, "os": crate::platform::os(), "version": crate::VERSION, "phone": a.n.phone()}))
}

pub fn peers_json(n: &Node, tokens: Option<&std::collections::HashMap<String, String>>) -> Vec<Value> {
    let mut v: Vec<_> = n.peers.read().values().filter(|p| tokens.is_none() || p.hello.web).map(|p| {
        let mut j = serde_json::to_value(&p.hello).unwrap();
        // A phone browser signs in for itself; this PC's own access is not lent to it.
        if let Some(t) = tokens { j["locked"] = json!(p.hello.mode == crate::config::Mode::Password && !t.contains_key(&p.hello.id)); }
        j["ip"] = json!(p.addr.ip().to_string());
        j
    }).collect();
    v.sort_by_key(|p| p["name"].as_str().unwrap_or("").to_lowercase());
    v
}

async fn peer_list(State(a): State<App>, Extension(c): Extension<Caller>, sid: Option<Extension<Sid>>) -> Json<Value> {
    if a.owner { return Json(json!(peers_json(&a.n, None))); }
    let tokens = sid.and_then(|s| a.n.guests.lock().get(&s.0 .0).map(|g| g.tokens.clone())).unwrap_or_default();
    let mut v = peers_json(&a.n, Some(&tokens));
    let mut me = serde_json::to_value(peers::my_hello(&a.n, tokens.contains_key(&a.n.ident.id), api::may_write(&a.n, &c))).unwrap();
    me["here"] = json!(true);
    v.insert(0, me);
    Json(json!(v))
}

/// Pass a request on to the device it is meant for, which may be this one.
async fn call(a: &App, caller: &Caller, sid: Option<&Sid>, id: &str, rest: &str, q: Request) -> Res {
    let guest_token = sid.and_then(|s| a.n.guests.lock().get(&s.0).and_then(|g| g.tokens.get(id).cloned()));
    let query = q.uri().query().map(|s| format!("?{s}")).unwrap_or_default();
    let resp = if id == a.n.ident.id {
        let mut c = caller.clone();
        c.token = guest_token;
        let (mut parts, body) = q.into_parts();
        parts.uri = format!("/v1/{}{query}", enc_path(rest)).parse().map_err(|_| err(400, "bad_path"))?;
        parts.extensions.insert(c);
        api::router(a.n.clone()).oneshot(Request::from_parts(parts, body)).await.unwrap()
    } else {
        let (parts, body) = q.into_parts();
        let mut r = peers::request(&a.n, id, parts.method.clone(), &format!("{}{query}", enc_path(rest)))?;
        for k in [header::RANGE, header::CONTENT_TYPE, header::CONTENT_LENGTH] { if let Some(v) = parts.headers.get(&k) { r = r.header(k, v); } }
        if a.owner { if rest.starts_with("offer/") || rest == "auth" { r = r.timeout(Duration::from_secs(86400)); } }
        if let Some(sid) = sid { let _ = sid; r = r.header("x-fz-token", guest_token.unwrap_or_default()).header("x-fz-via", peers::enc(&caller.name)); }
        if parts.method != Method::GET && parts.method != Method::HEAD { r = r.body(reqwest::Body::wrap_stream(body.into_data_stream())); }
        let mut req = r.build().map_err(anyhow::Error::from)?;
        if sid.is_some() {
            // Two token headers would be ambiguous; keep the visitor's own.
            let t = req.headers().get_all("x-fz-token").iter().last().cloned();
            if let Some(t) = t { req.headers_mut().insert("x-fz-token", t); }
        }
        let resp = peers::client(&a.n, id)?.execute(req).await.map_err(|e| if e.is_connect() || e.is_timeout() { err(503, "offline") } else { anyhow::Error::from(e).into() })?;
        let mut out = Response::builder().status(resp.status());
        for k in [header::CONTENT_LENGTH, header::CONTENT_RANGE, header::ACCEPT_RANGES, header::ETAG] { if let Some(v) = resp.headers().get(&k) { out = out.header(k, v); } }
        out.body(Body::from_stream(resp.bytes_stream())).unwrap()
    };
    if rest == "auth" && resp.status().is_success() {
        let b = axum::body::to_bytes(resp.into_body(), 1 << 16).await.map_err(anyhow::Error::from)?;
        let v: Value = serde_json::from_slice(&b).map_err(anyhow::Error::from)?;
        let t = v["token"].as_str().unwrap_or("").to_string();
        match sid {
            Some(s) => { if let Some(g) = a.n.guests.lock().get_mut(&s.0) { g.tokens.insert(id.into(), t); } }
            None => {
                { let mut c = a.n.cfg.write(); c.peer_tokens.insert(id.into(), t); let _ = c.save(&a.n.dir); }
                let p = a.n.peers.read().get(id).map(|p| (p.addr, p.rev, p.manual));
                if let Some((ad, rev, m)) = p { peers::refresh(&a.n, id.into(), ad, rev, m).await; }
            }
        }
        return Ok(Json(json!({"ok": true})).into_response());
    }
    if resp.status() == StatusCode::UNAUTHORIZED {
        // The password changed on the other side: forget the old pass.
        match sid {
            Some(s) => { if let Some(g) = a.n.guests.lock().get_mut(&s.0) { g.tokens.remove(id); } }
            None => { let mut c = a.n.cfg.write(); if c.peer_tokens.remove(id).is_some() { let _ = c.save(&a.n.dir); } }
        }
    }
    Ok(resp)
}

fn enc_path(s: &str) -> String { s.split('/').map(peers::enc).collect::<Vec<_>>().join("/") }

async fn through(State(a): State<App>, Extension(c): Extension<Caller>, sid: Option<Extension<Sid>>, Path((id, rest)): Path<(String, String)>, Query(p): Query<api::At>, q: Request) -> Response {
    if !c.browser && rest == "file" && q.method() == Method::GET && id != a.n.ident.id { a.n.note(&c.name, "view", &p.path.rsplit('/').next().unwrap_or("").to_string()); }
    let mut r = match call(&a, &c, sid.as_deref(), &id, &rest, q).await { Ok(r) => r, Err(e) => return e.into_response() };
    // How a file is shown is decided here, never by the device it came from.
    if r.status().is_success() {
        match rest.as_str() {
            "file" => api::file_headers(r.headers_mut(), p.path.rsplit('/').next().filter(|s| !s.is_empty()).or(p.name.as_deref()).unwrap_or("file"), p.dl),
            "thumb" => { r.headers_mut().insert(header::CONTENT_TYPE, HeaderValue::from_static("image/jpeg")); r.headers_mut().insert(header::CACHE_CONTROL, HeaderValue::from_static("private, max-age=86400")); }
            "zip" => api::file_headers(r.headers_mut(), &format!("{}.zip", p.name.as_deref().unwrap_or("Filezy")), true),
            _ => { r.headers_mut().insert(header::CONTENT_TYPE, HeaderValue::from_static("application/json")); }
        }
    } else { r.headers_mut().insert(header::CONTENT_TYPE, HeaderValue::from_static("application/json")); }
    r
}

#[derive(serde::Deserialize)]
struct PrintFrom { #[serde(default)] peer: String, #[serde(default)] root: String, #[serde(default)] path: String, #[serde(default)] local: String, name: String, to: String, #[serde(default)] opts: serde_json::Map<String, Value> }

/// Print a file that is on one device on the printer of another.
async fn print_from(State(a): State<App>, Extension(c): Extension<Caller>, sid: Option<Extension<Sid>>, Json(p): Json<PrintFrom>) -> Res {
    let sid = sid.as_deref();
    let (body, len) = if !p.local.is_empty() {
        if !a.owner { return Err(err(403, "owner_only")); }
        let (f, e) = jobs::open_local(&a.n, &p.local)?;
        (Body::from_stream(api::read_stream(a.n.clone(), f, 0, e.size, None, None, false)), Some(e.size))
    } else {
        let q = Request::get(format!("/?root={}&path={}", peers::enc(&p.root), peers::enc(&p.path))).body(Body::empty()).unwrap();
        let r = call(&a, &c, sid, &p.peer, "file", q).await?;
        if !r.status().is_success() { return Ok(r); }
        let l = r.headers().get(header::CONTENT_LENGTH).and_then(|v| v.to_str().ok()).and_then(|v| v.parse().ok());
        (r.into_body(), l)
    };
    let mut query = format!("name={}", peers::enc(&p.name));
    for (k, v) in p.opts { query += &format!("&{}={}", peers::enc(&k), peers::enc(&v.as_str().map(String::from).unwrap_or(v.to_string()))); }
    let mut q = Request::post(format!("/?{query}"));
    if let Some(l) = len { q = q.header(header::CONTENT_LENGTH, l); }
    call(&a, &c, sid, &p.to, "print", q.body(body).unwrap()).await
}
