//! Real devices talking over real sockets on this machine.
#![allow(deprecated)]
use filezy_core::{config::*, start, Options, N};
use serde_json::{json, Value};
use std::{path::Path, time::{Duration, Instant}};

struct Dev { n: N, own: reqwest::Client, web: reqwest::Client, dir: tempfile::TempDir }

fn browser() -> reqwest::Client {
    let _ = rustls::crypto::ring::default_provider().install_default();
    // Keeps cookies the way a browser does.
    reqwest::Client::builder().no_proxy().cookie_store(true).timeout(Duration::from_secs(60)).build().unwrap()
}

async fn boot(dir: &Path, name: &str) -> (N, reqwest::Client) {
    let n = start(Options { dir: dir.join("data"), port: 0, web_port: 0, external: None, native: None, discover: false, name: Some(name.into()) }).await.unwrap();
    let own = browser();
    let r = own.get(n.owner_url()).send().await.unwrap();
    assert!(r.status().is_success() || r.status() == 404, "{}", r.status());
    (n, own)
}

impl Dev {
    async fn new(name: &str) -> Dev {
        let dir = tempfile::tempdir().unwrap();
        std::fs::create_dir_all(dir.path().join("in")).unwrap();
        let (n, own) = boot(dir.path(), name).await;
        let d = Dev { n, own, web: browser(), dir };
        d.set(json!({"mode": "limited", "download_dir": d.dir.path().join("in")})).await;
        d
    }
    fn o(&self, p: &str) -> String { format!("http://127.0.0.1:{}{p}", self.n.owner_port.load(std::sync::atomic::Ordering::Relaxed)) }
    fn w(&self, p: &str) -> String { format!("http://127.0.0.1:{}{p}", self.n.web_port.load(std::sync::atomic::Ordering::Relaxed)) }
    fn id(&self) -> &str { &self.n.ident.id }
    fn path(&self, p: &str) -> std::path::PathBuf { self.dir.path().join(p) }
    async fn get(&self, p: &str) -> (u16, Value) { let r = self.own.get(self.o(p)).send().await.unwrap(); let s = r.status().as_u16(); (s, r.json().await.unwrap_or_default()) }
    async fn post(&self, p: &str, v: Value) -> (u16, Value) { let r = self.own.post(self.o(p)).header("x-fz", "1").json(&v).send().await.unwrap(); let s = r.status().as_u16(); (s, r.json().await.unwrap_or_default()) }
    async fn set(&self, v: Value) { let r = self.post("/local/settings", v).await; assert_eq!(r.0, 200, "{:?}", r.1); }
    async fn share(&self, p: &str) -> String {
        assert_eq!(self.post("/local/share", json!({"items": [self.path(p)]})).await.0, 200);
        self.n.cfg.read().shares.last().unwrap().id.clone()
    }
    async fn know(&self, d: &Dev) {
        let a = format!("127.0.0.1:{}", d.n.port.load(std::sync::atomic::Ordering::Relaxed));
        let r = self.post("/local/add", json!({"addr": a})).await;
        assert_eq!(r.0, 200, "{:?}", r.1);
    }
    async fn wait(&self, job: &str, want: &str) -> Value {
        let t = Instant::now();
        loop {
            let j = self.get("/local/jobs").await.1.as_array().unwrap().iter().find(|j| j["id"] == job).cloned().unwrap_or_default();
            if j["state"] == want { return j; }
            assert!(t.elapsed().as_secs() < 60, "wanted {want}, got {j}");
            tokio::time::sleep(Duration::from_millis(50)).await;
        }
    }
}

fn blob(n: usize, seed: u64) -> Vec<u8> {
    let mut x = seed | 1;
    (0..n).map(|_| { x ^= x << 13; x ^= x >> 7; x ^= x << 17; x as u8 }).collect()
}

#[tokio::test(flavor = "multi_thread")]
async fn ten_devices_see_and_copy() {
    let mut v = vec![];
    for i in 0..10 { v.push(Dev::new(&format!("পিসি-{i}")).await); }
    for a in &v { for b in &v { if a.id() != b.id() { a.know(b).await; } } }
    for d in &v {
        let p = d.get("/x/peers").await.1;
        assert_eq!(p.as_array().unwrap().len(), 9);
        assert!(!p.as_array().unwrap().iter().any(|p| p["id"] == d.id()));
    }
    for (i, d) in v.iter().enumerate() {
        std::fs::create_dir_all(d.path("ভাগ/খালি")).unwrap();
        std::fs::create_dir_all(d.path("ভাগ/ছবি ও গান")).unwrap();
        std::fs::write(d.path("ভাগ/ছবি ও গান/গান #১ 100%.mp3"), blob(700_000 + i, i as u64)).unwrap();
        std::fs::write(d.path("ভাগ/zero.txt"), "").unwrap();
        d.share("ভাগ").await;
    }
    // Everyone copies from the next one at the same time.
    let mut jobs = vec![];
    for i in 0..10 {
        let (a, b) = (&v[i], &v[(i + 1) % 10]);
        let r = a.get(&format!("/x/p/{}/roots", b.id())).await.1;
        assert_eq!(r[0]["name"], "ভাগ");
        let j = a.post("/local/fetch", json!({"peer": b.id(), "root": r[0]["id"], "items": [""], "names": ["ভাগ"]})).await.1;
        jobs.push(j["id"].as_str().unwrap().to_string());
    }
    for i in 0..10 {
        let j = v[i].wait(&jobs[i], "done").await;
        assert_eq!(j["got"], j["total"]);
        assert_eq!(std::fs::read(v[i].path("in/ভাগ/ছবি ও গান/গান #১ 100%.mp3")).unwrap(), blob(700_000 + (i + 1) % 10, ((i + 1) % 10) as u64));
        assert!(v[i].path("in/ভাগ/খালি").is_dir());
        assert_eq!(std::fs::metadata(v[i].path("in/ভাগ/zero.txt")).unwrap().len(), 0);
        let m = |p| std::fs::metadata(p).unwrap().modified().unwrap().duration_since(std::time::UNIX_EPOCH).unwrap().as_secs();
        assert_eq!(m(v[i].path("in/ভাগ/zero.txt")), m(v[(i + 1) % 10].path("ভাগ/zero.txt")));
    }
}

