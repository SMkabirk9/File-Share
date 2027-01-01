//! The Windows program: a window around the interface, an icon near the clock,
//! and the engine that keeps running when the window is closed.
#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]
#[cfg(windows)]
mod clip;
#[cfg(windows)]
mod win;
use filezy_core::{discovery, Native, Options, N, PORT, WEB_PORT};
use std::sync::{atomic::{AtomicBool, Ordering}, Arc, OnceLock};
use tauri::{menu::{CheckMenuItem, Menu, MenuItem}, tray::{MouseButton, MouseButtonState, TrayIconBuilder, TrayIconEvent}, webview::NewWindowResponse, AppHandle, DragDropEvent, Manager, RunEvent, WebviewUrl, WebviewWindowBuilder, WindowEvent};
use tauri_plugin_autostart::ManagerExt;
use tauri_plugin_dialog::DialogExt;
use tauri_plugin_notification::NotificationExt;
use tauri_plugin_opener::OpenerExt;

static NODE: OnceLock<N> = OnceLock::new();
static SHARING: OnceLock<CheckMenuItem<tauri::Wry>> = OnceLock::new();
static LEAVING: AtomicBool = AtomicBool::new(false);

struct Shell(AppHandle);
impl Native for Shell {
    fn pick(&self, kind: &str) -> Vec<String> {
        let mut d = self.0.dialog().file();
        if let Some(w) = self.0.get_webview_window("main") { d = d.set_parent(&w); }
        let v = if kind.contains("folder") { d.blocking_pick_folders() } else { d.blocking_pick_files() };
        v.unwrap_or_default().into_iter().filter_map(|p| p.into_path().ok()).map(|p| p.display().to_string()).collect()
    }
    fn autostart(&self, on: bool) { let a = self.0.autolaunch(); let _ = if on { a.enable() } else { a.disable() }; }
    #[cfg(windows)]
    fn copy(&self, c: Arc<filezy_core::clip::Clip>) -> bool { clip::put(c) }
    #[cfg(windows)]
    fn copied(&self) -> Vec<String> { clip::take() }
    fn launch(&self, p: &str) -> bool { self.0.opener().open_path(p, None::<&str>).is_ok() }
    #[cfg(windows)]
    fn printer(&self, add: bool) -> Option<bool> { Some(win::has_printer() || add && win::add_printer()) }
    fn changed(&self, c: &filezy_core::config::Config) {
        #[cfg(windows)]
        { static LANG: std::sync::Mutex<String> = std::sync::Mutex::new(String::new()); let mut l = LANG.lock().unwrap(); if *l != c.lang { *l = c.lang.clone(); win::menu(label(&c.lang)); } }
        if let Some(i) = SHARING.get() { let _ = i.set_checked(c.sharing); }
        if let Some(w) = self.0.get_webview_window("main") { let _ = w.set_theme(frame(&c.theme)); title(&w, &c.theme); }
    }
}

fn bn() -> bool { NODE.get().map(|n| n.cfg.read().lang != "en").unwrap_or(true) }
fn t<'a>(b: &'a str, e: &'a str) -> &'a str { if bn() { b } else { e } }

#[cfg(windows)]
fn title(w: &tauri::WebviewWindow, theme: &str) { if let Ok(h) = w.hwnd() { win::bar(windows::Win32::Foundation::HWND(h.0), theme == "glass"); } }
#[cfg(not(windows))]
fn title(_: &tauri::WebviewWindow, _: &str) {}

fn frame(v: &str) -> Option<tauri::Theme> { match v { "dark" | "glass" => Some(tauri::Theme::Dark), "light" => Some(tauri::Theme::Light), _ => None } }

/// Windows 11 (22H2 and later) blurs what is behind a window by itself, at no cost to this program. Older ones get plain grey.
fn see_through() -> bool {
    #[cfg(windows)]
    { let v = windows_version::OsVersion::current(); v.major > 10 || v.build >= 22621 }
    #[cfg(not(windows))]
    false
}

#[cfg(windows)]
fn label(lang: &str) -> &'static str { if lang == "en" { "Send with Filezy" } else { "Filezy দিয়ে পাঠান" } }

/// Windows does not let a program push itself forward, except for a moment like this.
fn front(app: &AppHandle) {
    show(app);
    if let Some(w) = app.get_webview_window("main") { let _ = w.set_always_on_top(true); let _ = w.set_focus(); let _ = w.set_always_on_top(false); }
}

/// Explorer starts this program once for every selected file. They are put together before anything is asked.
fn sent(app: &AppHandle, args: &[String]) -> bool {
    static WAIT: std::sync::Mutex<(Vec<String>, u64)> = std::sync::Mutex::new((vec![], 0));
    let Some(i) = args.iter().position(|a| a == "--send") else { return false };
    let v: Vec<String> = args[i + 1..].iter().filter(|p| std::path::Path::new(p).exists()).cloned().collect();
    if v.is_empty() { return false; }
    let mine = { let mut w = WAIT.lock().unwrap(); for p in v { if !w.0.contains(&p) { w.0.push(p); } } w.1 += 1; w.1 };
    let app = app.clone();
    std::thread::spawn(move || {
        std::thread::sleep(std::time::Duration::from_millis(600));
        let items = { let mut w = WAIT.lock().unwrap(); if w.1 != mine { return; } std::mem::take(&mut w.0) };
        if let Some(n) = NODE.get() { n.hand_over(items, "", "send"); }
        let a = app.clone();
        let _ = app.run_on_main_thread(move || front(&a));
    });
    true
}

