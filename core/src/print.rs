//! Shared printers. A print job is a file plus a few choices; the PC that owns the printer
//! turns the file into pages, so the sender needs no printer driver.
use crate::{config::*, platform, server::{err, Caller, Kind, Res}, Node, N};
use anyhow::{bail, Context, Result};
use axum::{extract::{Path as P, Query, Request, State}, response::IntoResponse, Extension, Json};
use futures::StreamExt;
use serde::{Deserialize, Serialize};
use serde_json::json;
use std::{path::{Path, PathBuf}, sync::{atomic::Ordering, Arc}, time::{Duration, Instant}};

#[derive(Clone, Debug, Serialize, Deserialize, Default)]
pub struct Printer {
    pub name: String,
    /// Prints to a file, not on paper.
    #[serde(rename = "virtual")]
    pub fake: bool,
    pub offline: bool,
    pub default: bool,
    pub color: bool,
    pub duplex: bool,
}

#[derive(Clone, Debug, Deserialize)]
#[serde(default)]
pub struct Opts { pub name: String, pub printer: String, #[serde(deserialize_with = "num")] pub copies: u16, pub duplex: String, pub color: String, pub paper: String, pub orient: String, pub pages: String, pub scale: String }
impl Default for Opts { fn default() -> Self { Opts { name: "file".into(), printer: String::new(), copies: 1, duplex: "none".into(), color: "auto".into(), paper: "A4".into(), orient: "auto".into(), pages: String::new(), scale: "fit".into() } } }
fn num<'de, D: serde::Deserializer<'de>>(d: D) -> Result<u16, D::Error> { Ok(String::deserialize(d)?.parse::<u16>().unwrap_or(1).clamp(1, 99)) }

#[derive(Clone, Serialize)]
pub struct Job { pub id: String, pub name: String, pub who: String, #[serde(skip)] pub from: String, pub printer: String, pub state: String, pub error: String, pub at: u64, #[serde(skip)] pub t: Instant2 }
#[derive(Clone)]
pub struct Instant2(pub Instant);

pub const KINDS: &[&str] = &["pdf", "jpg", "jpeg", "png", "webp", "bmp", "gif", "txt", "log", "csv", "doc", "docx", "odt", "rtf", "xls", "xlsx", "ods", "ppt", "pptx", "odp"];
fn ext(n: &str) -> String { Path::new(n).extension().map(|e| e.to_string_lossy().to_lowercase()).unwrap_or_default() }

/// "1-3,5" as page numbers counted from zero, kept inside the document.
pub fn pages(spec: &str, count: usize) -> Vec<usize> {
    let mut v = vec![];
    for p in spec.split(',').map(str::trim).filter(|p| !p.is_empty()) {
        let (a, b) = p.split_once('-').map(|(a, b)| (a.trim(), b.trim())).unwrap_or((p, p));
        let a = if a.is_empty() { Some(1) } else { a.parse::<usize>().ok() };
        let b = if b.is_empty() { Some(count) } else { b.parse::<usize>().ok() };
        if let (Some(a), Some(b)) = (a, b) { for i in a.max(1)..=b.min(count) { if !v.contains(&(i - 1)) { v.push(i - 1); } } }
    }
    if spec.trim().is_empty() { (0..count).collect() } else { v }
}

pub async fn shared(State(n): State<N>) -> Res {
    let on = n.cfg.read().printers.clone();
    if on.is_empty() { return Ok(Json(json!([])).into_response()); }
    let v = tokio::task::spawn_blocking(installed).await.map_err(|_| err(500, "io"))?;
    Ok(Json(v.into_iter().filter(|p| on.contains(&p.name)).collect::<Vec<_>>()).into_response())
}

pub async fn accept(State(n): State<N>, Extension(c): Extension<Caller>, Query(o): Query<Opts>, q: Request) -> Res {
    if !n.cfg.read().printers.contains(&o.printer) { return Err(err(404, "no_printer")); }
    let e = ext(&o.name);
    if !KINDS.contains(&e.as_str()) { return Err(err(415, "kind")); }
    {
        let m = n.prints.lock();
        if m.values().filter(|j| !matches!(j.state.as_str(), "done" | "error" | "cancelled")).count() >= 50 { return Err(err(429, "busy")); }
    }
    let id = rand_id(8);
    let dir = n.dir.join("print");
    std::fs::create_dir_all(&dir)?;
    let file = dir.join(format!("{id}.{e}"));
    let busy = Live::new(&n);
    if let Err(x) = crate::jobs::pump(q.into_body().into_data_stream().map(|r| r.map_err(anyhow::Error::from)), &file, 0, 1 << 30, None, |_| true).await { let _ = std::fs::remove_file(&file); return Err(x.into()); }
    let name: String = o.name.chars().filter(|c| !c.is_control()).take(120).collect();
    let j = Job { id: id.clone(), name: name.clone(), who: c.name.clone(), from: c.id.clone(), printer: o.printer.clone(), state: "queued".into(), error: String::new(), at: now(), t: Instant2(Instant::now()) };
    { let mut m = n.prints.lock(); m.retain(|_, j| j.t.0.elapsed().as_secs() < 3600 || !matches!(j.state.as_str(), "done" | "error" | "cancelled")); m.insert(id.clone(), j); }
    n.note(&c.name, "print", &name);
    n.emit(json!({"t":"prints"}));
    let (m, i) = (n.clone(), id.clone());
    tokio::spawn(async move {
        let _busy = busy;
        // One at a time, in the order they came.
        let _turn = m.print_lock.lock().await;
        if m.prints.lock().get(&i).map(|j| j.state == "cancelled").unwrap_or(true) { let _ = std::fs::remove_file(&file); return; }
        let (m2, i2, f2) = (m.clone(), i.clone(), file.clone());
        let r = tokio::task::spawn_blocking(move || work(&m2, &i2, &f2, &o)).await.unwrap_or_else(|_| Err(anyhow::anyhow!("failed")));
        let _ = std::fs::remove_file(&file);
        let _ = std::fs::remove_file(file.with_extension("out.pdf"));
        match r { Ok(()) => step(&m, &i, "done", ""), Err(e) => step(&m, &i, "error", &format!("{e:#}")) }
    });
    Ok(Json(json!({"id": id})).into_response())
}

struct Live(N);
impl Live { fn new(n: &N) -> Live { n.streams.fetch_add(1, Ordering::Relaxed); Live(n.clone()) } }
impl Drop for Live { fn drop(&mut self) { self.0.streams.fetch_sub(1, Ordering::Relaxed); } }

fn step(n: &Node, id: &str, s: &str, e: &str) {
    if let Some(j) = n.prints.lock().get_mut(id) { j.state = s.into(); j.error = e.into(); }
    n.emit(json!({"t":"prints"}));
}

fn work(n: &Arc<Node>, id: &str, f: &Path, o: &Opts) -> Result<()> {
    let e = ext(&o.name);
    let file = match e.as_str() {
        "doc" | "docx" | "odt" | "rtf" | "xls" | "xlsx" | "ods" | "ppt" | "pptx" | "odp" => { step(n, id, "converting", ""); to_pdf(f, &e)? }
        _ => f.to_path_buf(),
    };
    step(n, id, "printing", "");
    sys::print(&file, o)
}

fn soffice() -> Option<PathBuf> {
    let mut v: Vec<PathBuf> = vec![];
    if cfg!(windows) { for k in ["ProgramFiles", "ProgramFiles(x86)"] { if let Some(p) = std::env::var_os(k) { v.push(Path::new(&p).join("LibreOffice/program/soffice.exe")); } } }
    else { v.push("/usr/bin/soffice".into()); }
    v.into_iter().find(|p| p.exists())
}

/// Office files go through the office program that is installed on this PC.
fn to_pdf(f: &Path, e: &str) -> Result<PathBuf> {
    let out = f.with_extension("out.pdf");
    #[cfg(windows)]
    {
        let (i, o) = (f.display().to_string().replace('\'', "''"), out.display().to_string().replace('\'', "''"));
        let s = match e {
            "doc" | "docx" | "rtf" | "odt" => format!("$a=New-Object -ComObject Word.Application;$a.Visible=$false;$a.DisplayAlerts=0;$a.AutomationSecurity=3;try{{$d=$a.Documents.Open('{i}',$false,$true);$d.ExportAsFixedFormat('{o}',17);$d.Close($false)}}finally{{$a.Quit()}}"),
            "xls" | "xlsx" | "ods" => format!("$a=New-Object -ComObject Excel.Application;$a.Visible=$false;$a.DisplayAlerts=$false;$a.AutomationSecurity=3;try{{$d=$a.Workbooks.Open('{i}',0,$true);$d.ExportAsFixedFormat(0,'{o}');$d.Close($false)}}finally{{$a.Quit()}}"),
            _ => format!("$a=New-Object -ComObject PowerPoint.Application;$a.AutomationSecurity=3;try{{$d=$a.Presentations.Open('{i}',-1,0,0);$d.SaveAs('{o}',32);$d.Close()}}finally{{$a.Quit()}}"),
        };
        let mut c = platform::hidden("powershell.exe");
        c.args(["-NoProfile", "-NonInteractive", "-ExecutionPolicy", "Bypass", "-Command", &format!("$ErrorActionPreference='Stop';{s}")]);
        let _ = wait(c, 120);
        if out.exists() { return Ok(out); }
    }
    let _ = e;
    let Some(so) = soffice() else { bail!("no_office") };
    let dir = f.parent().unwrap().join(format!("{}-conv", f.file_stem().unwrap().to_string_lossy()));
    let mut c = platform::hidden(&so.display().to_string());
    c.arg("--headless").arg("--norestore").arg("--convert-to").arg("pdf").arg("--outdir").arg(&dir).arg(f);
    let r = wait(c, 180);
    let made = dir.join(f.file_stem().unwrap()).with_extension("pdf");
    let ok = made.exists() && std::fs::rename(&made, &out).is_ok();
    let _ = std::fs::remove_dir_all(&dir);
    r?;
    if !ok { bail!("convert_failed"); }
    Ok(out)
}

fn wait(mut c: std::process::Command, secs: u64) -> Result<()> {
    let mut p = c.stdin(std::process::Stdio::null()).stdout(std::process::Stdio::null()).stderr(std::process::Stdio::null()).spawn().context("start")?;
    let t = Instant::now();
    loop {
        if let Some(s) = p.try_wait()? { if s.success() { return Ok(()); } bail!("convert_failed"); }
        if t.elapsed().as_secs() > secs { let _ = p.kill(); bail!("convert_slow"); }
        std::thread::sleep(Duration::from_millis(100));
    }
}

pub async fn status(State(n): State<N>, Extension(c): Extension<Caller>, P(id): P<String>) -> Res {
    let m = n.prints.lock();
    let j = m.get(&id).filter(|j| j.from == c.id || c.kind == Kind::Owner).ok_or(err(404, "not_found"))?;
    Ok(Json(j.clone()).into_response())
}

pub async fn cancel(State(n): State<N>, Extension(c): Extension<Caller>, P(id): P<String>) -> Res {
    {
        let mut m = n.prints.lock();
        let j = m.get_mut(&id).filter(|j| j.from == c.id || c.kind == Kind::Owner).ok_or(err(404, "not_found"))?;
        if j.state != "queued" { return Err(err(409, "started")); }
        j.state = "cancelled".into();
    }
    n.emit(json!({"t":"prints"}));
    Ok(Json(json!({"ok": true})).into_response())
}

/// Filezy's own printer only leads to the others, so it is never one of them.
pub fn installed() -> Vec<Printer> { let mut v = sys::list(); v.retain(|p| p.name != "Filezy"); v }

/// A picture, upright, with its transparent parts white, as rows of blue-green-red.
#[cfg_attr(not(windows), allow(dead_code))]
fn picture(f: &Path) -> Result<(i32, i32, Vec<u8>)> {
    use image::{DynamicImage, ImageDecoder, ImageReader};
    let mut r = ImageReader::open(f)?.with_guessed_format()?;
    let mut lim = image::Limits::default();
    lim.max_alloc = Some(1 << 30);
    r.limits(lim);
    let mut d = r.into_decoder()?;
    let o = d.orientation()?;
    let mut i = DynamicImage::from_decoder(d)?;
    i.apply_orientation(o);
    // Paper cannot show more than this; huge photos would only slow the printer down.
    if i.width().max(i.height()) > 7000 { i = i.resize(7000, 7000, image::imageops::FilterType::Triangle); }
    let i = i.to_rgba8();
    let (w, h) = i.dimensions();
    let stride = (w as usize * 3 + 3) & !3;
    let mut b = vec![255u8; stride * h as usize];
    for (x, y, p) in i.enumerate_pixels() {
        let a = p[3] as u32;
        let k = y as usize * stride + x as usize * 3;
        for c in 0..3 { b[k + c] = ((p[2 - c] as u32 * a + 255 * (255 - a)) / 255) as u8; }
    }
    Ok((w as i32, h as i32, b))
}

#[cfg(not(windows))]
mod sys {
    //! CUPS, used for tests on Linux. Android never shares printers.
    use super::*;
    pub fn list() -> Vec<Printer> {
        let o = std::process::Command::new("lpstat").arg("-e").output();
        o.map(|o| String::from_utf8_lossy(&o.stdout).lines().map(|l| Printer { name: l.trim().into(), color: true, duplex: true, ..Default::default() }).collect()).unwrap_or_default()
    }
    pub fn print(f: &Path, o: &Opts) -> Result<()> {
        let mut c = std::process::Command::new("lp");
        c.args(["-d", &o.printer, "-n", &o.copies.to_string(), "-t", &o.name, "-o", &format!("media={}", o.paper)]);
        if !o.pages.is_empty() { c.args(["-P", &o.pages]); }
        let r = c.arg("--").arg(f).output()?;
        if !r.status.success() { bail!("{}", String::from_utf8_lossy(&r.stderr).trim()); }
        Ok(())
    }
}

#[cfg(windows)]
mod sys {
    use super::*;
    use crate::platform::wide;
    use std::{ffi::c_void, ptr::null};
    use windows::{core::{PCWSTR, PWSTR}, Win32::{Foundation::{HANDLE, HWND, RECT}, Graphics::{Gdi::*, Printing::*}, Storage::Xps::*}};

