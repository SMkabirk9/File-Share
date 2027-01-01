//! Finds other devices: a small UDP message to the whole network every few seconds,
//! plus a direct look at each address when the router blocks such messages.
use crate::{peers, N, PORT};
use serde::{Deserialize, Serialize};
use serde_json::json;
use socket2::{Domain, Protocol, Socket, Type};
use std::{collections::HashSet, net::{IpAddr, Ipv4Addr, SocketAddr, SocketAddrV4}, sync::{atomic::Ordering, Arc}, time::Duration};
use tokio::net::UdpSocket;

const GROUP: Ipv4Addr = Ipv4Addr::new(239, 255, 77, 80);

#[derive(Serialize, Deserialize)]
struct Beacon { fz: u8, id: String, port: u16, rev: u64, #[serde(default)] ask: bool, #[serde(default)] bye: bool }

fn virtual_name(n: &str) -> bool {
    let n = n.to_lowercase();
    ["vethernet", "virtualbox", "vmware", "wsl", "docker", "hyper-v", "tailscale", "zerotier", "vpn", "br-", "veth", "rmnet", "ccmni"].iter().any(|v| n.contains(v))
}

pub fn ifaces() -> Vec<(Ipv4Addr, Ipv4Addr)> {
    if_addrs::get_if_addrs().unwrap_or_default().into_iter().filter_map(|i| {
        if virtual_name(&i.name) { return None; }
        match i.addr {
            if_addrs::IfAddr::V4(a) if !a.ip.is_loopback() && !a.ip.is_link_local() => Some((a.ip, a.netmask)),
            _ => None,
        }
    }).collect()
}

/// Our addresses, the one that leads to the router first.
pub fn my_ips() -> Vec<Ipv4Addr> {
    let mut v: Vec<_> = ifaces().into_iter().map(|i| i.0).collect();
    if let Ok(s) = std::net::UdpSocket::bind("0.0.0.0:0") {
        if s.connect("192.0.2.1:9").is_ok() {
            if let Ok(SocketAddr::V4(a)) = s.local_addr() { if let Some(i) = v.iter().position(|x| x == a.ip()) { v.swap(0, i); } }
        }
    }
    v
}

fn open_socket() -> std::io::Result<UdpSocket> {
    let s = Socket::new(Domain::IPV4, Type::DGRAM, Some(Protocol::UDP))?;
    s.set_reuse_address(true)?;
    #[cfg(unix)]
    s.set_reuse_port(true)?;
    s.set_broadcast(true)?;
    s.set_multicast_loop_v4(true)?;
    s.set_nonblocking(true)?;
    s.bind(&SocketAddr::from(([0, 0, 0, 0], PORT)).into())?;
    UdpSocket::from_std(s.into())
}

pub async fn run(n: N, on: bool) {
    let m = n.clone();
    tokio::spawn(async move { watch(m).await });
    if !on { return; }
    match open_socket() {
        Ok(s) => {
            let s = Arc::new(s);
            tokio::spawn(listen(n.clone(), s.clone()));
            tokio::spawn(shout(n, s));
        }
        Err(e) => eprintln!("discovery is off: {e}"),
    }
}

fn beacon(n: &N, ask: bool, bye: bool) -> Vec<u8> {
    serde_json::to_vec(&Beacon { fz: 1, id: n.ident.id.clone(), port: n.port.load(Ordering::Relaxed) as u16, rev: n.rev.load(Ordering::Relaxed), ask, bye }).unwrap()
}

/// Send through every network card. The default route alone would miss Wi-Fi on a PC with a cable.
fn send_all(s: &UdpSocket, msg: &[u8]) {
    let sock = socket2::SockRef::from(s);
    for (ip, mask) in ifaces() {
        let _ = sock.join_multicast_v4(&GROUP, &ip);
        let _ = sock.set_multicast_if_v4(&ip);
        let _ = s.try_send_to(msg, SocketAddr::from((GROUP, PORT)));
        let b = Ipv4Addr::from(u32::from(ip) | !u32::from(mask));
        let _ = s.try_send_to(msg, SocketAddr::from((b, PORT)));
    }
}

async fn shout(n: N, s: Arc<UdpSocket>) {
    let mut ask = true;
    loop {
        send_all(&s, &beacon(&n, ask, false));
        ask = false;
        tokio::select! {
            _ = tokio::time::sleep(Duration::from_secs(4)) => {}
            _ = n.poke.notified() => { tokio::time::sleep(Duration::from_millis(150)).await; }
        }
    }
}

pub async fn goodbye(n: &N) {
    n.save_log();
    if let Ok(s) = open_socket() { let _ = s.writable().await; send_all(&s, &beacon(n, false, true)); }
}

async fn listen(n: N, s: Arc<UdpSocket>) {
    let mut buf = [0u8; 1500];
    let asking: Arc<parking_lot::Mutex<HashSet<String>>> = Default::default();
    loop {
        let (len, from) = match s.recv_from(&mut buf).await {
            Ok(x) => x,
            // Windows reports an unreachable earlier target here; it does not break the socket.
            Err(_) => { tokio::time::sleep(Duration::from_millis(50)).await; continue; }
        };
        let Ok(b) = serde_json::from_slice::<Beacon>(&buf[..len]) else { continue };
        if b.fz != 1 || b.id == n.ident.id || b.id.len() != 40 { continue; }
        if b.bye {
            // Anyone can send this, so check before believing it.
            let (n, id) = (n.clone(), b.id);
            tokio::spawn(async move {
                let a = n.peers.read().get(&id).map(|p| p.addr);
                if let Some(a) = a { tokio::time::sleep(Duration::from_millis(400)).await; if peers::hello(&n, &id, a).await.is_err() { drop_peer(&n, &id); } }
            });
            continue;
        }
        if b.ask { let _ = s.send_to(&beacon(&n, false, false), from).await; }
        let addr = SocketAddr::new(from.ip(), b.port);
        {
            let mut p = n.peers.write();
            if let Some(p) = p.get_mut(&b.id) { if p.rev == b.rev && p.addr == addr { p.seen = std::time::Instant::now(); continue; } }
        }
        { let mut a = asking.lock(); if a.len() > 64 || !a.insert(b.id.clone()) { continue; } }
        let (n, asking) = (n.clone(), asking.clone());
        tokio::spawn(async move {
            // A PC with two cards announces both; stay with the address that already works.
            let cur = n.peers.read().get(&b.id).map(|p| (p.addr, p.rev, p.seen));
            match cur {
                Some((a, r, seen)) if r == b.rev && a != addr && seen.elapsed().as_secs() < 10 => {}
                Some((a, _, seen)) if a != addr && seen.elapsed().as_secs() < 10 => { if !peers::refresh(&n, b.id.clone(), a, b.rev, false).await { peers::refresh(&n, b.id.clone(), addr, b.rev, false).await; } }
                _ => { peers::refresh(&n, b.id.clone(), addr, b.rev, false).await; }
            }
            asking.lock().remove(&b.id);
        });
    }
}

fn drop_peer(n: &N, id: &str) {
    if n.peers.write().remove(id).is_some() { n.emit(json!({"t":"peers"})); }
}

/// Re-check quiet devices and the ones added by address.
async fn watch(n: N) {
    loop {
        let old: Vec<_> = n.peers.read().iter().filter(|(_, p)| p.seen.elapsed().as_secs() > 13).map(|(k, p)| (k.clone(), p.addr, p.rev, p.manual)).collect();
        futures::future::join_all(old.into_iter().map(|(id, addr, rev, man)| { let n = n.clone(); async move { if !peers::refresh(&n, id.clone(), addr, rev, man).await { drop_peer(&n, &id); } } })).await;
        let have: HashSet<_> = n.peers.read().values().map(|p| p.addr).collect();
        let add: Vec<_> = n.cfg.read().manual_peers.iter().filter_map(|a| parse_addr(a)).filter(|a| !have.contains(a)).collect();
        futures::future::join_all(add.into_iter().map(|a| { let n = n.clone(); async move { let _ = peers::meet(&n, a, Duration::from_secs(2)).await; } })).await;
        tokio::time::sleep(Duration::from_secs(4)).await;
    }
}

pub fn parse_addr(s: &str) -> Option<SocketAddr> {
    let s = s.trim().trim_start_matches("http://").trim_start_matches("https://").trim_end_matches('/');
    if let Ok(ip) = s.parse::<IpAddr>() { return Some(SocketAddr::new(ip, PORT)); }
    // A web address copied from the QR page leads to the same device.
    s.parse::<SocketAddrV4>().ok().map(|a| SocketAddr::V4(if a.port() == crate::WEB_PORT { SocketAddrV4::new(*a.ip(), PORT) } else { a }))
}

/// Try every address of our own /24. Works where broadcast is filtered.
pub async fn sweep(n: &N) -> usize {
    use futures::StreamExt;
    if let Ok(s) = open_socket() { let _ = s.writable().await; send_all(&s, &beacon(n, true, false)); }
    let mut all = vec![];
    for (ip, _) in ifaces() {
        let o = ip.octets();
        for h in 1..255u8 { let a = Ipv4Addr::new(o[0], o[1], o[2], h); if a != ip { all.push(SocketAddr::from((a, PORT))); } }
    }
    futures::stream::iter(all).map(|a| async move {
        matches!(tokio::time::timeout(Duration::from_millis(500), tokio::net::TcpStream::connect(a)).await, Ok(Ok(_))) && peers::meet(n, a, Duration::from_secs(2)).await.is_ok()
    }).buffer_unordered(64).filter(|b| futures::future::ready(*b)).count().await
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn addresses() {
        assert_eq!(parse_addr("192.168.0.5").unwrap().to_string(), "192.168.0.5:47800");
        assert_eq!(parse_addr("http://192.168.0.5:47801/").unwrap().to_string(), "192.168.0.5:47800");
        assert_eq!(parse_addr("192.168.0.5:5000").unwrap().to_string(), "192.168.0.5:5000");
        assert!(parse_addr("hello").is_none());
    }
}