fn show(app: &AppHandle) {
    if let Some(w) = app.get_webview_window("main") { let _ = w.unminimize(); let _ = w.show(); let _ = w.set_focus(); return; }
    let Some(n) = NODE.get() else { return };
    let url: tauri::Url = n.owner_url().parse().unwrap();
    let (host, port, app2) = (url.host_str().unwrap_or("").to_string(), url.port(), app.clone());
    let dir = n.dir.join("window");
    // Small laptop screens (1366 x 768) must fit the whole window above the taskbar.
    let (mut w, mut h) = (1180.0f64, 760.0f64);
    if let Ok(Some(m)) = app.primary_monitor() { let a = m.work_area().size.to_logical::<f64>(m.scale_factor()); w = w.min(a.width - 24.0).max(420.0); h = h.min(a.height - 48.0).max(520.0); }
    let b = WebviewWindowBuilder::new(app, "main", WebviewUrl::External(url)).title("Filezy").inner_size(w, h).min_inner_size(420.0, 520.0).center().data_directory(dir).theme(frame(&n.cfg.read().theme));
    let b = if see_through() {
        use tauri::window::{Effect, EffectsBuilder};
        // Without a colour of its own the window lies white under the page, and the glass turns into pale grey.
        b.transparent(true).background_color(tauri::window::Color(0, 0, 0, 0)).effects(EffectsBuilder::new().effect(Effect::Acrylic).build())
            .initialization_script("new MutationObserver((_, o) => { if (document.documentElement) { document.documentElement.dataset.clear = ''; o.disconnect() } }).observe(document, { childList: true }); if (document.documentElement) document.documentElement.dataset.clear = ''")
    } else { b };
    // The automatic tests drive this window through the browser engine's own debugging port.
    #[cfg(windows)]
    let b = match std::env::var("FILEZY_TEST_PORT").ok().and_then(|p| p.parse::<u16>().ok()) {
        Some(p) => b.additional_browser_args(&format!("--disable-features=msWebOOUI,msPdfOOUI,msSmartScreenProtection --remote-debugging-port={p}")),
        None => b,
    };
    let r = b
        // The window shows this program only. Links from others open in the normal browser.
        .on_navigation({ let app = app.clone(); move |u| {
            let own = u.host_str() == Some(&host) && u.port() == port || matches!(u.scheme(), "blob" | "about");
            if !own && matches!(u.scheme(), "http" | "https") { let _ = app.opener().open_url(u.as_str(), None::<&str>); }
            own
        } })
        .on_new_window(move |u, _| { if matches!(u.scheme(), "http" | "https") { let _ = app2.opener().open_url(u.as_str(), None::<&str>); } NewWindowResponse::Deny })
        .build();
    if let Ok(w) = &r { title(w, &n.cfg.read().theme); }
    if let Err(e) = r { app.dialog().message(format!("{e}")).title("Filezy").show(|_| {}); }
}