    fn text(p: PWSTR) -> String { if p.is_null() { String::new() } else { unsafe { p.to_string() }.unwrap_or_default() } }

    pub fn list() -> Vec<Printer> {
        let mut out = vec![];
        unsafe {
            let (mut need, mut n) = (0u32, 0u32);
            let fl = PRINTER_ENUM_LOCAL | PRINTER_ENUM_CONNECTIONS;
            let _ = EnumPrintersW(fl, PCWSTR::null(), 2, None, &mut need, &mut n);
            if need == 0 { return out; }
            // Eight-byte cells keep the records inside aligned.
            let mut buf = vec![0u64; need as usize / 8 + 1];
            let b = std::slice::from_raw_parts_mut(buf.as_mut_ptr() as *mut u8, need as usize);
            if EnumPrintersW(fl, PCWSTR::null(), 2, Some(b), &mut need, &mut n).is_err() { return out; }
            let mut def = [0u16; 512];
            let mut dl = 512u32;
            let def = if GetDefaultPrinterW(PWSTR(def.as_mut_ptr()), &mut dl).as_bool() { String::from_utf16_lossy(&def[..(dl as usize).saturating_sub(1)]) } else { String::new() };
            for i in std::slice::from_raw_parts(buf.as_ptr() as *const PRINTER_INFO_2W, n as usize) {
                let (name, port, drv) = (text(i.pPrinterName), text(i.pPortName), text(i.pDriverName));
                let l = format!("{name} {port} {drv}").to_lowercase();
                let fake = ["portprompt", "print to pdf", "xps document", "onenote", "fax", "nul:", "pdfcreator", "anydesk"].iter().any(|k| l.contains(k));
                let (np, pp) = (wide(&name), wide(&port));
                let cap = |c| DeviceCapabilitiesW(PCWSTR(np.as_ptr()), PCWSTR(pp.as_ptr()), c, PWSTR::null(), None);
                out.push(Printer { fake, offline: i.Attributes & 0x400 != 0 || i.Status & 0x80 != 0, default: name == def, color: cap(DC_COLORDEVICE) == 1, duplex: cap(DC_DUPLEX) == 1, name });
            }
        }
        out.sort_by_key(|p| (p.fake, !p.default, p.name.to_lowercase()));
        out
    }