#[tokio::test(flavor = "multi_thread")]
async fn three_modes_and_no_way_around_them() {
    let (a, b) = (Dev::new("A").await, Dev::new("B").await);
    a.know(&b).await;
    std::fs::create_dir_all(b.path("open/in")).unwrap();
    std::fs::write(b.path("open/a.txt"), "hello").unwrap();
    std::fs::write(b.path("secret.txt"), "secret").unwrap();
    let root = b.share("open").await;
    let u = |s: &str| format!("/x/p/{}/{s}", b.id());

    // Limited: only the chosen folder.
    let r = a.get(&u("roots")).await.1;
    assert_eq!(r.as_array().unwrap().len(), 1);
    assert_eq!(a.get(&u(&format!("list?root={root}&path="))).await.1.as_array().unwrap().len(), 2);
    for bad in ["..%2Fsecret.txt", "in%2F..%2F..%2Fsecret.txt", "%2Fetc%2Fpasswd", "..%5Csecret.txt", "C%3A%5CWindows%5Cwin.ini"] {
        let s = a.get(&u(&format!("file?root={root}&path={bad}"))).await.0;
        assert!(s == 400 || s == 404, "{bad} gave {s}");
    }
    for id in ["home", "drive-x", ""] { assert_eq!(a.get(&u(&format!("list?root={id}&path="))).await.0, 404); }
    // Read only until the owner allows changes.
    for w in ["mkdir", "rename", "delete"] { assert_eq!(a.post(&u(w), json!({"root": root, "path": "a.txt", "name": "z"})).await.0, 403); }
    b.set(json!({"allow_write": true})).await;
    assert_eq!(a.post(&u("mkdir"), json!({"root": root, "path": "", "name": "নতুন"})).await.0, 200);
    assert!(b.path("open/নতুন").is_dir());
    assert_eq!(a.post(&u("rename"), json!({"root": root, "path": "a.txt", "name": "x/../b.txt"})).await.0, 200);
    assert!(b.path("open/x_.._b.txt").exists());
    assert_eq!(a.post(&u("rename"), json!({"root": root, "path": "x_.._b.txt", "name": "a.txt"})).await.0, 200);
    assert_eq!(a.post(&u("rename"), json!({"root": root, "path": "", "name": "x"})).await.0, 403);
    // A stopped share is gone at once.
    b.own.delete(b.o("/local/share")).header("x-fz", "1").json(&json!({"ids": [root]})).send().await.unwrap();
    assert_eq!(a.get(&u(&format!("file?root={root}&path=a.txt"))).await.0, 404);

    // Password: nothing without it, everything with it.
    assert_eq!(b.post("/local/settings", json!({"mode": "password"})).await.0, 400);
    assert_eq!(b.post("/local/settings", json!({"mode": "password", "password": "12"})).await.0, 400);
    b.set(json!({"mode": "password", "password": "1234"})).await;
    for w in ["roots", "list?root=home&path=", "search?q=a", "zip?root=home&path=", "tree?root=home&path=", "file?root=home&path=x"] { assert_eq!(a.get(&u(w)).await.0, 401, "{w}"); }
    assert_eq!(a.post(&u("auth"), json!({"password": "0000"})).await.0, 403);
    assert_eq!(a.post(&u("auth"), json!({"password": "1234"})).await, (200, json!({"ok": true})));
    assert_eq!(a.get("/x/peers").await.1[0]["locked"], false);
    assert!(a.get(&u("roots")).await.1.as_array().unwrap().iter().any(|r| r["kind"] == "home"));
    // Filezy's own keys and settings are never handed out, even in full access.
    assert!(!std::fs::read_to_string(b.path("data/config.json")).unwrap().contains("1234"));
    // A new password ends old sign-ins.
    b.set(json!({"password": "5678"})).await;
    assert_eq!(a.get(&u("roots")).await.0, 401);
    // Too many wrong tries stop the guessing, even with the right one.
    for _ in 0..5 { a.post(&u("auth"), json!({"password": "no"})).await; }
    let r = a.post(&u("auth"), json!({"password": "5678"})).await;
    assert_eq!((r.0, r.1["error"].as_str()), (429, Some("wait")));

    // Open: everything.
    b.set(json!({"mode": "open"})).await;
    assert!(a.get(&u("roots")).await.1.as_array().unwrap().iter().any(|r| r["kind"] == "home"));
    // Blocked: nothing at all.
    b.post("/local/people", json!({"id": a.id(), "name": "A", "what": "block"})).await;
    assert_eq!(a.get(&u("roots")).await, (403, json!({"error": "blocked", "info": null})));
}

#[tokio::test(flavor = "multi_thread")]
async fn own_settings_folder_stays_private() {
    let (a, b) = (Dev::new("A").await, Dev::new("B").await);
    a.know(&b).await;
    b.set(json!({"show_hidden": true})).await;
    b.post("/local/share", json!({"items": [b.dir.path()]})).await;
    let root = b.n.cfg.read().shares[0].id.clone();
    let l = a.get(&format!("/x/p/{}/list?root={root}&path=", b.id())).await.1;
    let names: Vec<_> = l.as_array().unwrap().iter().map(|e| e["n"].as_str().unwrap()).collect();
    assert_eq!(names, ["in"]);
    assert_eq!(a.get(&format!("/x/p/{}/file?root={root}&path=data%2Fconfig.json", b.id())).await.0, 404);
}

