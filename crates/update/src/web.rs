// SPDX-License-Identifier: Apache-2.0
//! Just enough of HTTP to fetch a file, and only over TLS.

use crate::{Fault, Result};
use rustls::{ClientConfig, ClientConnection, StreamOwned, pki_types::ServerName};
use std::{
    io::{BufRead, BufReader, Read, Write},
    net::{TcpStream, ToSocketAddrs},
    sync::Arc,
    time::{Duration, Instant},
};

/// For one answer of the network, and for a small file as a whole.
const PATIENCE: Duration = Duration::from_secs(20);
const SMALL: Duration = Duration::from_secs(120);
const JUMPS: usize = 5;
const MOST_LINES: u64 = 64 << 10;

pub struct Web {
    tls: Arc<ClientConfig>,
}

/// What a server sent.
pub struct Answer {
    /// The first byte of the file that comes.
    pub from: u64,
    pub body: Box<dyn Read>,
}

fn net(e: impl std::fmt::Display) -> Fault {
    Fault::Net(e.to_string())
}

/// The other one is large and needs CMake. Lists are signed, so TLS is only the second lock.
#[allow(deprecated)]
fn config() -> rustls::ConfigBuilder<ClientConfig, rustls::WantsVerifier> {
    let ring = Arc::new(rustls::crypto::ring::default_provider());
    ClientConfig::builder_with_provider(ring).with_safe_default_protocol_versions().expect("ring can do both")
}

/// Host, port and path of an https address.
fn parts(url: &str) -> Result<(&str, u16, &str)> {
    let bad = || Fault::Bad(format!("the address {url:?}"));
    let rest = url.strip_prefix("https://").ok_or_else(bad)?;
    if !url.bytes().all(|b| b.is_ascii_graphic()) {
        return Err(bad());
    }
    let (host, path) = rest.find('/').map_or((rest, "/"), |i| rest.split_at(i));
    let (name, port) = match host.split_once(':') {
        Some((n, p)) => (n, p.parse().map_err(|_| bad())?),
        None => (host, 443),
    };
    if name.is_empty() || name.contains(['@', '?', '#']) {
        return Err(bad());
    }
    Ok((name, port, path.split('#').next().unwrap_or(path)))
}

/// The answer's first line and the lines after it, with names in small letters.
fn lines(r: &mut impl BufRead) -> Result<(u16, Vec<(String, String)>)> {
    let (mut r, begin) = (r.take(MOST_LINES), Instant::now());
    let mut line = || -> Result<String> {
        if begin.elapsed() > SMALL {
            return Err(net("too slow"));
        }
        let mut s = String::new();
        r.read_line(&mut s).map_err(net)?;
        if s.ends_with('\n') { Ok(s.trim_end().to_string()) } else { Err(net("the answer is not whole")) }
    };
    let first = line()?;
    let mut words = first.split(' ');
    let code = match (words.next(), words.next().and_then(|c| c.parse().ok())) {
        (Some(v), Some(c)) if v.starts_with("HTTP/1.") => c,
        _ => return Err(net("not HTTP")),
    };
    let mut all = Vec::new();
    loop {
        let l = line()?;
        if l.is_empty() {
            return Ok((code, all));
        }
        if let Some((k, v)) = l.split_once(':') {
            all.push((k.to_ascii_lowercase(), v.trim().to_string()));
        }
    }
}

impl Web {
    /// For the game. Builds for tests know another certificate (base64) and nobody else.
    pub fn usual() -> Result<Self> {
        let Some(c) = option_env!("FAIRWHIRL_TEST_CERT") else { return Self::new() };
        use base64::{Engine, engine::general_purpose::STANDARD};
        Ok(Self::trusting(STANDARD.decode(c).map_err(net)?))
    }

    /// Trusts whom the system trusts.
    #[cfg(not(target_os = "android"))]
    pub fn new() -> Result<Self> {
        use rustls_platform_verifier::BuilderVerifierExt;
        Ok(Self { tls: Arc::new(config().with_platform_verifier().map_err(net)?.with_no_client_auth()) })
    }