    struct Dc(HDC);
    impl Drop for Dc { fn drop(&mut self) { unsafe { let _ = DeleteDC(self.0); } } }

    /// The printer's own settings record, with the caller's choices put in.
    fn devmode(o: &Opts, landscape: Option<bool>) -> Result<Vec<u64>> {
        unsafe {
            let w = wide(&o.printer);
            let mut h = HANDLE::default();
            OpenPrinterW(PCWSTR(w.as_ptr()), &mut h, None).context("no_printer")?;
            let r = (|| {
                let n = DocumentPropertiesW(HWND::default(), h, PCWSTR(w.as_ptr()), None, None, 0);
                if n <= 0 { bail!("printer settings"); }
                let mut v = vec![0u64; n as usize / 8 + 2];
                let d = v.as_mut_ptr() as *mut DEVMODEW;
                if DocumentPropertiesW(HWND::default(), h, PCWSTR(w.as_ptr()), Some(d), None, DM_OUT_BUFFER.0) < 0 { bail!("printer settings"); }
                let m = &mut *d;
                let s = &mut m.Anonymous1.Anonymous1;
                s.dmCopies = o.copies as i16;
                s.dmPaperSize = match o.paper.as_str() { "A3" => 8, "A5" => 11, "Letter" => 1, "Legal" => 5, _ => 9 };
                m.dmFields |= DM_COPIES | DM_PAPERSIZE;
                m.dmFields &= !(DM_PAPERLENGTH | DM_PAPERWIDTH);
                if let Some(l) = landscape { s.dmOrientation = if l { 2 } else { 1 }; m.dmFields |= DM_ORIENTATION; }
                m.dmDuplex = DEVMODE_DUPLEX(match o.duplex.as_str() { "long" => 2, "short" => 3, _ => 1 });
                m.dmFields |= DM_DUPLEX;
                if o.color != "auto" { m.dmColor = DEVMODE_COLOR(if o.color == "gray" { 1 } else { 2 }); m.dmFields |= DM_COLOR; }
                m.dmCollate = DEVMODE_COLLATE(1);
                m.dmFields |= DM_COLLATE;
                // The driver checks the record and corrects what the printer cannot do.
                DocumentPropertiesW(HWND::default(), h, PCWSTR(w.as_ptr()), Some(d), Some(d), (DM_IN_BUFFER | DM_OUT_BUFFER).0);
                Ok(v)
            })();
            let _ = ClosePrinter(h);
            r
        }
    }

