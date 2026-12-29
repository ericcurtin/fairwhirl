// SPDX-License-Identifier: Apache-2.0
//! A made-up place for releases, with TLS and with faults on request.
#![allow(dead_code)]

use fairwhirl_update::{Block, PIECES, Updater, Version, Web, make};
use rustls::{ServerConfig, ServerConnection, StreamOwned, pki_types::PrivateKeyDer};
use std::{
    fs,
    io::{BufRead, BufReader, Write},
    net::{TcpListener, TcpStream},
    path::{Path, PathBuf},
    sync::{Arc, Mutex},
    thread,
    time::Duration,
};

#[derive(Default)]
pub struct Faults {
    /// Breaks off after so many bytes of a file, this many times.
    pub cut: Option<(usize, u32)>,
    /// One byte in the middle is another one, so many times.
    pub spoil: u32,
    /// The address that the first one leads to is no good any more, so many times.
    pub expired: u32,
    /// Waits after every part, in milliseconds.
    pub slow: u64,
    /// Sends nothing more after so many bytes of an answer, as long as this is set.
    pub hold: Option<usize>,
    /// Sends whole files whatever is asked.
    pub whole: bool,
    /// Sends the player on to a place without TLS.
    pub plain: bool,
    /// What was asked for: the path and the first byte.
    pub asked: Vec<(String, u64)>,
}

pub struct Server {
    pub port: u16,
    pub cert: Vec<u8>,
    pub dir: PathBuf,
    pub faults: Arc<Mutex<Faults>>,
    pub key: make::Key,
}

/// An empty folder of its own.
pub fn folder(name: &str) -> PathBuf {
    let d = std::env::temp_dir().join(format!("fairwhirl-update-{}-{name}", std::process::id()));
    fs::remove_dir_all(&d).ok();
    fs::create_dir_all(&d).unwrap();
    d
}

pub fn key() -> make::Key {
    make::Key::read(&rcgen::KeyPair::generate_for(&rcgen::PKCS_ED25519).unwrap().serialize_pem()).unwrap()
}

impl Server {
    #[allow(deprecated)]
    pub fn new(name: &str) -> Self {
        let own = rcgen::generate_simple_self_signed(["localhost".to_string()]).unwrap();
        let cert = own.cert.der().to_vec();
        let secret = PrivateKeyDer::try_from(own.signing_key.serialize_der()).unwrap();
        let ring = Arc::new(rustls::crypto::ring::default_provider());
        let tls = ServerConfig::builder_with_provider(ring).with_safe_default_protocol_versions().unwrap();
        let tls = Arc::new(tls.with_no_client_auth().with_single_cert(vec![cert.clone().into()], secret).unwrap());
        let listen = TcpListener::bind("localhost:0").unwrap();
        let (port, dir, faults) = (listen.local_addr().unwrap().port(), folder(name), Arc::<Mutex<Faults>>::default());
        let (d, f) = (dir.clone(), faults.clone());
        thread::spawn(move || {
            for s in listen.incoming().flatten() {
                let (tls, d, f) = (tls.clone(), d.clone(), f.clone());
                thread::spawn(move || answer(StreamOwned::new(ServerConnection::new(tls).unwrap(), s), &d, &f, port));
            }
        });
        Self { port, cert, dir, faults, key: key() }
    }

    pub fn releases(&self) -> String {
        format!("https://localhost:{}/releases", self.port)
    }

    pub fn updater(&self, own: &str) -> Updater {
        Updater {
            web: Web::trusting(self.cert.clone()),
            releases: self.releases(),
            keys: vec![self.key.public().leak()],
            package: "test".into(),
            own: own.parse().unwrap(),
        }
    }

    /// Makes a release of a file or a folder and calls it the newest.
    pub fn publish(&self, version: &str, package: &Path) {
        let public = self.key.public();
        let before = fs::read_to_string(self.dir.join("latest")).unwrap_or("none".into());
        let last = make::last(&self.dir.join(before), &[&public]).unwrap();
        let version: Version = version.parse().unwrap();
        let p = make::Package::read("test", package).unwrap();
        let get = |b: &Block| {
            let all = fs::read(self.dir.join(format!("v{}/{PIECES}", b.release)))?;
            Ok(all[b.at as usize..][..b.bytes as usize].to_vec())
        };
        make::make(version, &last, &[p], &self.key, &self.dir.join(format!("v{version}")), &get).unwrap();
        fs::write(self.dir.join("latest"), format!("v{version}")).unwrap();
    }