    #[cfg(target_os = "android")]
    pub fn new() -> Result<Self> {
        use rustls::pki_types::{CertificateDer, pem::PemObject};
        let mut roots = rustls::RootCertStore::empty();
        // The first one is newer, from Android 14 on.
        for dir in ["/apex/com.android.conscrypt/cacerts", "/system/etc/security/cacerts"] {
            for f in std::fs::read_dir(dir).into_iter().flatten().flatten() {
                roots.add_parsable_certificates(CertificateDer::from_pem_file(f.path()));
            }
            if !roots.is_empty() {
                break;
            }
        }
        Ok(Self { tls: Arc::new(config().with_root_certificates(roots).with_no_client_auth()) })
    }

    /// For tests: trusts only this certificate.
    pub fn trusting(cert: Vec<u8>) -> Self {
        let mut roots = rustls::RootCertStore::empty();
        roots.add(cert.into()).expect("a certificate");
        Self { tls: Arc::new(config().with_root_certificates(roots).with_no_client_auth()) }
    }

    fn open(&self, host: &str, port: u16) -> Result<StreamOwned<ClientConnection, TcpStream>> {
        let mut last = net("no such computer");
        for a in (host, port).to_socket_addrs().map_err(net)? {
            match TcpStream::connect_timeout(&a, PATIENCE) {
                Ok(s) => {
                    s.set_read_timeout(Some(PATIENCE)).map_err(net)?;
                    s.set_write_timeout(Some(PATIENCE)).map_err(net)?;
                    let name = ServerName::try_from(host.to_string()).map_err(net)?;
                    return Ok(StreamOwned::new(ClientConnection::new(self.tls.clone(), name).map_err(net)?, s));
                }
                Err(e) => last = net(e),
            }
        }
        Err(last)
    }

    /// Asks for a file, or for `bytes` of it from `from` on. Nothing is sent but the question.
    pub fn get(&self, url: &str, range: Option<(u64, u64)>) -> Result<Answer> {
        let mut url = url.to_string();
        for _ in 0..JUMPS {
            let (host, port, path) = parts(&url)?;
            let mut s = self.open(host, port)?;
            let at = if port == 443 { host.to_string() } else { format!("{host}:{port}") };
            let part = range.map_or(String::new(), |(from, n)| format!("Range: bytes={from}-{}\r\n", from + n - 1));
            let ask = format!(
                "GET {path} HTTP/1.1\r\nHost: {at}\r\nUser-Agent: Fairwhirl\r\nAccept: */*\r\nConnection: close\r\n{part}\r\n"
            );
            s.write_all(ask.as_bytes()).and_then(|_| s.flush()).map_err(net)?;
            let mut r = BufReader::new(s);
            let (code, all) = lines(&mut r)?;
            let get = |k: &str| all.iter().find(|h| h.0 == k).map(|h| h.1.as_str());
            match code {
                301 | 302 | 303 | 307 | 308 => {
                    let to = get("location").ok_or(net("a way without an end"))?;
                    url = if to.starts_with('/') { format!("https://{at}{to}") } else { to.to_string() };
                }
                200 | 206 => {
                    let from = if code == 206 {
                        let r = get("content-range").and_then(|v| v.strip_prefix("bytes ")?.split('-').next()?.parse().ok());
                        r.ok_or(net("which part is this?"))?
                    } else {
                        0
                    };
                    let body: Box<dyn Read> = if get("transfer-encoding").is_some_and(|v| v.eq_ignore_ascii_case("chunked")) {
                        Box::new(Chunks { r, left: 0, begun: false })
                    } else {
                        let left = get("content-length").and_then(|v| v.parse().ok()).ok_or(net("how long?"))?;
                        Box::new(Whole { r, left })
                    };
                    return Ok(Answer { from, body });
                }
                _ => return Err(net(format!("the server says {code}"))),
            }
        }
        Err(net("sent from one place to the next"))
    }

