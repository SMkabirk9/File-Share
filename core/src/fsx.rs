//! What a device shares, and the one place that decides whether a path may be opened.
use crate::{config::*, platform};
use anyhow::{bail, Result};
use serde::{Deserialize, Serialize};
use std::{fs::File, io, path::{Component, Path, PathBuf}, sync::Arc};

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
pub struct Entry {
    #[serde(rename = "n")]
    pub name: String,
    #[serde(rename = "d", default)]
    pub dir: bool,
    #[serde(rename = "s", default)]
    pub size: u64,
    #[serde(rename = "m", default)]
    pub mtime: u64,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct RootInfo {
    pub id: String,
    pub name: String,
    /// drive, usb, home, folder or file
    pub kind: String,
    #[serde(default)]
    pub size: u64,
    #[serde(default)]
    pub free: u64,
}

/// Files that are not on a normal path, such as the ones the Android picker returns.
pub trait External: Send + Sync {
    fn stat(&self, uri: &str, rel: &str) -> io::Result<Entry>;
    fn list(&self, uri: &str, rel: &str) -> io::Result<Vec<Entry>>;
    fn open(&self, uri: &str, rel: &str) -> io::Result<File>;
    /// A small JPEG of a photo or video, when the system can make one.
    fn thumb(&self, _uri: &str, _rel: &str) -> Option<Vec<u8>> { None }
}

#[derive(Clone)]
pub enum Loc {
    Disk { base: PathBuf, full: PathBuf },
    Ext { x: Arc<dyn External>, uri: String, rel: String },
}

pub struct Rules {
    pub show_hidden: bool,
    pub private: Vec<PathBuf>,
    /// Things shared with chosen devices only, when the one who asks is not among them.
    pub barred: Vec<PathBuf>,
}

const SECRET: &[&str] = &["appdata", ".ssh", ".gnupg", ".aws", ".azure", ".kube", "$recycle.bin", "system volume information"];

pub fn split_rel(rel: &str) -> Result<Vec<&str>> {
    let mut out = vec![];
    for p in rel.split('/') {
        if p.is_empty() { continue; }
        if p == "." || p == ".." || p.contains('\0') { bail!("bad path"); }
        if cfg!(windows) && (p.contains('\\') || p.contains(':')) { bail!("bad path"); }
        out.push(p);
    }
    Ok(out)
}

fn is_hidden_name(n: &str) -> bool {
    let l = n.to_lowercase();
    SECRET.contains(&l.as_str()) || (cfg!(unix) && l.starts_with('.')) || l.ends_with(crate::jobs::PART)
}

#[cfg(windows)]
fn hidden_attr(m: &std::fs::Metadata) -> bool {
    use std::os::windows::fs::MetadataExt;
    m.file_attributes() & 0x6 != 0
}
#[cfg(not(windows))]
fn hidden_attr(_: &std::fs::Metadata) -> bool { false }

impl Rules {
    /// A bar counts from its own place downwards. What is shared by itself inside it follows its own choice.
    fn private(&self, base: &Path, full: &Path) -> bool { self.private.iter().any(|p| full.starts_with(p)) || self.barred.iter().any(|p| full.starts_with(p) && p.starts_with(base)) }
    /// May something be put at this place? Looks at the nearest folder that exists. `ok` remembers folders already seen.
    pub fn reach(&self, base: &Path, p: &Path, ok: &mut std::collections::HashSet<PathBuf>) -> bool {
        if !p.exists() && p.parent().is_some_and(|d| ok.contains(d)) { return true; }
        let mut q = p;
        let real = loop { match std::fs::canonicalize(q) { Ok(r) => break r, Err(_) => match q.parent() { Some(d) => q = d, None => return false } } };
        if !self.allowed(base, &real) { return false; }
        if let Some(d) = p.parent() { if q != p { ok.insert(d.into()); } }
        true
    }
    /// True when this folder holds something the one who asks may not even see, so it must not be moved or deleted.
    pub fn holds_hidden(&self, p: &Path) -> bool { self.private.iter().chain(&self.barred).any(|b| b.starts_with(p)) }