    pub fn print(f: &Path, o: &Opts) -> Result<()> {
        let e = ext(&f.display().to_string());
        match e.as_str() {
            "pdf" => pdf(f, o),
            "txt" | "log" | "csv" => {
                let dc = open(o, Some(o.orient == "landscape"))?;
                doc(&dc, o, |dc| plain(dc, f))
            }
            _ => {
                let (w, h, b) = picture(f).context("bad_file")?;
                let land = match o.orient.as_str() { "portrait" => false, "landscape" => true, _ => w > h };
                let dc = open(o, Some(land))?;
                doc(&dc, o, |dc| unsafe {
                    let (pw, ph) = (GetDeviceCaps(dc, HORZRES), GetDeviceCaps(dc, VERTRES));
                    let k = (pw as f64 / w as f64).min(ph as f64 / h as f64);
                    let (dw, dh) = ((w as f64 * k) as i32, (h as f64 * k) as i32);
                    let bi = BITMAPINFO { bmiHeader: BITMAPINFOHEADER { biSize: 40, biWidth: w, biHeight: -h, biPlanes: 1, biBitCount: 24, biCompression: 0, ..Default::default() }, ..Default::default() };
                    if StartPage(dc) <= 0 { bail!("page"); }
                    SetStretchBltMode(dc, HALFTONE);
                    let r = StretchDIBits(dc, (pw - dw) / 2, (ph - dh) / 2, dw, dh, 0, 0, w, h, Some(b.as_ptr() as _), &bi, DIB_RGB_COLORS, SRCCOPY);
                    if EndPage(dc) <= 0 || r == 0 { bail!("page"); }
                    Ok(())
                })
            }
        }
    }