#[tokio::test(flavor = "multi_thread")]
async fn phone_browser() {
    let (a, b) = (Dev::new("A").await, Dev::new("B").await);
    a.know(&b).await;
    std::fs::create_dir_all(b.path("ভিডিও/ভিতরে")).unwrap();
    let data = blob(900_000, 5);
    std::fs::write(b.path("ভিডিও/v.mp4"), &data).unwrap();
    std::fs::write(b.path("ভিডিও/ভিতরে/x.html"), "<script>1</script>").unwrap();
    let root = b.share("ভিডিও").await;
    // The phone opens A's address and reaches B through it.
    let me: Value = a.web.get(a.w("/x/me")).send().await.unwrap().json().await.unwrap();
    assert_eq!(me["owner"], false);
    let p: Value = a.web.get(a.w("/x/peers")).send().await.unwrap().json().await.unwrap();
    assert_eq!((p[0]["here"].clone(), p[1]["id"].as_str()), (json!(true), Some(b.id())));
    let u = |s: &str| a.w(&format!("/x/p/{}/{s}", b.id()));
    let r = a.web.get(u(&format!("file?root={root}&path=v.mp4"))).header("range", "bytes=1000-1999").send().await.unwrap();
    assert_eq!(r.status(), 206);
    assert_eq!(r.headers()["content-type"], "video/mp4");
    assert_eq!(r.bytes().await.unwrap(), data[1000..2000]);
    let r = a.web.get(u(&format!("file?root={root}&path={}", filezy_core::peers::enc("ভিতরে/x.html")))).send().await.unwrap();
    assert!(r.headers()["content-type"].to_str().unwrap().starts_with("text/plain"));
    let z = a.web.get(u(&format!("zip?root={root}&path="))).send().await.unwrap().bytes().await.unwrap();
    let mut z = zip::ZipArchive::new(std::io::Cursor::new(z)).unwrap();
    let mut out = vec![];
    std::io::Read::read_to_end(&mut z.by_name("ভিডিও/v.mp4").unwrap(), &mut out).unwrap();
    assert_eq!(out, data);
    // The owner's controls are not there for a phone.
    assert_eq!(a.web.get(a.w("/local/state")).send().await.unwrap().status(), 404);
    assert_eq!(browser().get(a.o("/local/state")).send().await.unwrap().status(), 401);
    assert_eq!(a.web.get(a.w("/x/peers")).header("host", "evil.example").send().await.unwrap().status(), 403);
    assert_eq!(a.web.post(u("auth")).json(&json!({"password": "x"})).send().await.unwrap().status(), 403);
    // Signing in on the phone gives the phone access, not the PC in the middle.
    b.set(json!({"mode": "password", "password": "1234"})).await;
    assert_eq!(a.web.get(u("roots")).send().await.unwrap().status(), 401);
    assert_eq!(a.web.post(u("auth")).header("x-fz", "1").json(&json!({"password": "1234"})).send().await.unwrap().status(), 200);
    assert_eq!(a.web.get(u("roots")).send().await.unwrap().status(), 200);
    assert_eq!(a.get(&format!("/x/p/{}/roots", b.id())).await.0, 401);
    assert_eq!(browser().get(u("roots")).send().await.unwrap().status(), 401);
    // A phone sends a photo to B. B has to say yes.
    b.set(json!({"mode": "limited"})).await;
    let o: Value = a.web.post(u("offer")).header("x-fz", "1").json(&json!({"files": [{"name": "ছবি.jpg", "size": 5}]})).send().await.unwrap().json().await.unwrap();
    let id = o["id"].as_str().unwrap();
    assert_eq!(o["state"], "waiting");
    let put = |b: &'static str| a.web.put(u(&format!("offer/{id}/0?offset=0"))).header("x-fz", "1").body(b).send();
    assert_eq!(put("12345").await.unwrap().status(), 403);
    b.post(&format!("/local/offers/{id}/accept"), json!({})).await;
    assert!(!put("123456789").await.unwrap().status().is_success());
    let g: Value = a.web.get(u(&format!("offer/{id}"))).send().await.unwrap().json().await.unwrap();
    let at = g["files"][0][1].as_u64().unwrap_or(0) as usize;
    let r: Value = a.web.put(u(&format!("offer/{id}/0?offset={at}"))).header("x-fz", "1").body(&"12345"[at..]).send().await.unwrap().json().await.unwrap();
    assert_eq!(r["done"], true);
    assert_eq!(std::fs::read(b.path("in/ছবি.jpg")).unwrap(), b"12345");
    a.set(json!({"allow_browser": false})).await;
    assert_eq!(a.web.get(a.w("/x/peers")).send().await.unwrap().status(), 403);
}