    /// Both paths must already be canonical, so links and short names cannot dodge the check.
    fn allowed(&self, base: &Path, full: &Path) -> bool {
        let Ok(rest) = full.strip_prefix(base) else { return false };
        if self.private(base, full) { return false; }
        if self.show_hidden { return true; }
        let mut cur = base.to_path_buf();
        for c in rest.components() {
            let Component::Normal(n) = c else { return false };
            cur.push(n);
            if is_hidden_name(&n.to_string_lossy()) { return false; }
            if let Ok(m) = std::fs::symlink_metadata(&cur) { if hidden_attr(&m) { return false; } }
        }
        true
    }
}

fn gone() -> io::Error { io::Error::new(io::ErrorKind::NotFound, "not found") }

fn entry(name: String, m: &std::fs::Metadata) -> Entry {
    Entry { name, dir: m.is_dir(), size: if m.is_dir() { 0 } else { m.len() }, mtime: mtime(m) }
}
pub fn mtime(m: &std::fs::Metadata) -> u64 {
    m.modified().ok().and_then(|t| t.duration_since(std::time::UNIX_EPOCH).ok()).map(|d| d.as_secs()).unwrap_or(0)
}

impl Loc {
    pub fn disk(root: &Path, rel: &str, rules: &Rules) -> Result<Loc> {
        let base = std::fs::canonicalize(root)?;
        let mut p = base.clone();
        for c in split_rel(rel)? { p.push(c); }
        let full = std::fs::canonicalize(&p)?;
        if !rules.allowed(&base, &full) { bail!(gone()); }
        Ok(Loc::Disk { base, full })
    }
    /// Where it is on this device, for the history. Android's own addresses mean nothing to a person.
    pub fn place(&self) -> Vec<String> { match self { Loc::Disk { full, .. } => vec![plain(full)], _ => vec![] } }
    pub fn stat(&self) -> io::Result<Entry> {
        match self {
            Loc::Disk { full, .. } => {
                let m = std::fs::metadata(full)?;
                Ok(entry(full.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default(), &m))
            }
            Loc::Ext { x, uri, rel } => x.stat(uri, rel),
        }
    }
    pub fn open(&self) -> io::Result<File> {
        match self { Loc::Disk { full, .. } => File::open(full), Loc::Ext { x, uri, rel } => x.open(uri, rel) }
    }
    pub fn list(&self, rules: &Rules) -> io::Result<Vec<Entry>> {
        let mut v = match self {
            Loc::Disk { base, full } => {
                let mut v = vec![];
                for e in std::fs::read_dir(full)?.flatten() {
                    let name = match e.file_name().into_string() { Ok(n) => n, Err(_) => continue };
                    if !rules.show_hidden && is_hidden_name(&name) { continue; }
                    let Ok(mut m) = e.metadata() else { continue };
                    if !rules.show_hidden && hidden_attr(&m) { continue; }
                    let p = e.path();
                    if rules.private(base, &p) { continue; }
                    if m.file_type().is_symlink() {
                        // Follow a link only when its target is itself shared.
                        let Ok(t) = std::fs::canonicalize(&p) else { continue };
                        if !rules.allowed(base, &t) { continue; }
                        m = match std::fs::metadata(&t) { Ok(m) => m, Err(_) => continue };
                    }
                    v.push(entry(name, &m));
                }
                v
            }
            Loc::Ext { x, uri, rel } => x.list(uri, rel)?,
        };
        v.sort_by_cached_key(|e| (!e.dir, e.name.to_lowercase()));
        Ok(v)
    }
    pub fn child(&self, name: &str, rules: &Rules) -> Option<Loc> {
        match self {
            Loc::Disk { base, full } => {
                let f = std::fs::canonicalize(full.join(name)).ok()?;
                rules.allowed(base, &f).then(|| Loc::Disk { base: base.clone(), full: f })
            }
            Loc::Ext { x, uri, rel } => Some(Loc::Ext { x: x.clone(), uri: uri.clone(), rel: join(rel, name) }),
        }
    }
    /// Depth-first walk. The callback gets paths that start with the item's own name; false stops it.
    pub fn walk(&self, name: &str, rules: &Rules, f: &mut dyn FnMut(&str, &Loc, &Entry) -> bool) -> io::Result<bool> {
        self.walk_at(name, rules, f, 0)
    }
    fn walk_at(&self, at: &str, rules: &Rules, f: &mut dyn FnMut(&str, &Loc, &Entry) -> bool, depth: u32) -> io::Result<bool> {
        let me = self.stat()?;
        if !f(at, self, &me) { return Ok(false); }
        if me.dir && depth < 64 {
            // A folder that refuses to open is skipped, not fatal.
            for e in self.list(rules).unwrap_or_default() {
                let Some(c) = self.child(&e.name, rules) else { continue };
                // A link to a folder is not entered: links can form endless circles.
                if let (Loc::Disk { full: a, .. }, Loc::Disk { full: b, .. }) = (self, &c) { if e.dir && b.parent() != Some(a.as_path()) { continue; } }
                if e.dir { if !c.walk_at(&join(at, &e.name), rules, f, depth + 1).unwrap_or(true) { return Ok(false); } }
                else if !f(&join(at, &e.name), &c, &e) { return Ok(false); }
            }
        }
        Ok(true)
    }
}

pub fn join(a: &str, b: &str) -> String {
    if a.is_empty() { b.into() } else if b.is_empty() { a.into() } else { format!("{a}/{b}") }
}

/// The roots other devices see for the current mode.
pub fn roots(c: &Config, phone: bool, x: &Option<Arc<dyn External>>, sees: &dyn Fn(&Share) -> bool) -> Vec<(RootInfo, String)> {
    if !c.sharing { return vec![]; }
    let full = !phone && matches!(c.mode, Mode::Open | Mode::Password);
    let mut v = vec![];
    if full {
        if let Some(h) = platform::home() {
            v.push((RootInfo { id: "home".into(), name: h.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or("Home".into()), kind: "home".into(), size: 0, free: 0 }, h.display().to_string()));
        }
    }
    if full || (!phone && c.mode == Mode::Limited) {
        for d in platform::drives() {
            if !full && !(d.usb && c.usb_shared.contains(&d.serial)) { continue; }
            v.push((RootInfo { id: format!("drive-{}", d.serial), name: d.name, kind: if d.usb { "usb" } else { "drive" }.into(), size: d.size, free: d.free }, d.path));
        }
    }
    if full || phone || c.mode == Mode::Limited {
        for s in c.shares.iter().filter(|s| sees(s)) {
            // A folder that was deleted, or a drive that was pulled out, is simply not listed.
            let ok = if s.path.contains("://") { x.is_some() } else { Path::new(&s.path).exists() };
            if ok { v.push((RootInfo { id: s.id.clone(), name: s.name.clone(), kind: if s.dir { "folder" } else { "file" }.into(), size: 0, free: 0 }, s.path.clone())); }
        }
    }
    v
}

/// A path as people write it, without the \\?\ that Windows puts in front of a resolved one.
pub fn plain(p: &Path) -> String {
    let s = p.display().to_string();
    match s.strip_prefix(r"\\?\UNC\") { Some(r) => format!(r"\\{r}"), None => s.strip_prefix(r"\\?\").map(Into::into).unwrap_or(s) }
}

/// A name from another device, made safe to create here.
pub fn clean_name(n: &str) -> String {
    let mut s: String = n.chars().map(|c| match c {
        '/' | '\\' | ':' | '*' | '?' | '"' | '<' | '>' | '|' => '_',
        c if c.is_control() => '_',
        c => c,
    }).collect();
    while s.ends_with('.') || s.ends_with(' ') { s.pop(); }
    let stem = s.split('.').next().unwrap_or("").trim_end().to_uppercase();
    let dev = matches!(stem.as_str(), "CON" | "PRN" | "AUX" | "NUL")
        || (stem.len() == 4 && (stem.starts_with("COM") || stem.starts_with("LPT")) && stem.as_bytes()[3].is_ascii_digit());
    if s.is_empty() || dev { s.insert(0, '_'); }
    // File systems stop at 255 units; keep the extension.
    if s.encode_utf16().count() > 240 || s.len() > 240 {
        let ext = Path::new(&s).extension().map(|e| format!(".{}", e.to_string_lossy())).filter(|e| e.len() < 20).unwrap_or_default();
        let mut cut = 240 - ext.len();
        while !s.is_char_boundary(cut) { cut -= 1; }
        s.truncate(cut);
        s = s.trim_end().to_string() + &ext;
    }
    s
}

pub fn clean_rel(rel: &str) -> PathBuf {
    rel.split('/').filter(|p| !p.is_empty() && *p != ".").map(clean_name).collect()
}

/// "a.txt" becomes "a (2).txt" when the first name is taken.
pub fn free_name(p: &Path, taken: &dyn Fn(&Path) -> bool) -> PathBuf {
    if !taken(p) { return p.into(); }
    let stem = p.file_stem().unwrap_or_default().to_string_lossy().into_owned();
    let ext = p.extension().map(|e| format!(".{}", e.to_string_lossy())).unwrap_or_default();
    (2..).map(|i| p.with_file_name(format!("{stem} ({i}){ext}"))).find(|q| !taken(q)).unwrap()
}

#[cfg(test)]
mod tests {
    use super::*;
    fn rules() -> Rules { Rules { show_hidden: false, private: vec![], barred: vec![] } }

    #[test]
    fn stays_inside_the_share() {
        let t = tempfile::tempdir().unwrap();
        let s = t.path().join("share");
        std::fs::create_dir_all(s.join("ok/AppData")).unwrap();
        std::fs::write(s.join("ok/a.txt"), "a").unwrap();
        std::fs::write(s.join("ok/AppData/cookies"), "x").unwrap();
        std::fs::write(t.path().join("secret.txt"), "s").unwrap();
        assert!(Loc::disk(&s, "ok/a.txt", &rules()).is_ok());
        for bad in ["../secret.txt", "ok/../../secret.txt", "ok/AppData", "ok/AppData/cookies", "ok/appdata/cookies", "nope"] {
            assert!(Loc::disk(&s, bad, &rules()).is_err(), "{bad}");
        }
        #[cfg(unix)]
        {
            std::os::unix::fs::symlink(t.path().join("secret.txt"), s.join("ok/link")).unwrap();
            std::os::unix::fs::symlink(s.join("ok/AppData/cookies"), s.join("ok/link2")).unwrap();
            assert!(Loc::disk(&s, "ok/link", &rules()).is_err());
            assert!(Loc::disk(&s, "ok/link2", &rules()).is_err());
        }
        let names: Vec<_> = Loc::disk(&s, "ok", &rules()).unwrap().list(&rules()).unwrap().into_iter().map(|e| e.name).collect();
        assert_eq!(names, ["a.txt"]);
        let open = Rules { show_hidden: true, private: vec![std::fs::canonicalize(s.join("ok/AppData")).unwrap()], barred: vec![] };
        assert!(Loc::disk(&s, "ok/AppData/cookies", &open).is_err());
    }

    #[test]
    fn names_from_outside_are_safe() {
        assert_eq!(clean_name("a:b?.txt"), "a_b_.txt");
        assert_eq!(clean_name("con.txt"), "_con.txt");
        assert_eq!(clean_name("COM1"), "_COM1");
        assert_eq!(clean_name("hello. . "), "hello");
        assert_eq!(clean_name(".."), "_");
        assert_eq!(clean_name("ছবি ও গান.mp3"), "ছবি ও গান.mp3");
        let long = clean_name(&("ক".repeat(300) + ".jpeg"));
        assert!(long.len() <= 240 && long.ends_with(".jpeg"));
        assert_eq!(clean_rel("../../etc//passwd"), PathBuf::from("_/_/etc/passwd"));
    }

    #[test]
    fn numbered_names() {
        let t = |p: &Path| ["a.txt", "a (2).txt"].contains(&p.to_str().unwrap());
        assert_eq!(free_name(Path::new("a.txt"), &t), PathBuf::from("a (3).txt"));
    }
}