    /// A small file.
    pub fn small(&self, url: &str, most: u64) -> Result<Vec<u8>> {
        let (mut all, mut buf, begin) = (Vec::new(), [0; 16 << 10], Instant::now());
        let mut body = self.get(url, None)?.body.take(most + 1);
        loop {
            match body.read(&mut buf).map_err(net)? {
                0 => break,
                _ if begin.elapsed() > SMALL => return Err(net("too slow")),
                n => all.extend(&buf[..n]),
            }
        }
        if all.len() as u64 > most { Err(Fault::Bad(format!("{url} is too large"))) } else { Ok(all) }
    }
}

fn cut_off() -> std::io::Error {
    std::io::Error::new(std::io::ErrorKind::UnexpectedEof, "the connection broke off")
}

/// Exactly as many bytes as were promised.
struct Whole<R> {
    r: R,
    left: u64,
}

impl<R: Read> Read for Whole<R> {
    fn read(&mut self, buf: &mut [u8]) -> std::io::Result<usize> {
        let most = buf.len().min(self.left.try_into().unwrap_or(usize::MAX));
        if most == 0 {
            return Ok(0);
        }
        let n = self.r.read(&mut buf[..most])?;
        self.left -= n as u64;
        if n == 0 { Err(cut_off()) } else { Ok(n) }
    }
}

/// Parts with their length in front, up to an empty one.
struct Chunks<R> {
    r: R,
    left: u64,
    begun: bool,
}

impl<R: BufRead> Read for Chunks<R> {
    fn read(&mut self, buf: &mut [u8]) -> std::io::Result<usize> {
        if buf.is_empty() {
            return Ok(0);
        }
        if self.left == 0 {
            let mut line = String::new();
            if self.begun {
                (&mut self.r).take(2).read_line(&mut line)?;
                line.clear();
            }
            (&mut self.r).take(1024).read_line(&mut line)?;
            let size = line.trim().split(';').next().unwrap_or_default();
            self.left = u64::from_str_radix(size, 16).map_err(|_| cut_off())?;
            self.begun = true;
            if self.left == 0 {
                // Stays at the end.
                (self.begun, self.left) = (false, 0);
                return Ok(0);
            }
        }
        let most = buf.len().min(self.left.try_into().unwrap_or(usize::MAX));
        let n = self.r.read(&mut buf[..most])?;
        self.left -= n as u64;
        if n == 0 { Err(cut_off()) } else { Ok(n) }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_https() {
        assert_eq!(parts("https://a.b/c?d=e").unwrap(), ("a.b", 443, "/c?d=e"));
        assert_eq!(parts("https://a.b:8443").unwrap(), ("a.b", 8443, "/"));
        for bad in ["http://a.b/c", "file:///etc/passwd", "https://", "https://a b/", "https://u@a.b/", "https://a.b:x/", "//a.b"]
        {
            assert!(matches!(parts(bad), Err(Fault::Bad(_))), "{bad}");
        }
        assert!(parts("https://a.b/\r\nX: y").is_err());
    }

    #[test]
    fn bodies_end_where_they_should() {
        let mut s = String::new();
        let whole = |t: &'static str, left| Whole { r: t.as_bytes(), left };
        whole("hello and more", 5).read_to_string(&mut s).unwrap();
        assert_eq!(s, "hello");
        assert!(whole("hel", 5).read_to_string(&mut s).is_err());
        let chunks = |t: &'static str| Chunks { r: t.as_bytes(), left: 0, begun: false };
        s.clear();
        chunks("5\r\nhello\r\n1;x=y\r\n!\r\n0\r\n\r\n").read_to_string(&mut s).unwrap();
        assert_eq!(s, "hello!");
        for broken in ["", "5\r\nhel", "5\r\nhello\r\n", "x\r\n"] {
            assert!(chunks(broken).read_to_string(&mut s).is_err(), "{broken:?}");
        }
    }
}