#[tokio::test(flavor = "multi_thread")]
async fn sending_files_and_text() {
    let (a, b) = (Dev::new("A").await, Dev::new("B").await);
    a.know(&b).await;
    std::fs::create_dir_all(a.path("src/deep")).unwrap();
    std::fs::write(a.path("src/deep/big.bin"), blob(6_000_000, 9)).unwrap();
    std::fs::write(a.path("src/e.txt"), "").unwrap();
    let send = json!({"peer": b.id(), "items": [a.path("src")]});
    let j = a.post("/local/send", send.clone()).await.1["id"].as_str().unwrap().to_string();
    a.wait(&j, "asking").await;
    let o = b.get("/local/offers").await.1[0]["id"].as_str().unwrap().to_string();
    b.post(&format!("/local/offers/{o}/accept"), json!({})).await;
    a.wait(&j, "done").await;
    assert_eq!(std::fs::read(b.path("in/src/deep/big.bin")).unwrap(), blob(6_000_000, 9));
    assert!(b.path("in/src/e.txt").exists());
    // Refused.
    let j = a.post("/local/send", send.clone()).await.1["id"].as_str().unwrap().to_string();
    a.wait(&j, "asking").await;
    let o = b.get("/local/offers").await.1.as_array().unwrap().iter().find(|o| o["state"] == "waiting").unwrap()["id"].as_str().unwrap().to_string();
    b.post(&format!("/local/offers/{o}/decline"), json!({})).await;
    assert_eq!(a.wait(&j, "error").await["error"], "declined");
    // Always allowed: a second copy gets a new name instead of overwriting.
    b.set(json!({"receive": "auto"})).await;
    let j = a.post("/local/send", send.clone()).await.1["id"].as_str().unwrap().to_string();
    a.wait(&j, "done").await;
    assert!(b.path("in/src (2)/deep/big.bin").exists());
    assert_eq!(a.post("/local/text", json!({"peer": b.id(), "text": "https://example.com বাংলা"})).await.0, 200);
    assert!(b.get("/local/offers").await.1.as_array().unwrap().iter().any(|o| o["text"] == "https://example.com বাংলা"));
    b.set(json!({"receive": "off"})).await;
    let j = a.post("/local/send", send).await.1["id"].as_str().unwrap().to_string();
    assert_eq!(a.wait(&j, "error").await["error"], "receive_off");
}

#[tokio::test(flavor = "multi_thread")]
async fn copy_continues_after_a_restart() {
    let b = Dev::new("B").await;
    let dir = tempfile::tempdir().unwrap();
    std::fs::create_dir_all(b.path("s")).unwrap();
    let data = blob(400_000_000, 3);
    std::fs::write(b.path("s/big.bin"), &data).unwrap();
    let root = b.share("s").await;
    let part = dir.path().join("in/big.bin.filezy-part");
    let addr = format!("127.0.0.1:{}", b.n.port.load(std::sync::atomic::Ordering::Relaxed));
    // The first program lives in its own runtime, so dropping that is like pulling the plug.
    let (d2, id, r2) = (dir.path().to_path_buf(), b.id().to_string(), root.clone());
    let p2 = part.clone();
    std::thread::spawn(move || {
        let rt = tokio::runtime::Builder::new_multi_thread().enable_all().build().unwrap();
        rt.block_on(async {
            let (n, own) = boot(&d2, "A").await;
            let o = |p: &str| format!("http://127.0.0.1:{}{p}", n.owner_port.load(std::sync::atomic::Ordering::Relaxed));
            let post = |p: &str, v: Value| own.post(o(p)).header("x-fz", "1").json(&v).send();
            assert_eq!(post("/local/settings", json!({"download_dir": d2.join("in")})).await.unwrap().status(), 200);
            assert_eq!(post("/local/add", json!({"addr": addr})).await.unwrap().status(), 200);
            assert_eq!(post("/local/fetch", json!({"peer": id, "root": r2, "items": ["big.bin"], "names": ["big.bin"]})).await.unwrap().status(), 200);
            while std::fs::metadata(&p2).map(|m| m.len()).unwrap_or(0) < 8_000_000 { tokio::time::sleep(Duration::from_millis(2)).await; }
        });
        rt.shutdown_timeout(Duration::from_millis(500));
    }).join().unwrap();
    let had = std::fs::metadata(&part).expect("stopped half way").len();
    assert!(had >= 8_000_000 && had < data.len() as u64, "{had}");
    let (n, own) = boot(dir.path(), "A").await;
    let t = Instant::now();
    while !dir.path().join("in/big.bin").exists() {
        assert!(t.elapsed().as_secs() < 60, "{:?}", filezy_core::jobs::list(&n));
        tokio::time::sleep(Duration::from_millis(50)).await;
    }
    drop(own);
    assert!(std::fs::read(dir.path().join("in/big.bin")).unwrap() == data);
}

#[tokio::test(flavor = "multi_thread")]
async fn pause_cancel_and_missing_files() {
    let (a, b) = (Dev::new("A").await, Dev::new("B").await);
    a.know(&b).await;
    std::fs::create_dir_all(b.path("s")).unwrap();
    std::fs::write(b.path("s/big.bin"), blob(300_000_000, 3)).unwrap();
    let root = b.share("s").await;
    let f = json!({"peer": b.id(), "root": root, "items": [""], "names": ["s"]});
    let j = a.post("/local/fetch", f.clone()).await.1["id"].as_str().unwrap().to_string();
    let p = a.path("in/s/big.bin.filezy-part");
    while !p.exists() { tokio::time::sleep(Duration::from_millis(2)).await; }
    a.post(&format!("/local/jobs/{j}/pause"), json!({})).await;
    a.wait(&j, "paused").await;
    tokio::time::sleep(Duration::from_millis(400)).await;
    let s = std::fs::metadata(&p).unwrap().len();
    tokio::time::sleep(Duration::from_millis(300)).await;
    assert_eq!(s, std::fs::metadata(&p).unwrap().len());
    a.post(&format!("/local/jobs/{j}/resume"), json!({})).await;
    a.wait(&j, "done").await;
    assert_eq!(std::fs::metadata(a.path("in/s/big.bin")).unwrap().len(), 300_000_000);
    let j = a.post("/local/fetch", f).await.1["id"].as_str().unwrap().to_string();
    a.wait(&j, "clash").await;
    a.post(&format!("/local/jobs/{j}/both"), json!({})).await;
    let p = a.path("in/s (2)/big.bin.filezy-part");
    while !p.exists() { tokio::time::sleep(Duration::from_millis(2)).await; }
    a.post(&format!("/local/jobs/{j}/cancel"), json!({})).await;
    a.wait(&j, "cancelled").await;
    let t = Instant::now();
    while p.exists() { assert!(t.elapsed().as_secs() < 10); tokio::time::sleep(Duration::from_millis(50)).await; }
    let j = a.post("/local/fetch", json!({"peer": b.id(), "root": root, "items": ["gone"], "names": ["gone"]})).await.1["id"].as_str().unwrap().to_string();
    assert_eq!(a.wait(&j, "error").await["error"], "not_found");
}