    fn open(o: &Opts, land: Option<bool>) -> Result<Dc> {
        let dm = devmode(o, land)?;
        let w = wide(&o.printer);
        let dc = unsafe { CreateDCW(PCWSTR::null(), PCWSTR(w.as_ptr()), PCWSTR::null(), Some(dm.as_ptr() as _)) };
        if dc.is_invalid() { bail!("no_printer"); }
        Ok(Dc(dc))
    }

    fn doc(dc: &Dc, o: &Opts, f: impl FnOnce(HDC) -> Result<()>) -> Result<()> {
        unsafe {
            let n = wide(&format!("Filezy - {}", o.name));
            let di = DOCINFOW { cbSize: std::mem::size_of::<DOCINFOW>() as i32, lpszDocName: PCWSTR(n.as_ptr()), ..Default::default() };
            if StartDocW(dc.0, &di) <= 0 { bail!("printer refused the job"); }
            match f(dc.0) { Ok(()) => { if EndDoc(dc.0) <= 0 { bail!("printer refused the job"); } Ok(()) } Err(e) => { AbortDoc(dc.0); Err(e) } }
        }
    }

    fn plain(dc: HDC, f: &Path) -> Result<()> {
        let raw = std::fs::read(f)?;
        let s = match raw.as_slice() {
            [0xFF, 0xFE, r @ ..] => String::from_utf16_lossy(&r.chunks_exact(2).map(|c| u16::from_le_bytes([c[0], c[1]])).collect::<Vec<_>>()),
            [0xEF, 0xBB, 0xBF, r @ ..] => String::from_utf8_lossy(r).into(),
            r => String::from_utf8_lossy(r).into(),
        };
        unsafe {
            let (dx, dy, pw, ph) = (GetDeviceCaps(dc, LOGPIXELSX), GetDeviceCaps(dc, LOGPIXELSY), GetDeviceCaps(dc, HORZRES), GetDeviceCaps(dc, VERTRES));
            let face = wide("Nirmala UI");
            let font = CreateFontW(-(10 * dy / 72), 0, 0, 0, 400, 0, 0, 0, 1, 0, 0, 0, 0, PCWSTR(face.as_ptr()));
            let (mx, my) = (dx / 2, dy / 2);
            let fmt = DT_NOPREFIX | DT_WORDBREAK | DT_EXPANDTABS | DT_EDITCONTROL;
            let mut y = ph;
            let mut open = false;
            for line in s.replace('\r', "").split('\n') {
                // Very long lines are cut in pieces so that each fits on a page.
                let cs: Vec<char> = if line.is_empty() { vec![' '] } else { line.chars().collect() };
                for c in cs.chunks(2000) {
                    let mut w: Vec<u16> = c.iter().collect::<String>().encode_utf16().collect();
                    let mut r = RECT { left: mx, top: 0, right: pw - mx, bottom: 0 };
                    if open { SelectObject(dc, font); }
                    let h = DrawTextW(dc, &mut w, &mut r, fmt | DT_CALCRECT);
                    if y + h > ph - my {
                        if open { EndPage(dc); }
                        if StartPage(dc) <= 0 { bail!("page"); }
                        open = true;
                        SelectObject(dc, font);
                        y = my;
                    }
                    let mut r = RECT { left: mx, top: y, right: pw - mx, bottom: ph - my };
                    let h = DrawTextW(dc, &mut w, &mut r, fmt);
                    y += h.max(1);
                }
            }
            if open { EndPage(dc); }
            let _ = DeleteObject(font);
        }
        Ok(())
    }

