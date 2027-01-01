//! The engine inside the Android app. Kotlin answers for everything that needs the Android system.
use filezy_core::{discovery, fsx::{Entry, External}, start, Native, Options, N, PORT, WEB_PORT};
use jni::{objects::{GlobalRef, JClass, JObject, JObjectArray, JString, JValue}, sys::{jboolean, jstring}, JNIEnv, JavaVM};
use std::{fs::File, io, os::fd::FromRawFd, sync::{Arc, OnceLock}};

struct Bridge { vm: JavaVM, obj: GlobalRef }
static ON: OnceLock<(tokio::runtime::Runtime, N)> = OnceLock::new();

fn lost() -> io::Error { io::Error::new(io::ErrorKind::NotFound, "not found") }

impl Bridge {
    fn text(&self, m: &str, a: &str, b: &str) -> Option<String> {
        let mut e = self.vm.attach_current_thread().ok()?;
        let r = e.with_local_frame(16, |e| -> jni::errors::Result<Option<String>> {
            let (a, b) = (e.new_string(a)?, e.new_string(b)?);
            let r = e.call_method(&self.obj, m, "(Ljava/lang/String;Ljava/lang/String;)Ljava/lang/String;", &[JValue::Object(&a), JValue::Object(&b)])?.l()?;
            if r.is_null() { return Ok(None); }
            Ok(Some(e.get_string(&JString::from(r))?.into()))
        });
        if e.exception_check().unwrap_or(false) { let _ = e.exception_clear(); }
        r.ok().flatten()
    }
}

impl External for Bridge {
    fn thumb(&self, uri: &str, rel: &str) -> Option<Vec<u8>> { use base64::Engine; base64::engine::general_purpose::STANDARD.decode(self.text("thumb", uri, rel)?).ok() }
    fn stat(&self, uri: &str, rel: &str) -> io::Result<Entry> { serde_json::from_str(&self.text("stat", uri, rel).ok_or_else(lost)?).map_err(|_| lost()) }
    fn list(&self, uri: &str, rel: &str) -> io::Result<Vec<Entry>> { serde_json::from_str(&self.text("list", uri, rel).ok_or_else(lost)?).map_err(|_| lost()) }
    fn open(&self, uri: &str, rel: &str) -> io::Result<File> {
        let fd: i32 = self.text("open", uri, rel).and_then(|s| s.parse().ok()).ok_or_else(lost)?;
        // The descriptor was detached on the other side, so it is ours to close.
        Ok(unsafe { File::from_raw_fd(fd) })
    }
}
impl Native for Bridge {
    fn pick(&self, kind: &str) -> Vec<String> { self.text("pick", kind, "").and_then(|s| serde_json::from_str(&s).ok()).unwrap_or_default() }
    fn open(&self, path: &str) -> bool { self.text("show", path, "").is_some() }
}

fn s(e: &mut JNIEnv, v: &JString) -> String { e.get_string(v).map(Into::into).unwrap_or_default() }

/// Starts once per process. Returns the address of the interface, or "!" and the reason.
#[no_mangle]
pub extern "system" fn Java_com_filezy_app_Engine_start(mut e: JNIEnv, _: JClass, dir: JString, name: JString, bridge: JObject) -> jstring {
    let (dir, name) = (s(&mut e, &dir), s(&mut e, &name));
    let out = (|| -> Result<String, String> {
        if let Some((_, n)) = ON.get() { return Ok(n.owner_url()); }
        let b = || -> Result<Arc<Bridge>, String> { Ok(Arc::new(Bridge { vm: e.get_java_vm().map_err(|x| x.to_string())?, obj: e.new_global_ref(&bridge).map_err(|x| x.to_string())? })) };
        let (x, y, z) = (b()?, b()?, b()?);
        let rt = tokio::runtime::Builder::new_multi_thread().worker_threads(4).enable_all().build().map_err(|x| x.to_string())?;
        let n = rt.block_on(start(Options { dir: dir.into(), port: PORT, web_port: WEB_PORT, external: Some(x), native: Some(y), discover: true, name: Some(name) })).map_err(|x| format!("{x:#}"))?;
        let mut ev = n.events.subscribe();
        rt.spawn(async move {
            loop {
                let v = match ev.recv().await { Ok(v) => v, Err(tokio::sync::broadcast::error::RecvError::Lagged(_)) => continue, Err(_) => return };
                if matches!(v["t"].as_str(), Some("offer" | "text" | "received" | "finished")) { let z = z.clone(); let _ = tokio::task::spawn_blocking(move || z.text("event", &v.to_string(), "")).await; }
            }
        });
        let u = n.owner_url();
        let _ = ON.set((rt, n));
        Ok(u)
    })();
    e.new_string(out.unwrap_or_else(|x| format!("!{x}"))).map(|v| v.into_raw()).unwrap_or(std::ptr::null_mut())
}

#[no_mangle]
pub extern "system" fn Java_com_filezy_app_Engine_busy(_: JNIEnv, _: JClass) -> jboolean { ON.get().map(|(_, n)| n.busy()).unwrap_or(false) as jboolean }

#[no_mangle]
pub extern "system" fn Java_com_filezy_app_Engine_bye(_: JNIEnv, _: JClass) { if let Some((rt, n)) = ON.get() { rt.block_on(discovery::goodbye(n)); } }

/// Files or text from the system's share menu.
#[no_mangle]
pub extern "system" fn Java_com_filezy_app_Engine_give(mut e: JNIEnv, _: JClass, items: JObjectArray, text: JString) {
    let mut v = vec![];
    for i in 0..e.get_array_length(&items).unwrap_or(0) { if let Ok(o) = e.get_object_array_element(&items, i) { v.push(s(&mut e, &JString::from(o))); } }
    let t = s(&mut e, &text);
    if let Some((_, n)) = ON.get() { n.hand_over(v, &t, ""); }
}