#[tokio::test(flavor = "multi_thread")]
async fn many_small_files() {
    let (a, b) = (Dev::new("A").await, Dev::new("B").await);
    a.know(&b).await;
    std::fs::create_dir_all(b.path("m")).unwrap();
    for i in 0..20_000 { std::fs::write(b.path(&format!("m/{i}.txt")), i.to_string()).unwrap(); }
    let root = b.share("m").await;
    let t = Instant::now();
    assert_eq!(a.get(&format!("/x/p/{}/list?root={root}&path=", b.id())).await.1.as_array().unwrap().len(), 20_000);
    println!("list of 20000: {:?}", t.elapsed());
    let t = Instant::now();
    let j = a.post("/local/fetch", json!({"peer": b.id(), "root": root, "items": [""], "names": ["m"]})).await.1["id"].as_str().unwrap().to_string();
    a.wait(&j, "done").await;
    println!("copy of 20000: {:?}", t.elapsed());
    assert_eq!(std::fs::read_dir(a.path("in/m")).unwrap().count(), 20_000);
    assert_eq!(std::fs::read_to_string(a.path("in/m/19999.txt")).unwrap(), "19999");
    let r = a.own.get(a.o(&format!("/x/p/{}/search?q=1999", b.id()))).send().await.unwrap().text().await.unwrap();
    assert_eq!(r.lines().filter(|l| !l.is_empty()).count(), 12);
}

#[tokio::test(flavor = "multi_thread")]
async fn somebody_else_at_the_same_address() {
    // A device is its key, not its address or name.
    let (a, b, c) = (Dev::new("A").await, Dev::new("B").await, Dev::new("B").await);
    a.know(&b).await;
    let ca = std::net::SocketAddr::from(([127, 0, 0, 1], c.n.port.load(std::sync::atomic::Ordering::Relaxed) as u16));
    a.n.peers.write().get_mut(b.id()).unwrap().addr = ca;
    a.n.clients.lock().clear();
    assert_eq!(a.get(&format!("/x/p/{}/roots", b.id())).await.0, 503);
    assert!(b.n.cfg.read().mode == Mode::Limited);
}

impl Dev {
    async fn send_as(&self, m: reqwest::Method, p: &str, v: Value) -> (u16, Value) { let r = self.own.request(m, self.o(p)).header("x-fz", "1").json(&v).send().await.unwrap(); let s = r.status().as_u16(); (s, r.json().await.unwrap_or_default()) }
    async fn names(&self, of: &Dev) -> Vec<String> { let mut v: Vec<String> = self.get(&format!("/x/p/{}/roots", of.id())).await.1.as_array().map(|a| a.iter().map(|r| r["name"].as_str().unwrap().to_string()).collect()).unwrap_or_default(); v.sort(); v }
}

