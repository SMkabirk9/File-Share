//! Files of another device on this system's clipboard. Nothing is copied until they are pasted;
//! then the other program reads them from here, and this reads them from the network.
use crate::{api, fsx::{self, Entry}, jobs, peers, N};
use axum::http::Method;
use bytes::Bytes;
use futures::StreamExt;
use std::{io::{self, Read}, sync::{atomic::Ordering, Arc}, time::{Duration, Instant}};

pub struct Item { pub rel: String, pub dir: bool, pub size: u64, pub mtime: u64, root: String, src: String }
pub struct Clip { n: N, peer: String, pub items: Vec<Item>, rt: tokio::runtime::Handle }

/// What was chosen in one shared place: its paths and the names to give them.
#[derive(serde::Deserialize)]
pub struct Part { pub root: String, pub items: Vec<String>, pub names: Vec<String> }

/// Asks the other device for everything inside the chosen folders.
pub async fn make(n: &N, peer: &str, parts: Vec<Part>) -> Result<Clip, &'static str> {
    let mut items: Vec<Item> = vec![];
    let mut tops = std::collections::HashSet::new();
    for p in parts {
        for (src, name) in p.items.iter().zip(&p.names) {
            // Two results of one search may have the same name.
            let top = fsx::free_name(std::path::Path::new(&fsx::clean_name(name)), &|x| tops.contains(&x.to_string_lossy().to_lowercase())).to_string_lossy().into_owned();
            tops.insert(top.to_lowercase());
            let (files, dirs) = jobs::tree(n, peer, &p.root, src, &top).await?;
            let rel = |r: &str| fsx::clean_rel(r).to_string_lossy().into_owned();
            items.extend(dirs.iter().map(|d| Item { rel: rel(d), dir: true, size: 0, mtime: 0, root: String::new(), src: String::new() }));
            items.extend(files.into_iter().map(|f| Item { rel: rel(&f.rel), dir: false, size: f.size, mtime: f.mtime, root: p.root.clone(), src: f.src }));
        }
    }
    Ok(Clip { n: n.clone(), peer: peer.into(), items, rt: tokio::runtime::Handle::current() })
}

impl Clip {
    pub fn open(self: &Arc<Self>, i: usize) -> Reader { Reader { c: self.clone(), i, at: 0, rx: None, buf: Bytes::new() } }
}

/// One file, read in order. It asks again from the same place when the connection breaks.
pub struct Reader { c: Arc<Clip>, i: usize, at: u64, rx: Option<tokio::sync::mpsc::Receiver<io::Result<Bytes>>>, buf: Bytes }

impl Reader {
    pub fn size(&self) -> u64 { self.c.items[self.i].size }
    pub fn at(&self) -> u64 { self.at }
    pub fn seek(&mut self, to: u64) { if to != self.at { self.at = to; self.rx = None; self.buf = Bytes::new(); } }

    fn begin(&mut self) {
        let (tx, rx) = tokio::sync::mpsc::channel(8);
        let (c, i, at) = (self.c.clone(), self.i, self.at);
        self.c.rt.spawn(async move {
            c.n.streams.fetch_add(1, Ordering::Relaxed);
            let it = &c.items[i];
            let go = async {
                let r = peers::request(&c.n, &c.peer, Method::GET, &format!("file?root={}&path={}", peers::enc(&it.root), peers::enc(&it.src))).map_err(|_| io::ErrorKind::NotConnected)?
                    .header("x-fz-same", api::etag(&Entry { name: String::new(), dir: false, size: it.size, mtime: it.mtime })).header("range", format!("bytes={at}-"))
                    .send().await.map_err(|_| io::ErrorKind::NotConnected)?;
                if !r.status().is_success() { return Err(if r.status().is_server_error() { io::ErrorKind::NotConnected } else { io::ErrorKind::PermissionDenied }); }
                let mut s = r.bytes_stream();
                loop {
                    match tokio::time::timeout(Duration::from_secs(20), s.next()).await {
                        Ok(Some(Ok(b))) => if tx.send(Ok(b)).await.is_err() { return Ok(()); },
                        Ok(None) => return Ok(()),
                        _ => return Err(io::ErrorKind::NotConnected),
                    }
                }
            };
            if let Err(e) = go.await { let _ = tx.send(Err(e.into())).await; }
            c.n.streams.fetch_sub(1, Ordering::Relaxed);
        });
        self.rx = Some(rx);
    }
}

