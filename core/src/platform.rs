//! The few things that differ between systems.
use std::path::{Path, PathBuf};

#[derive(Clone, Debug)]
pub struct Drive { pub path: String, pub name: String, pub serial: String, pub usb: bool, pub size: u64, pub free: u64 }

pub fn os() -> &'static str { if cfg!(windows) { "windows" } else if cfg!(target_os = "android") { "android" } else { "linux" } }

#[cfg(windows)]
pub fn home() -> Option<PathBuf> { std::env::var_os("USERPROFILE").map(PathBuf::from) }
#[cfg(not(windows))]
pub fn home() -> Option<PathBuf> { std::env::var_os("HOME").map(PathBuf::from) }

pub fn downloads() -> PathBuf {
    if cfg!(target_os = "android") { return "/storage/emulated/0/Download/Filezy".into(); }
    home().unwrap_or_else(std::env::temp_dir).join("Downloads").join("Filezy")
}

#[cfg(windows)]
pub fn wide(s: &str) -> Vec<u16> { s.encode_utf16().chain([0]).collect() }

/// Changes when a drive comes or goes. Costs nothing, so it never keeps a disk awake.
pub fn drive_mark() -> String {
    #[cfg(windows)]
    return unsafe { windows::Win32::Storage::FileSystem::GetLogicalDrives() }.to_string();
    #[cfg(not(windows))]
    drives().into_iter().map(|d| d.serial).collect()
}

#[cfg(windows)]
pub fn drives() -> Vec<Drive> {
    use windows::{core::PCWSTR, Win32::Storage::FileSystem::*};
    let mut v = vec![];
    let mask = unsafe { GetLogicalDrives() };
    for i in 0..26u32 {
        if mask & (1 << i) == 0 { continue; }
        let l = (b'A' + i as u8) as char;
        let path = format!("{l}:\\");
        let w = wide(&path);
        // 2 is removable, 3 is a fixed disk. Network, optical and RAM drives are left out.
        let t = unsafe { GetDriveTypeW(PCWSTR(w.as_ptr())) };
        if t != 2 && t != 3 { continue; }
        let (mut label, mut serial) = ([0u16; 261], 0u32);
        if unsafe { GetVolumeInformationW(PCWSTR(w.as_ptr()), Some(&mut label), Some(&mut serial), None, None, None) }.is_err() { continue; }
        let (mut free, mut total) = (0u64, 0u64);
        let _ = unsafe { GetDiskFreeSpaceExW(PCWSTR(w.as_ptr()), Some(&mut free), Some(&mut total), None) };
        let n = String::from_utf16_lossy(&label[..label.iter().position(|c| *c == 0).unwrap_or(0)]);
        v.push(Drive { name: if n.is_empty() { format!("{l}:") } else { format!("{n} ({l}:)") }, path, serial: format!("{l}{serial:08x}"), usb: t == 2 || on_usb(l), size: total, free });
    }
    v
}

/// External hard disks report themselves as fixed, so ask which bus they sit on.
#[cfg(windows)]
fn on_usb(letter: char) -> bool {
    use windows::{core::PCWSTR, Win32::{Foundation::CloseHandle, Storage::FileSystem::*}};
    #[link(name = "kernel32")]
    extern "system" {
        fn DeviceIoControl(h: *mut core::ffi::c_void, code: u32, i: *const u8, il: u32, o: *mut u8, ol: u32, r: *mut u32, ov: *mut u8) -> i32;
    }
    let p = wide(&format!("\\\\.\\{letter}:"));
    unsafe {
        let Ok(h) = CreateFileW(PCWSTR(p.as_ptr()), 0, FILE_SHARE_READ | FILE_SHARE_WRITE, None, OPEN_EXISTING, FILE_FLAGS_AND_ATTRIBUTES(0), None) else { return false };
        // STORAGE_PROPERTY_QUERY for the device descriptor; BusType sits at byte 28 and 7 means USB.
        let q = [0u8; 12];
        let mut out = [0u8; 1024];
        let mut n = 0u32;
        let ok = DeviceIoControl(h.0 as _, 0x002D1400, q.as_ptr(), 12, out.as_mut_ptr(), 1024, &mut n, std::ptr::null_mut());
        let _ = CloseHandle(h);
        ok != 0 && n >= 32 && u32::from_le_bytes([out[28], out[29], out[30], out[31]]) == 7
    }
}