/// What is shared with one device must be out of reach for every other, on every road there is.
#[tokio::test(flavor = "multi_thread")]
async fn shared_with_chosen_devices_only() {
    let (a, b, c) = (Dev::new("A").await, Dev::new("B").await, Dev::new("C").await);
    a.know(&b).await; c.know(&b).await;
    std::fs::create_dir_all(b.path("big/secret/inner")).unwrap();
    std::fs::create_dir_all(b.path("big/secret/free")).unwrap();
    std::fs::write(b.path("big/secret/pay.txt"), "pay").unwrap();
    std::fs::write(b.path("big/secret/free/f.txt"), "free").unwrap();
    std::fs::write(b.path("big/note.txt"), "note").unwrap();
    let only = json!([{"id": a.id(), "name": "A"}]);
    let big = b.share("big").await;
    assert_eq!(b.post("/local/share", json!({"items": [b.path("big/secret")], "only": only})).await.0, 200);
    let sec = b.n.cfg.read().shares.last().unwrap().id.clone();
    assert_eq!(a.names(&b).await, ["big", "secret"]);
    assert_eq!(c.names(&b).await, ["big"]);
    let u = |s: &str| format!("/x/p/{}/{s}", b.id());
    // By its own address, and through the bigger folder that C may see.
    for (root, at) in [(&sec, ""), (&big, "secret/")] {
        let at = at.replace('/', "%2F");
        assert_eq!(a.get(&u(&format!("file?root={root}&path={at}pay.txt"))).await.0, 200);
        for w in [format!("file?root={root}&path={at}pay.txt"), format!("zip?root={root}&path={at}pay.txt"), format!("tree?root={root}&path={at}"), format!("list?root={root}&path={at}")] {
            assert_eq!(a.own.get(a.o(&u(&w))).send().await.unwrap().status(), 200, "{w}");
            if root == &sec || at.is_empty() || !w.contains("&path=&") { assert_eq!(c.get(&u(&w)).await.0, 404, "{w}"); }
        }
    }
    let l = |v: Value| v.as_array().unwrap().iter().map(|e| e["n"].as_str().unwrap().to_string()).collect::<Vec<_>>();
    assert_eq!(l(c.get(&u(&format!("list?root={big}&path="))).await.1), ["note.txt"]);
    let text = |d: &Dev, p: String| { let r = d.own.get(d.o(&p)).send(); async move { r.await.unwrap().text().await.unwrap() } };
    assert!(!text(&c, u(&format!("tree?root={big}&path="))).await.contains("pay"));
    assert!(!text(&c, u("search?q=pay")).await.contains("pay.txt"));
    assert!(text(&a, u("search?q=pay")).await.contains("pay.txt"));
    let z = c.own.get(c.o(&u(&format!("zip?root={big}&path=")))).send().await.unwrap().bytes().await.unwrap();
    assert!(!zip::ZipArchive::new(std::io::Cursor::new(z)).unwrap().file_names().any(|n| n.unwrap().contains("pay")));
    // Nor may C move it out of the way, throw it away or write into it.
    b.set(json!({"allow_write": true})).await;
    std::fs::create_dir_all(b.path("big/up")).unwrap();
    std::fs::rename(b.path("big/secret"), b.path("big/up/secret")).unwrap();
    b.n.update(|g| g.shares[1].path = b.path("big/up/secret").display().to_string());
    assert_eq!(c.post(&u("rename"), json!({"root": big, "path": "up", "name": "down"})).await.0, 403);
    assert_eq!(c.post(&u("delete"), json!({"root": big, "path": "up"})).await.0, 403);
    assert_eq!(c.post(&u("mkdir"), json!({"root": big, "path": "up/secret", "name": "x"})).await.0, 404);
    assert!(b.path("big/up/secret/pay.txt").exists());
    // Fully open PC: still not.
    b.set(json!({"mode": "open"})).await;
    assert!(!c.names(&b).await.contains(&"secret".to_string()));
    assert_eq!(c.get(&u(&format!("list?root={big}&path=up%2Fsecret"))).await.0, 404);
    b.set(json!({"mode": "limited"})).await;
    // A folder inside it that is shared with everyone by itself follows its own choice.
    let free = b.share("big/up/secret/free").await;
    assert_eq!(c.get(&u(&format!("list?root={free}&path="))).await.0, 200);
    // Browsers see it neither directly nor through the chosen device.
    for (d, p) in [(&b, b.id()), (&a, b.id())] {
        let v: Value = d.web.get(d.w(&format!("/x/p/{p}/roots"))).send().await.unwrap().json().await.unwrap();
        assert!(!v.as_array().unwrap().iter().any(|r| r["name"] == "secret"), "{v}");
        assert_eq!(d.web.get(d.w(&format!("/x/p/{p}/file?root={big}&path=up%2Fsecret%2Fpay.txt"))).send().await.unwrap().status(), 404);
    }
    // Changing one's mind works both ways.
    assert_eq!(b.send_as(reqwest::Method::PUT, "/local/share", json!({"ids": [sec], "only": []})).await.0, 200);
    assert_eq!(c.get(&u(&format!("list?root={sec}&path="))).await.0, 200);
    assert_eq!(b.send_as(reqwest::Method::PUT, "/local/share", json!({"ids": [sec], "only": [{"id": c.id(), "name": "C"}]})).await.0, 200);
    assert_eq!(a.get(&u(&format!("list?root={sec}&path="))).await.0, 404);
}

#[tokio::test(flavor = "multi_thread")]
async fn sharing_switch_list_and_history() {
    let (a, b) = (Dev::new("A").await, Dev::new("B").await);
    a.know(&b).await;
    for i in 0..600 { std::fs::write(b.path(&format!("f{i}.txt")), "x").unwrap(); }
    let all: Vec<_> = (0..600).map(|i| b.path(&format!("f{i}.txt"))).collect();
    b.post("/local/share", json!({"items": all})).await;
    assert_eq!(a.names(&b).await.len(), 600);
    // Off: nothing to see, the list stays. Taking from others still works.
    b.set(json!({"sharing": false})).await;
    assert!(a.names(&b).await.is_empty());
    assert_eq!(b.get("/local/state").await.1["shares"].as_array().unwrap().len(), 600);
    b.set(json!({"sharing": true})).await;
    assert_eq!(a.names(&b).await.len(), 600);
    // Clearing the list and undoing it. No file is touched.
    let ids: Vec<_> = b.n.cfg.read().shares.iter().map(|s| s.id.clone()).collect();
    let back = b.send_as(reqwest::Method::DELETE, "/local/share", json!({"ids": ids})).await.1;
    assert!(a.names(&b).await.is_empty() && b.path("f599.txt").exists());
    b.post("/local/share", json!({"back": back})).await;
    assert_eq!(b.n.cfg.read().shares.iter().map(|s| s.id.clone()).collect::<Vec<_>>(), ids);
    // Pins.
    let pin = json!({"peer": a.id(), "root": "r", "path": "p", "name": "P"});
    for _ in 0..2 { b.post("/local/pin", json!({"on": true, "pin": pin})).await; }
    assert_eq!(b.get("/local/state").await.1["pins"].as_array().unwrap().len(), 1);
    b.post("/local/pin", json!({"on": false, "pin": pin})).await;
    assert_eq!(b.get("/local/state").await.1["pins"], json!([]));
    // The history says who took what from where, and leads to the file.
    assert_eq!(a.own.get(a.o(&format!("/x/p/{}/file?root={}&path=", b.id(), ids[7]))).send().await.unwrap().status(), 200);
    let log = b.get("/local/log").await.1;
    let row = log.as_array().unwrap().iter().find(|r| r["what"] == "copy").unwrap().clone();
    assert_eq!((row["who"].as_str(), row["item"].as_str()), (Some("A"), Some("f7.txt")));
    let f = row["files"][0].as_str().unwrap();
    assert!(Path::new(f).exists());
    assert_eq!(b.post("/local/there", json!({"paths": [f, "/nope"]})).await.1, json!([true, false]));
    // Only what the history names can be deleted from there.
    std::fs::write(b.path("other.txt"), "x").unwrap();
    assert_eq!(b.post("/local/trash", json!({"paths": [b.path("other.txt")]})).await.0, 403);
    b.send_as(reqwest::Method::DELETE, "/local/log", json!({"ids": [row["id"]]})).await;
    assert!(!b.get("/local/log").await.1.as_array().unwrap().iter().any(|r| r["id"] == row["id"]));
    b.send_as(reqwest::Method::DELETE, "/local/log", json!({})).await;
    assert_eq!(b.get("/local/log").await.1, json!([]));
}