    pub fn set(&self, f: Faults) {
        *self.faults.lock().unwrap() = f;
    }
}

fn answer(mut s: StreamOwned<ServerConnection, TcpStream>, dir: &Path, faults: &Mutex<Faults>, port: u16) -> Option<()> {
    let mut lines = BufReader::new(&mut s).lines();
    let first = lines.next()?.ok()?;
    let path = first.split(' ').nth(1)?.to_string();
    let mut from = None;
    for l in lines.map_while(Result::ok).take_while(|l| !l.is_empty()) {
        if let Some(r) = l.strip_prefix("Range: bytes=") {
            let (a, b) = r.split_once('-')?;
            from = Some((a.parse::<usize>().ok()?, b.parse::<usize>().ok()?));
        }
    }
    let mut f = faults.lock().unwrap();
    f.asked.push((path.clone(), from.map_or(0, |r| r.0 as u64)));
    // As the real one: the newest is somewhere else, and the files are on another server.
    let on = if let Some(file) = path.strip_prefix("/releases/latest/download/") {
        let v = fs::read_to_string(dir.join("latest")).ok()?;
        Some(format!("/releases/download/{v}/{file}"))
    } else {
        let http = if f.plain { "http" } else { "https" };
        path.strip_prefix("/releases/download/").map(|p| format!("{http}://localhost:{port}/store/{p}?a=b%20c"))
    };
    if let Some(on) = on {
        s.write_all(format!("HTTP/1.1 302 Found\r\nLocation: {on}\r\nContent-Length: 0\r\n\r\n").as_bytes()).ok()?;
        return s.flush().ok();
    }
    if f.expired > 0 {
        f.expired -= 1;
        s.write_all(b"HTTP/1.1 403 Forbidden\r\nContent-Length: 0\r\n\r\n").ok()?;
        return s.flush().ok();
    }
    let Ok(all) = fs::read(dir.join(path.strip_prefix("/store/")?.split('?').next()?)) else {
        s.write_all(b"HTTP/1.1 404 Not Found\r\nContent-Length: 0\r\n\r\n").ok()?;
        return s.flush().ok();
    };
    let (head, body) = match from.filter(|_| !f.whole) {
        Some((a, b)) => (format!("206 Partial Content\r\nContent-Range: bytes {a}-{b}/{}", all.len()), &all[a..=b]),
        None => ("200 OK".into(), &all[..]),
    };
    s.write_all(format!("HTTP/1.1 {head}\r\nContent-Length: {}\r\n\r\n", body.len()).as_bytes()).ok()?;
    let (mut most, mut body) = (body.len(), body.to_vec());
    if f.spoil > 0 && [".bin", ".fwcourse"].iter().any(|e| path.contains(e)) {
        f.spoil -= 1;
        body[most / 2] ^= 1;
    }
    let slow = Duration::from_millis(f.slow);
    let hold = f.hold.filter(|n| *n < most);
    most = hold.unwrap_or(most);
    if let Some((n, times)) = f.cut.as_mut().filter(|c| c.1 > 0 && c.0 < body.len()) {
        *times -= 1;
        most = *n;
    }
    drop(f);
    for part in body[..most].chunks(16 << 10) {
        s.write_all(part).ok()?;
        thread::sleep(slow);
    }
    s.flush().ok()?;
    while hold.is_some() && faults.lock().unwrap().hold.is_some() {
        thread::sleep(Duration::from_millis(20));
    }
    s.conn.send_close_notify();
    s.flush().ok()
}

/// Noise that is always the same.
pub fn noise(n: usize, seed: u64) -> Vec<u8> {
    let mut s = seed;
    std::iter::repeat_with(|| {
        s = s.wrapping_mul(6_364_136_223_846_793_005).wrapping_add(1_442_695_040_888_963_407);
        (s >> 56) as u8
    })
    .take(n)
    .collect()
}
