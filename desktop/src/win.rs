//! Two ways into Filezy from other programs: its line in Explorer's right-click menu, and its own printer.
use filezy_core::{platform::{hidden, wide}, N};
use std::path::{Path, PathBuf};
use windows::{core::{HSTRING, PCWSTR, PWSTR}, Win32::{Foundation::*, Graphics::Dwm::{DwmSetWindowAttribute, DWMWA_CAPTION_COLOR}, Security::{Authorization::*, *}, Storage::FileSystem::*, System::{Registry::*, Threading::*}}};

fn text(key: &str, name: &str, v: &str) {
    let w = wide(v);
    unsafe { let _ = RegSetKeyValueW(HKEY_CURRENT_USER, &HSTRING::from(key), &HSTRING::from(name), REG_SZ.0, Some(w.as_ptr() as _), (w.len() * 2) as u32); }
}

/// Gives the title bar the colour of the glass under it, or Windows' own colour again. Windows 10 ignores this.
pub fn bar(h: HWND, glass: bool) {
    let c: u32 = if glass { 0x002f2b2a } else { 0xffff_ffff };
    unsafe { let _ = DwmSetWindowAttribute(h, DWMWA_CAPTION_COLOR, &c as *const u32 as _, 4); }
}

/// "Send with Filezy" for files and folders, for this person only. Written at every start, so a moved program is found again.
pub fn menu(label: &str) {
    let Ok(exe) = std::env::current_exe() else { return };
    let exe = exe.display().to_string();
    for k in ["*", "Directory"] {
        let key = format!("Software\\Classes\\{k}\\shell\\Filezy");
        text(&key, "", label);
        text(&key, "Icon", &format!("\"{exe}\",0"));
        // Without this Explorer leaves the line out when more than 15 files are selected.
        text(&key, "MultiSelectModel", "Player");
        text(&format!("{key}\\command"), "", &format!("\"{exe}\" --send \"%1\""));
    }
}

pub fn has_printer() -> bool {
    unsafe { RegGetValueW(HKEY_LOCAL_MACHINE, &HSTRING::from("SYSTEM\\CurrentControlSet\\Control\\Print\\Printers\\Filezy"), &HSTRING::from("Name"), RRF_RT_REG_SZ, None, None, None).is_ok() }
}

/// Windows asks the person for permission before this runs.
pub fn add_printer() -> bool {
    let Some(f) = std::env::current_exe().ok().and_then(|p| Some(p.parent()?.join("printer.ps1"))).filter(|f| f.exists()) else { return false };
    let f = f.display().to_string().replace('\'', "''");
    let _ = hidden("powershell.exe").args(["-NoProfile", "-NonInteractive", "-Command", &format!("Start-Process powershell.exe -Verb RunAs -Wait -WindowStyle Hidden -ArgumentList '-NoProfile','-NonInteractive','-ExecutionPolicy','Bypass','-File','\"{f}\"'")]).status();
    has_printer()
}

/// Waits, without using the processor, for what other programs print on "Filezy".
pub fn watch(n: N, found: impl Fn(PathBuf, String) + Send + 'static) {
    let dir = PathBuf::from(std::env::var_os("ProgramData").unwrap_or("C:\\ProgramData".into())).join("Filezy").join("print");
    std::thread::spawn(move || loop {
        let w = wide(&dir.display().to_string());
        let Ok(h) = (unsafe { FindFirstChangeNotificationW(PCWSTR(w.as_ptr()), false, FILE_NOTIFY_CHANGE_FILE_NAME | FILE_NOTIFY_CHANGE_SIZE | FILE_NOTIFY_CHANGE_LAST_WRITE) }) else { std::thread::sleep(std::time::Duration::from_secs(10)); continue };
        loop {
            // The spooler still writes for a moment; until the file can be taken, look again shortly.
            let f = dir.join("page.pdf");
            let mut tries = 0;
            while f.exists() && tries < 3000 && !other(&f) {
                let to = n.dir.join("open").join(filezy_core::config::rand_id(6));
                let _ = std::fs::create_dir_all(&to);
                let to = to.join("page.pdf");
                if whole(&f) && std::fs::rename(&f, &to).or_else(|_| std::fs::copy(&f, &to).and_then(|_| std::fs::remove_file(&f))).is_ok() { let t = title(&to); found(to, t); break; }
                let _ = to.parent().map(std::fs::remove_dir);
                tries += 1;
                std::thread::sleep(std::time::Duration::from_millis(if tries < 100 { 50 } else { 300 }));
            }
            unsafe {
                if WaitForSingleObject(h, INFINITE) != WAIT_OBJECT_0 || FindNextChangeNotification(h).is_err() { break; }
            }
            if !dir.exists() { break; }
        }
        unsafe { let _ = FindCloseChangeNotification(h); }
        std::thread::sleep(std::time::Duration::from_secs(1));
    });
}

/// Nobody writes to it any more, and it has its end.
fn whole(f: &Path) -> bool {
    use std::{io::{Read, Seek, SeekFrom}, os::windows::fs::OpenOptionsExt};
    let Ok(mut h) = std::fs::OpenOptions::new().read(true).share_mode(0).open(f) else { return false };
    let len = h.metadata().map(|m| m.len()).unwrap_or(0);
    let mut b = vec![];
    len > 100 && h.seek(SeekFrom::Start(len.saturating_sub(1024))).is_ok() && h.read_to_end(&mut b).is_ok() && b.windows(5).any(|w| w == b"%%EOF")
}

/// Printed by another person who is signed in on this PC: their own Filezy takes it.
fn other(f: &Path) -> bool {
    unsafe fn name(s: PSID) -> String { let mut p = PWSTR::null(); if ConvertSidToStringSidW(s, &mut p).is_err() { return String::new(); } let v = p.to_string().unwrap_or_default(); let _ = LocalFree(HLOCAL(p.0 as _)); v }
    unsafe {
        let w = wide(&f.display().to_string());
        let (mut who, mut sd) = (PSID::default(), PSECURITY_DESCRIPTOR::default());
        if GetNamedSecurityInfoW(PCWSTR(w.as_ptr()), SE_FILE_OBJECT, OWNER_SECURITY_INFORMATION, Some(&mut who), None, None, None, &mut sd).is_err() { return false; }
        let owner = name(who);
        let _ = LocalFree(HLOCAL(sd.0));
        let mut t = HANDLE::default();
        if OpenProcessToken(GetCurrentProcess(), TOKEN_QUERY, &mut t).is_err() { return false; }
        let (mut b, mut k) = ([0u64; 32], 0u32);
        let ok = GetTokenInformation(t, TokenUser, Some(b.as_mut_ptr() as _), 256, &mut k).is_ok();
        let _ = CloseHandle(t);
        // Files of the system's own accounts are anybody's.
        ok && owner.starts_with("S-1-5-21-") && owner != name((*(b.as_ptr() as *const TOKEN_USER)).User.Sid)
    }
}

/// The name the other program gave the document.
fn title(f: &Path) -> String {
    let b = std::fs::read(f).unwrap_or_default();
    filezy_core::clip::pdf_title(&b)
}