/// Turning sharing off, or taking one file off the list, ends what is being read at that moment.
#[tokio::test(flavor = "multi_thread")]
async fn a_running_read_ends_when_the_share_does() {
    let (a, b) = (Dev::new("A").await, Dev::new("B").await);
    a.know(&b).await;
    std::fs::File::create(b.path("big.bin")).unwrap().set_len(3 << 30).unwrap();
    let id = b.share("big.bin").await;
    let mut r = a.own.get(a.o(&format!("/x/p/{}/file?root={id}&path=", b.id()))).send().await.unwrap();
    assert!(r.chunk().await.unwrap().is_some());
    b.send_as(reqwest::Method::DELETE, "/local/share", json!({"ids": [id]})).await;
    let mut got = 0u64;
    let end = loop { match r.chunk().await { Ok(Some(c)) => got += c.len() as u64, Ok(None) => break true, Err(_) => break false } };
    assert!(!end && got < 2 << 30, "{end} {got}");
}

impl Dev {
    async fn until<F: Fn(&Value) -> bool>(&self, p: &str, f: F) -> Value {
        let t = Instant::now();
        loop { let v = self.get(p).await.1; if f(&v) { return v; } assert!(t.elapsed().as_secs() < 30, "{p}: {v}"); tokio::time::sleep(Duration::from_millis(60)).await; }
    }
}

#[tokio::test(flavor = "multi_thread")]
async fn time_limit_and_own_permissions() {
    let (a, b, c) = (Dev::new("A").await, Dev::new("B").await, Dev::new("C").await);
    a.know(&b).await; c.know(&b).await;
    std::fs::create_dir(b.path("s")).unwrap();
    let u = |s: &str| format!("/x/p/{}/{s}", b.id());
    b.post("/local/share", json!({"items": [b.path("s")], "only": [], "until": now() + 2})).await;
    assert_eq!(a.names(&b).await, ["s"]);
    tokio::time::sleep(Duration::from_secs(3)).await;
    // Closed by itself, in the open mode too, and still on the owner's list.
    assert!(a.names(&b).await.is_empty());
    b.n.update(|g| g.shares[0].only = vec![Known { id: a.id().into(), name: "A".into() }]);
    let id = b.n.cfg.read().shares[0].id.clone();
    assert_eq!(a.get(&u(&format!("list?root={id}&path="))).await.0, 404);
    b.until("/local/log", |v| v.as_array().unwrap().iter().any(|r| r["what"] == "ended")).await;
    assert_eq!(b.send_as(reqwest::Method::PUT, "/local/share", json!({"ids": [id], "only": [], "until": 0})).await.0, 200);
    assert_eq!(a.names(&b).await, ["s"]);
    // One may change things, the others only look.
    let mk = |n: &str| json!({"root": id, "path": "", "name": n});
    assert_eq!(a.post(&u("mkdir"), mk("1")).await.0, 403);
    b.post("/local/right", json!({"id": a.id(), "name": "A", "write": true})).await;
    assert_eq!(a.post(&u("mkdir"), mk("1")).await.0, 200);
    assert_eq!(c.post(&u("mkdir"), mk("2")).await.0, 403);
    // A browser that comes through A is not A.
    let r = a.web.post(a.w(&u("mkdir"))).header("x-fz", "1").json(&mk("3")).send().await.unwrap();
    assert_eq!(r.status(), 403);
    // And the other way round.
    b.set(json!({"allow_write": true})).await;
    b.post("/local/right", json!({"id": a.id(), "name": "A", "write": false})).await;
    assert_eq!(a.post(&u("mkdir"), mk("4")).await.0, 403);
    assert_eq!(c.post(&u("mkdir"), mk("5")).await.0, 200);
    a.know(&b).await; c.know(&b).await;
    assert_eq!((a.get("/x/peers").await.1[0]["write"].clone(), c.get("/x/peers").await.1[0]["write"].clone()), (json!(false), json!(true)));
}