#[cfg(not(windows))]
pub fn drives() -> Vec<Drive> {
    // Test hook: FILEZY_DRIVES="usb:/path;fixed:/path". Real use is on Windows only.
    std::env::var("FILEZY_DRIVES").unwrap_or_default().split(';').filter_map(|s| {
        let (k, p) = s.split_once(':')?;
        Path::new(p).exists().then(|| Drive { path: p.into(), name: Path::new(p).file_name().unwrap_or_default().to_string_lossy().into(), serial: hex::encode(p), usb: k == "usb", size: 64 << 30, free: 20 << 30 })
    }).collect()
}

pub fn free_space(p: &Path) -> Option<u64> {
    #[cfg(windows)]
    {
        use windows::{core::PCWSTR, Win32::Storage::FileSystem::GetDiskFreeSpaceExW};
        let mut p = p.to_path_buf();
        while !p.exists() { if !p.pop() { return None; } }
        let w = wide(&p.display().to_string());
        let mut free = 0u64;
        unsafe { GetDiskFreeSpaceExW(PCWSTR(w.as_ptr()), Some(&mut free), None, None) }.ok()?;
        Some(free)
    }
    #[cfg(not(windows))]
    { let _ = p; None }
}

/// Keep the machine awake while files or print jobs move.
pub fn stay_awake(on: bool) {
    #[cfg(windows)]
    unsafe {
        use windows::Win32::System::Power::*;
        SetThreadExecutionState(if on { ES_CONTINUOUS | ES_SYSTEM_REQUIRED } else { ES_CONTINUOUS });
    }
    #[cfg(not(windows))]
    let _ = on;
}

pub fn hostname() -> String {
    if let Some(n) = std::env::var_os("COMPUTERNAME") { return n.to_string_lossy().into(); }
    std::fs::read_to_string("/etc/hostname").map(|s| s.trim().to_string()).ok().filter(|s| !s.is_empty()).unwrap_or("Filezy".into())
}

#[cfg(windows)]
pub fn hidden(cmd: &str) -> std::process::Command {
    use std::os::windows::process::CommandExt;
    let mut c = std::process::Command::new(cmd);
    c.creation_flags(0x08000000);
    c
}
#[cfg(not(windows))]
pub fn hidden(cmd: &str) -> std::process::Command { std::process::Command::new(cmd) }

/// Show a file or folder in the system's file manager.
pub fn reveal(p: &Path, select: bool) {
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        let mut c = std::process::Command::new("explorer.exe");
        if select { c.raw_arg(format!("/select,\"{}\"", p.display())); } else { c.arg(p); }
        let _ = c.spawn();
    }
    #[cfg(not(windows))]
    { let _ = select; let _ = std::process::Command::new("xdg-open").arg(p).spawn(); }
}

/// "private", "public", "domain" or "" when unknown. A public network is blocked by the firewall rule.
pub fn network_profile() -> String {
    #[cfg(windows)]
    {
        let o = hidden("powershell.exe").args(["-NoProfile", "-NonInteractive", "-Command", "(Get-NetConnectionProfile | Where-Object {$_.IPv4Connectivity -ne 'Disconnected'} | Select-Object -First 1).NetworkCategory"]).output();
        return match o.map(|o| String::from_utf8_lossy(&o.stdout).trim().to_lowercase()) {
            Ok(s) if s.starts_with("private") => "private".into(),
            Ok(s) if s.starts_with("public") => "public".into(),
            Ok(s) if s.starts_with("domain") => "domain".into(),
            _ => String::new(),
        };
    }
    #[cfg(not(windows))]
    String::new()
}

/// Mark the connected networks as private, so that the firewall lets other PCs in.
pub fn make_private() {
    #[cfg(windows)]
    let _ = hidden("powershell.exe").args(["-NoProfile", "-NonInteractive", "-Command",
        "Start-Process powershell.exe -Verb RunAs -Wait -WindowStyle Hidden -ArgumentList '-NoProfile','-NonInteractive','-Command','Get-NetConnectionProfile | Where-Object NetworkCategory -eq Public | Set-NetConnectionProfile -NetworkCategory Private'"]).status();
}
