//! Filezy without a window, for servers and for the automatic tests.
use std::{path::PathBuf, sync::Arc};

/// Answers the file dialog from an environment variable, for the automatic tests.
struct Env;
impl filezy_core::Native for Env {
    /// "Pastes" at once into a folder, as Explorer would.
    fn copy(&self, c: Arc<filezy_core::clip::Clip>) -> bool {
        let Ok(to) = std::env::var("FILEZY_PASTE") else { return false };
        std::thread::spawn(move || for (i, it) in c.items.iter().enumerate() {
            let p = PathBuf::from(&to).join(&it.rel);
            if it.dir { std::fs::create_dir_all(p).unwrap(); continue; }
            std::fs::create_dir_all(p.parent().unwrap()).unwrap();
            std::io::copy(&mut c.open(i), &mut std::fs::File::create(p).unwrap()).unwrap();
        });
        true
    }
    fn launch(&self, p: &str) -> bool { std::env::var_os("FILEZY_LAUNCHED").is_some_and(|f| std::fs::write(f, p).is_ok()) }
    fn copied(&self) -> Vec<String> { std::env::var("FILEZY_COPIED").unwrap_or_default().split(';').filter(|s| !s.is_empty()).map(Into::into).collect() }
    fn pick(&self, k: &str) -> Vec<String> { std::env::var(format!("FILEZY_PICK_{}", if k.contains("folder") { "FOLDER" } else { "FILES" })).unwrap_or_default().split(';').filter(|s| !s.is_empty()).map(Into::into).collect() }
}

fn main() {
    let a: Vec<String> = std::env::args().collect();
    let get = |k: &str| a.iter().position(|x| x == k).and_then(|i| a.get(i + 1)).cloned();
    let dir: PathBuf = get("--dir").map(Into::into).unwrap_or_else(|| std::env::temp_dir().join("filezy"));
    let port = |k, d| get(k).and_then(|p| p.parse().ok()).unwrap_or(d);
    tokio::runtime::Builder::new_multi_thread().enable_all().build().unwrap().block_on(async {
        let n: Arc<_> = filezy_core::start(filezy_core::Options { dir, port: port("--port", filezy_core::PORT), web_port: port("--web", filezy_core::WEB_PORT), external: None, native: Some(Arc::new(Env)), discover: !a.contains(&"--quiet".into()), name: get("--name") }).await.expect("start");
        println!("{}", serde_json::json!({"owner": n.owner_url(), "id": n.ident.id, "port": n.port, "web": n.web_port}));
        std::future::pending::<()>().await;
    });
}