impl Read for Reader {
    fn read(&mut self, out: &mut [u8]) -> io::Result<usize> {
        let mut lost: Option<Instant> = None;
        while self.buf.is_empty() {
            if self.at >= self.size() || out.is_empty() { return Ok(0); }
            if self.rx.is_none() { self.begin(); }
            match self.rx.as_mut().unwrap().blocking_recv() {
                Some(Ok(b)) => self.buf = b,
                Some(Err(e)) if e.kind() == io::ErrorKind::PermissionDenied => return Err(e),
                _ => {
                    self.rx = None;
                    if lost.get_or_insert_with(Instant::now).elapsed().as_secs() > 30 { return Err(io::ErrorKind::NotConnected.into()); }
                    std::thread::sleep(Duration::from_millis(500));
                }
            }
        }
        let k = out.len().min(self.buf.len());
        out[..k].copy_from_slice(&self.buf.split_to(k));
        self.at += k as u64;
        Ok(k)
    }
}

/// The title inside a PDF, or nothing. Programs put the document's name there when they print.
pub fn pdf_title(b: &[u8]) -> String {
    let Some(i) = b.windows(6).rposition(|w| w == b"/Title") else { return String::new() };
    let mut r = b[i + 6..].iter().copied().skip_while(|c| c.is_ascii_whitespace()).take(2000);
    let mut v = vec![];
    match r.next() {
        Some(b'(') => {
            let mut deep = 0;
            while let Some(c) = r.next() {
                match c {
                    b'\\' => match r.next() {
                        Some(b'n') => v.push(b'\n'), Some(b'r') => v.push(b'\r'), Some(b't') => v.push(b'\t'), Some(b'b') => v.push(8), Some(b'f') => v.push(12),
                        Some(d @ b'0'..=b'7') => { let mut x = (d - b'0') as u32; for _ in 0..2 { match r.clone().next() { Some(d @ b'0'..=b'7') => { x = x * 8 + (d - b'0') as u32; r.next(); } _ => break } } v.push(x as u8); }
                        Some(c) => v.push(c), None => break,
                    },
                    b'(' => { deep += 1; v.push(c); }
                    b')' => { if deep == 0 { break; } deep -= 1; v.push(c); }
                    _ => v.push(c),
                }
            }
        }
        Some(b'<') => { let h: Vec<u8> = r.take_while(|c| *c != b'>').filter(u8::is_ascii_hexdigit).collect(); v = hex::decode(&h[..h.len() & !1]).unwrap_or_default(); }
        _ => {}
    }
    let s = if v.starts_with(&[0xfe, 0xff]) { String::from_utf16_lossy(&v[2..].chunks_exact(2).map(|c| u16::from_be_bytes([c[0], c[1]])).collect::<Vec<_>>()) } else { String::from_utf8(v).unwrap_or_else(|e| e.into_bytes().iter().map(|c| *c as char).collect()) };
    s.chars().filter(|c| !c.is_control() && !r#"\/:*?"<>|"#.contains(*c)).take(100).collect::<String>().trim().to_string()
}

#[cfg(test)]
mod title_tests {
    #[test]
    fn titles() {
        let f = |s: &[u8]| super::pdf_title(s);
        assert_eq!(f(b"<< /Title (Report \\(1\\) a(b).docx) >>"), "Report (1) a(b).docx");
        assert_eq!(f(b"<</Title <FEFF099500200041>>>"), "\u{995} A");
        assert_eq!(f(b"/Title (\\376\\377\\000A\\000B)"), "AB");
        assert_eq!(f(b"nothing"), "");
        assert_eq!(f(b"/Title (never ends"), "never ends");
    }
}