#[tokio::test(flavor = "multi_thread")]
async fn taken_names_are_asked_about() {
    let (a, b) = (Dev::new("A").await, Dev::new("B").await);
    a.know(&b).await;
    for (p, t) in [("d/x.txt", "new"), ("d/sub/y.txt", "new"), ("d/z.txt", "new")] { std::fs::create_dir_all(b.path(p).parent().unwrap()).unwrap(); std::fs::write(b.path(p), t).unwrap(); }
    let root = b.share("d").await;
    let get = || async { a.post("/local/fetch", json!({"peer": b.id(), "root": root, "items": [""], "names": ["d"]})).await.1["id"].as_str().unwrap().to_string() };
    let read = |p: &str| std::fs::read_to_string(a.path(p)).unwrap_or_default();
    a.wait(&get().await, "done").await;
    std::fs::write(a.path("in/d/x.txt"), "mine").unwrap();
    std::fs::remove_file(a.path("in/d/z.txt")).unwrap();
    // Nothing is touched before the answer.
    let j = get().await;
    let v = a.wait(&j, "clash").await;
    assert_eq!(v["taken_n"], 2);
    assert_eq!((read("in/d/x.txt").as_str(), a.path("in/d/z.txt").exists()), ("mine", false));
    a.post(&format!("/local/jobs/{j}/skip"), json!({})).await;
    a.wait(&j, "done").await;
    assert_eq!((read("in/d/x.txt").as_str(), read("in/d/z.txt").as_str()), ("mine", "new"));
    let j = get().await; a.wait(&j, "clash").await; a.post(&format!("/local/jobs/{j}/both"), json!({})).await; a.wait(&j, "done").await;
    assert_eq!((read("in/d/x.txt").as_str(), read("in/d (2)/x.txt").as_str()), ("mine", "new"));
    let j = get().await; a.wait(&j, "clash").await; a.post(&format!("/local/jobs/{j}/replace"), json!({})).await; a.wait(&j, "done").await;
    assert_eq!((read("in/d/x.txt").as_str(), a.path("in/d (3)").exists()), ("new", false));
    // The same when putting things into a folder of another device.
    b.set(json!({"allow_write": true})).await;
    std::fs::create_dir_all(a.path("out/sub")).unwrap();
    std::fs::write(a.path("out/x.txt"), "sent").unwrap();
    std::fs::write(a.path("out/sub/y.txt"), "sent").unwrap();
    let put = || async { a.post("/local/send", json!({"peer": b.id(), "items": [a.path("out/x.txt"), a.path("out/sub")], "root": root, "path": ""})).await.1["id"].as_str().unwrap().to_string() };
    let j = put().await;
    assert_eq!(a.wait(&j, "clash").await["taken_n"], 2);
    assert_eq!(std::fs::read_to_string(b.path("d/x.txt")).unwrap(), "new");
    a.post(&format!("/local/jobs/{j}/replace"), json!({})).await; a.wait(&j, "done").await;
    assert_eq!(std::fs::read_to_string(b.path("d/x.txt")).unwrap(), "sent");
    assert_eq!(std::fs::read_to_string(b.path("d/sub/y.txt")).unwrap(), "sent");
    // Filling up a folder never leads into what is meant for somebody else.
    b.post("/local/share", json!({"items": [b.path("d/sub")], "only": [{"id": "x", "name": "X"}]})).await;
    std::fs::write(a.path("out/sub/new.txt"), "sent").unwrap();
    for (i, w) in ["", "replace"].iter().enumerate() {
        let r = a.post(&format!("/x/p/{}/offer", b.id()), json!({"root": root, "path": "", "ask": true, "clash": w, "files": [{"name": "sub/new.txt", "size": 4}]})).await;
        assert_eq!(r.0, 403, "{i} {:?}", r.1);
    }
    assert!(!b.path("d/sub/new.txt").exists());
}

#[tokio::test(flavor = "multi_thread")]
async fn live_view_stop_and_speed_limit() {
    let (a, b) = (Dev::new("PC1").await, Dev::new("B").await);
    a.know(&b).await;
    std::fs::File::create(b.path("film.bin")).unwrap().set_len(60_000_000).unwrap();
    let root = b.share("film.bin").await;
    b.set(json!({"limit": 5_000_000})).await;
    let t = Instant::now();
    let j = a.post("/local/fetch", json!({"peer": b.id(), "root": root, "items": [""], "names": ["film.bin"]})).await.1["id"].as_str().unwrap().to_string();
    let v = b.until("/local/live", |v| v["now"][0]["speed"].as_u64().unwrap_or(0) > 0).await;
    let r = &v["now"][0];
    assert_eq!((r["who"].as_str(), r["item"].as_str(), r["what"].as_str(), r["size"].as_u64()), (Some("PC1"), Some("film.bin"), Some("copy"), Some(60_000_000)));
    assert!(r["path"].as_str().unwrap().ends_with("film.bin"));
    tokio::time::sleep(Duration::from_secs(3)).await;
    let got = b.get("/local/live").await.1["now"][0]["got"].as_u64().unwrap() as f64;
    assert!(got / t.elapsed().as_secs_f64() < 7_500_000.0, "{got} in {:?}", t.elapsed());
    b.post("/local/live", json!({"from": a.id(), "who": "PC1"})).await;
    assert_eq!(a.wait(&j, "error").await["error"], "stopped");
    b.until("/local/live", |v| v["count"] == 0 && v["old"][0]["state"] == "cut").await;
    // The owner lets it go on later, from where it was.
    b.set(json!({"limit": 0})).await;
    tokio::time::sleep(Duration::from_secs(11)).await;
    a.post(&format!("/local/jobs/{j}/retry"), json!({})).await;
    a.wait(&j, "done").await;
    assert_eq!(std::fs::metadata(a.path("in/film.bin")).unwrap().len(), 60_000_000);
    b.until("/local/live", |v| v["count"] == 0 && v["old"][0]["state"] == "done").await;
}

#[tokio::test(flavor = "multi_thread")]
async fn small_pictures_and_opening_without_a_copy() {
    let (a, b) = (Dev::new("A").await, Dev::new("B").await);
    a.know(&b).await;
    std::fs::create_dir(b.path("p")).unwrap();
    image::DynamicImage::new_rgb8(3000, 2000).save(b.path("p/a.jpg")).unwrap();
    std::fs::write(b.path("p/bad.jpg"), "no").unwrap();
    std::fs::write(b.path("p/run.exe"), "MZ").unwrap();
    let root = b.share("p").await;
    for _ in 0..2 {
        let r = a.own.get(a.o(&format!("/x/p/{}/thumb?root={root}&path=a.jpg", b.id()))).send().await.unwrap();
        assert_eq!((r.status().as_u16(), r.headers()["content-type"].to_str().unwrap()), (200, "image/jpeg"));
        let i = image::load_from_memory(&r.bytes().await.unwrap()).unwrap();
        assert_eq!(i.width(), 320);
    }
    for w in ["bad.jpg", "run.exe", "..%2Fdata%2Fdevice.key"] { assert!(a.get(&format!("/x/p/{}/thumb?root={root}&path={w}", b.id())).await.0 >= 400); }
    // Programs are never opened straight from another device.
    for w in ["run.exe", "a.jpg.bat", "x"] { assert_eq!(a.post("/local/fetch", json!({"peer": b.id(), "root": root, "items": [w], "names": [w], "open": true})).await.0, 415, "{w}"); }
}
