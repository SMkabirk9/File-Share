//! Once a day, a look at the public page of releases. Nothing about this device is sent,
//! nothing is downloaded or installed; the owner only hears that there is something newer.
use crate::{N, VERSION};
use serde_json::{json, Value};
use std::{sync::Arc, time::Duration};

const PAGE: &str = "https://api.github.com/repos/SMkabirk9/File-Share/releases/latest";

pub fn later(a: &str, b: &str) -> bool {
    let p = |s: &str| s.trim_start_matches('v').split('.').map(|x| x.parse::<u32>().unwrap_or(0)).collect::<Vec<_>>();
    p(a) > p(b)
}

async fn look() -> anyhow::Result<Option<Value>> {
    let page = std::env::var("FILEZY_UPDATES").unwrap_or(PAGE.into());
    let roots = rustls::RootCertStore { roots: webpki_roots::TLS_SERVER_ROOTS.to_vec() };
    let tls = rustls::ClientConfig::builder_with_provider(Arc::new(rustls::crypto::ring::default_provider())).with_safe_default_protocol_versions()?.with_root_certificates(roots).with_no_client_auth();
    let c = reqwest::Client::builder().use_preconfigured_tls(tls).timeout(Duration::from_secs(20)).user_agent("Filezy").build()?;
    let v: Value = c.get(page).send().await?.error_for_status()?.json().await?;
    let tag = v["tag_name"].as_str().unwrap_or("").to_string();
    let url = v["html_url"].as_str().filter(|u| u.starts_with("https://github.com/")).unwrap_or("https://github.com/SMkabirk9/File-Share/releases/latest");
    Ok(later(&tag, VERSION).then(|| json!({"version": tag.trim_start_matches('v'), "url": url})))
}

pub fn watch(n: N) {
    tokio::spawn(async move {
        tokio::time::sleep(Duration::from_secs(if std::env::var_os("FILEZY_UPDATES").is_some() { 0 } else { 30 })).await;
        loop {
            let mut wait = 24 * 3600;
            if n.cfg.read().updates {
                match look().await {
                    Ok(v) => { let v = v.unwrap_or_default(); let new = *n.newer.lock() != v; *n.newer.lock() = v; if new { n.emit(json!({"t":"settings"})); } }
                    // No internet is normal for this program.
                    Err(_) => wait = 3 * 3600,
                }
            }
            tokio::time::sleep(Duration::from_secs(wait)).await;
        }
    });
}

#[cfg(test)]
mod tests {
    #[test]
    fn newer() { use super::later; assert!(later("v1.10.0", "1.9.9") && later("1.1.0", "1.0.0") && !later("v1.1.0", "1.1.0") && !later("", "1.0.0") && !later("1.0.9", "1.1.0")); }
}