    type Load = unsafe extern "C" fn(*const c_void, i32, *const i8) -> *mut c_void;
    type Page = unsafe extern "C" fn(*mut c_void, i32) -> *mut c_void;
    type Size = unsafe extern "C" fn(*mut c_void) -> f64;
    type Draw = unsafe extern "C" fn(*mut c_void, *mut c_void, i32, i32, i32, i32, i32, i32);
    type Close = unsafe extern "C" fn(*mut c_void);

    fn pdfium() -> Result<&'static libloading::Library> {
        static L: std::sync::OnceLock<Option<libloading::Library>> = std::sync::OnceLock::new();
        L.get_or_init(|| unsafe {
            // Only the copy that was installed with the program, never one found elsewhere.
            let l = libloading::Library::new(std::env::current_exe().ok()?.parent()?.join("pdfium.dll")).ok()?;
            l.get::<unsafe extern "C" fn()>(b"FPDF_InitLibrary").ok()?();
            Some(l)
        }).as_ref().context("pdfium.dll is missing")
    }

    fn pdf(f: &Path, o: &Opts) -> Result<()> {
        let l = pdfium()?;
        let data = std::fs::read(f)?;
        unsafe {
            let load = l.get::<Load>(b"FPDF_LoadMemDocument")?;
            let count = l.get::<unsafe extern "C" fn(*mut c_void) -> i32>(b"FPDF_GetPageCount")?;
            let last = l.get::<unsafe extern "C" fn() -> u32>(b"FPDF_GetLastError")?;
            let page = l.get::<Page>(b"FPDF_LoadPage")?;
            let (pw, ph) = (l.get::<Size>(b"FPDF_GetPageWidth")?, l.get::<Size>(b"FPDF_GetPageHeight")?);
            let draw = l.get::<Draw>(b"FPDF_RenderPage")?;
            let (cp, cd) = (l.get::<Close>(b"FPDF_ClosePage")?, l.get::<Close>(b"FPDF_CloseDocument")?);
            let d = load(data.as_ptr() as _, data.len() as i32, null());
            if d.is_null() { bail!(if last() == 4 { "pdf_locked" } else { "bad_file" }); }
            let r = (|| {
                let want = pages(&o.pages, count(d).max(0) as usize);
                if want.is_empty() { bail!("no_pages"); }
                let first = page(d, want[0] as i32);
                if first.is_null() { bail!("bad_file"); }
                let land0 = pw(first) > ph(first);
                cp(first);
                let land = match o.orient.as_str() { "portrait" => false, "landscape" => true, _ => land0 };
                let dc = open(o, Some(land))?;
                doc(&dc, o, |dc| {
                    for i in want {
                        let p = page(d, i as i32);
                        if p.is_null() { bail!("bad_file"); }
                        let (w, h) = (GetDeviceCaps(dc, HORZRES), GetDeviceCaps(dc, VERTRES));
                        let (dx, dy) = (GetDeviceCaps(dc, LOGPIXELSX) as f64, GetDeviceCaps(dc, LOGPIXELSY) as f64);
                        // A sideways page inside an upright document is turned to fill the paper.
                        let turn = (pw(p) > ph(p)) != (w > h) && o.orient == "auto";
                        let (sw, sh) = if turn { (ph(p), pw(p)) } else { (pw(p), ph(p)) };
                        let (iw, ih) = (sw * dx / 72.0, sh * dy / 72.0);
                        let fit = (w as f64 / iw).min(h as f64 / ih);
                        let k = if o.scale == "actual" { 1.0 } else { fit };
                        let (dw, dh) = ((iw * k) as i32, (ih * k) as i32);
                        if StartPage(dc) <= 0 { cp(p); bail!("page"); }
                        draw(dc.0 as _, p, (w - dw) / 2, (h - dh) / 2, dw, dh, if turn { 1 } else { 0 }, 0x801);
                        cp(p);
                        if EndPage(dc) <= 0 { bail!("page"); }
                    }
                    Ok(())
                })
            })();
            cd(d);
            r
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn page_lists() {
        assert_eq!(pages("", 3), [0, 1, 2]);
        assert_eq!(pages("2", 3), [1]);
        assert_eq!(pages("1-2, 5", 9), [0, 1, 4]);
        assert_eq!(pages("3-", 5), [2, 3, 4]);
        assert_eq!(pages("0-99999999", 2), [0, 1]);
        assert!(pages("7", 3).is_empty());
        assert!(pages("x", 3).is_empty());
    }
}