fn main() {
    let app = tauri::Builder::default()
        .plugin(tauri_plugin_single_instance::init(|app, args, _| if !sent(app, &args) { show(app) }))
        .plugin(tauri_plugin_autostart::init(tauri_plugin_autostart::MacosLauncher::LaunchAgent, Some(vec!["--hidden"])))
        .plugin(tauri_plugin_dialog::init())
        .plugin(tauri_plugin_notification::init())
        .plugin(tauri_plugin_opener::init())
        .setup(|app| {
            let h = app.handle().clone();
            let dir = app.path().app_local_data_dir()?;
            let first = !dir.join("config.json").exists();
            let start = filezy_core::start(Options { dir, port: PORT, web_port: WEB_PORT, external: None, native: Some(Arc::new(Shell(h.clone()))), discover: true, name: None });
            let node = match tauri::async_runtime::block_on(start) {
                Ok(n) => n,
                Err(e) => { use tauri_plugin_dialog::MessageDialogKind; h.dialog().message(format!("Filezy could not start.\n\n{e:#}")).title("Filezy").kind(MessageDialogKind::Error).blocking_show(); std::process::exit(1) }
            };
            let _ = NODE.set(node.clone());
            if first && !cfg!(debug_assertions) { let _ = h.autolaunch().enable(); }

            let sharing = CheckMenuItem::with_id(app, "sharing", t("ফাইল শেয়ারিং", "File sharing"), true, node.cfg.read().sharing, None::<&str>)?;
            let _ = SHARING.set(sharing.clone());
            let menu = Menu::with_items(app, &[
                &sharing,
                &MenuItem::with_id(app, "open", t("Filezy খুলুন", "Open Filezy"), true, None::<&str>)?,
                &MenuItem::with_id(app, "files", t("কপি করা ফাইল দেখুন", "Show copied files"), true, None::<&str>)?,
                &MenuItem::with_id(app, "quit", t("পুরোপুরি বন্ধ করুন", "Quit"), true, None::<&str>)?,
            ])?;
            TrayIconBuilder::with_id("tray").icon(app.default_window_icon().unwrap().clone()).tooltip("Filezy").menu(&menu).show_menu_on_left_click(false)
                .on_menu_event(|app, e| match e.id.as_ref() {
                    "open" => show(app),
                    "sharing" => if let Some(n) = NODE.get() { n.update(|c| c.sharing = !c.sharing); },
                    "files" => if let Some(n) = NODE.get() { let d = n.download_dir(); let _ = std::fs::create_dir_all(&d); let _ = app.opener().open_path(d.display().to_string(), None::<&str>); },
                    _ => { LEAVING.store(true, Ordering::SeqCst); app.exit(0) }
                })
                .on_tray_icon_event(|t, e| if let TrayIconEvent::Click { button: MouseButton::Left, button_state: MouseButtonState::Up, .. } = e { show(t.app_handle()) })
                .build(app)?;
            #[cfg(windows)]
            {
                let c = node.cfg.read().clone();
                Shell(h.clone()).changed(&c);
                let (a, m) = (h.clone(), node.clone());
                win::watch(node.clone(), move |f, title| {
                    let name = if title.is_empty() { t("প্রিন্ট করা কাগজ", "Printed document").to_string() } else { title };
                    m.hand_over(vec![f.display().to_string()], &format!("{name}.pdf"), "print");
                    let b = a.clone();
                    let _ = a.run_on_main_thread(move || front(&b));
                });
            }
            let args: Vec<String> = std::env::args().collect();
            if !sent(&h, &args) && (first || !args.iter().any(|a| a == "--hidden")) { show(&h); }

            // With the window closed, a request still has to reach the person.
            let mut ev = node.events.subscribe();
            tauri::async_runtime::spawn(async move {
                loop {
                    let e = match ev.recv().await { Ok(e) => e, Err(tokio::sync::broadcast::error::RecvError::Lagged(_)) => continue, Err(_) => return };
                    if h.get_webview_window("main").map(|w| w.is_visible().unwrap_or(false) && w.is_focused().unwrap_or(false)).unwrap_or(false) { continue; }
                    let who = e["offer"]["name"].as_str().unwrap_or("").to_string();
                    let text = match e["t"].as_str().unwrap_or("") {
                        "offer" => { show(&h); t("ফাইল পাঠাতে চায়", "wants to send files") }
                        "text" => t("একটি লেখা পাঠিয়েছে", "sent a text"),
                        "received" => t("থেকে ফাইল এসেছে", "sent files"),
                        "usb" => { let _ = h.notification().builder().title("Filezy").body(format!("{}: {}", t("নতুন ড্রাইভ। শেয়ার করতে Filezy খুলুন", "New drive. Open Filezy to share it"), e["name"].as_str().unwrap_or(""))).show(); continue }
                        _ => continue,
                    };
                    let _ = h.notification().builder().title("Filezy").body(format!("{who} {text}")).show();
                }
            });
            Ok(())
        })
        .on_window_event(|w, e| match e {
            WindowEvent::CloseRequested { .. } if !LEAVING.load(Ordering::SeqCst) => {
                // Closing really ends the page, which gives its memory back. The engine goes on.
                static TOLD: AtomicBool = AtomicBool::new(false);
                if let Some(n) = NODE.get() {
                    let mark = n.dir.join("told");
                    if !mark.exists() && !TOLD.swap(true, Ordering::SeqCst) {
                        let _ = std::fs::write(mark, "");
                        let _ = w.app_handle().notification().builder().title("Filezy").body(t("Filezy চালু আছে, তাই অন্যরা এই পিসি দেখতে পাবে। পুরোপুরি বন্ধ করতে ঘড়ির পাশের আইকনে ডান ক্লিক করুন।", "Filezy keeps running so others can see this PC. To quit, right-click its icon near the clock.")).show();
                    }
                }
            }
            WindowEvent::DragDrop(DragDropEvent::Enter { paths, .. }) => if let Some(n) = NODE.get() { n.hovering(paths.len()); },
            WindowEvent::DragDrop(DragDropEvent::Leave) => if let Some(n) = NODE.get() { n.hovering(0); },
            WindowEvent::DragDrop(DragDropEvent::Drop { paths, .. }) => if let Some(n) = NODE.get() { n.hovering(0); n.hand_over(paths.iter().map(|p| p.display().to_string()).collect(), "", ""); },
            _ => {}
        })
        .build(tauri::generate_context!())
        .expect("Filezy could not start");
    app.run(|_, e| match e {
        RunEvent::ExitRequested { api, code, .. } if code.is_none() && !LEAVING.load(Ordering::SeqCst) => api.prevent_exit(),
        RunEvent::Exit => if let Some(n) = NODE.get() { tauri::async_runtime::block_on(discovery::goodbye(n)); },
        _ => {}
    });
}
