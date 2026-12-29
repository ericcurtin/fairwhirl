// SPDX-License-Identifier: Apache-2.0
//! A server for Open Connect v1, the protocol of connector programs.
use crate::link::{Hand, Link, Setup, State};
use crate::shot::Measurements;
use fairwhirl_core::{
    Club, Measured, Value as Number,
    units::{MPH, YARD},
};
use serde_json::{Value, json};
use socket2::{Domain, Socket, Type};
use std::collections::VecDeque;
use std::io::{self, ErrorKind, Read, Write};
use std::net::{IpAddr, Ipv4Addr, SocketAddr, TcpListener, TcpStream};
use std::time::{Duration, Instant};

const MAX_CLIENTS: usize = 8;
/// A message is under 1 KB. More than this without one is garbage.
const MAX_BUFFER: usize = 64 * 1024;
/// Many clients read one message at a time and choke on two at once.
const GAP: Duration = Duration::from_millis(60);

/// Windows and macOS let one program take 127.0.0.1 while another has the same
/// port on every address, so ask for every address first.
fn open(ip: IpAddr, port: u16) -> io::Result<TcpListener> {
    if port != 0 {
        let probe = Socket::new(Domain::IPV4, Type::STREAM, None)?;
        #[cfg(unix)]
        probe.set_reuse_address(true)?;
        match probe.bind(&SocketAddr::from((Ipv4Addr::UNSPECIFIED, port)).into()) {
            Err(e) if e.kind() == ErrorKind::AddrInUse => return Err(e),
            _ => {}
        }
    }
    let l = TcpListener::bind((ip, port))?;
    l.set_nonblocking(true)?;
    Ok(l)
}

/// The next free port, above 1024 when low ports are not allowed.
fn free_port(ip: IpAddr, taken: u16, low: bool) -> Option<u16> {
    let near = (taken.saturating_add(1)..=taken.saturating_add(20)).filter(|p| low || *p > 1024);
    near.chain(9210..9260).find(|p| *p != taken && open(ip, *p).is_ok())
}

pub(crate) fn run(link: &Link, port: u16, lan: bool) {
    let ip = IpAddr::from(if lan { Ipv4Addr::UNSPECIFIED } else { Ipv4Addr::LOCALHOST });
    let mut kept = "";
    let listener = open(ip, port).or_else(|e| {
        // Phones never open a port below 1024, and Linux only for administrators: a free one does as well.
        let low = e.kind() == ErrorKind::PermissionDenied && port < 1024 && cfg!(unix);
        let l = open(ip, free_port(ip, port, false).filter(|_| low).ok_or(e)?)?;
        kept = " Set that port in it, too.";
        Ok::<_, io::Error>(l)
    });
    let listener = match listener {
        Ok(l) => l,
        Err(e) => {
            let denied = e.kind() == ErrorKind::PermissionDenied;
            let why = match e.kind() {
                ErrorKind::AddrInUse => format!("Port {port} is already used by another program."),
                ErrorKind::PermissionDenied => format!("The system does not allow port {port}."),
                _ => format!("Port {port} could not be opened ({e})."),
            };
            let free = free_port(ip, port, !denied);
            let fix = free.map_or("Close other golf programs and try again.".into(), |p| {
                format!("Port {p} is free. Use it here and in the connector program.")
            });
            link.update(|s| (s.state, s.message, s.free_port) = (State::Error, format!("{why} {fix}"), free));
            return;
        }
    };
    let port = listener.local_addr().map_or(port, |a| a.port());
    let place = if lan { format!("port {port}, open to your whole network") } else { format!("127.0.0.1, port {port}") };
    let mut clients: Vec<Client> = Vec::new();
    while !link.stopped() {
        let mut busy = false;
        while let Ok((stream, _)) = listener.accept() {
            if stream.set_nonblocking(true).is_ok() {
                let _ = stream.set_nodelay(true);
                if clients.len() == MAX_CLIENTS {
                    clients.remove(0);
                }
                clients.push(Client::new(stream));
                link.connected();
                busy = true;
            }
        }
        let setup = link.setup();
        clients.retain_mut(|c| match c.step(link, Player::of(&setup)) {
            Ok(b) => {
                busy |= b;
                true
            }
            Err(_) => false,
        });
        let talking: Vec<_> = clients.iter().filter(|c| c.heard).collect();
        link.update(|s| {
            s.port = Some(port);
            s.device = (!talking.is_empty()).then(|| talking.iter().map(|c| c.name.as_str()).collect::<Vec<_>>().join(", "));
            (s.state, s.message) = if talking.iter().any(|c| c.ready) {
                (State::Ready, "Ready. Hit away.".into())
            } else if !talking.is_empty() {
                (State::Connected, "The connector is here, but its monitor is not ready yet.".into())
            } else if !clients.is_empty() {
                (State::Connecting, "A connector program is joining.".into())
            } else {
                (State::Searching, format!("Waiting for a connector program on {place}.{kept}"))
            };
        });
        if !busy {
            link.wait(Duration::from_millis(if clients.is_empty() { 30 } else { 4 }));
        }
    }
}

/// What a connector is told about the next shot.
#[derive(Clone, Copy, PartialEq)]
struct Player {
    hand: Hand,
    club: Club,
    /// Whole yards to the flag, 0 when nobody knows.
    left: f64,
}

impl Player {
    fn of(s: &Setup) -> Self {
        let left = s.to_pin_m.filter(|m| m.is_finite() && *m > 0.0).map_or(0.0, |m| (m / YARD).round().max(1.0));
        Self { hand: s.hand, club: s.club, left }
    }
}

struct Client {
    stream: TcpStream,
    buf: Vec<u8>,
    out: VecDeque<Vec<u8>>,
    sent: Option<Instant>,
    name: String,
    heard: bool,
    ready: bool,
    told: Option<Player>,
}

impl Client {
    fn new(stream: TcpStream) -> Self {
        Self {
            stream,
            buf: Vec::new(),
            out: VecDeque::new(),
            sent: None,
            name: "Connector".into(),
            heard: false,
            ready: true,
            told: None,
        }
    }

    /// One pass. True when there was something to do, an error when it left.
    fn step(&mut self, link: &Link, player: Player) -> io::Result<bool> {
        let mut chunk = [0; 4096];
        let mut gone = false;
        let mut busy = false;
        // A few reads at most, so that one noisy client cannot starve the rest.
        for _ in 0..8 {
            match self.stream.read(&mut chunk) {
                Ok(0) => gone = true,
                Ok(n) => {
                    self.buf.extend_from_slice(&chunk[..n]);
                    busy = true;
                    continue;
                }
                Err(e) if e.kind() == ErrorKind::Interrupted => continue,
                Err(e) if e.kind() == ErrorKind::WouldBlock => {}
                Err(_) => gone = true,
            }
            break;
        }
        // A web page can post to a local port. Do not let it play.
        if !self.heard && [&b"GET "[..], b"POST ", b"PUT ", b"OPTIONS "].iter().any(|m| self.buf.starts_with(m)) {
            return Err(ErrorKind::InvalidData.into());
        }
        if busy {
            let (messages, bad) = split(&mut self.buf);
            for m in &messages {
                self.handle(link, m);
            }
            if bad {
                self.reply(json!({"Code": 501, "Message": "Bad format"}));
            }
        }
        if gone {
            return Err(ErrorKind::ConnectionReset.into());
        }
        if self.heard && self.told != Some(player) {
            self.told = Some(player);
            let hand = if player.hand == Hand::Left { "LH" } else { "RH" };
            let info = json!({"Handed": hand, "Club": code(player.club), "DistanceToTarget": player.left});
            self.reply(json!({"Code": 201, "Message": "Player Information", "Player": info}));
        }
        self.flush()?;
        Ok(busy)
    }

    fn handle(&mut self, link: &Link, msg: &Value) {
        let options = get(msg, "ShotDataOptions");
        let flag = |k: &str| options.and_then(|o| get(o, k)).and_then(Value::as_bool);
        self.heard = true;
        if let Some(id) = get(msg, "DeviceID").and_then(Value::as_str).filter(|s| !s.trim().is_empty()) {
            self.name = id.trim().chars().filter(|c| !c.is_control()).take(40).collect();
        }
        self.ready = flag("LaunchMonitorIsReady").unwrap_or(self.ready);
        let shot = if flag("IsHeartBeat") == Some(true) { None } else { read_shot(msg, &flag) };
        if let Some(m) = shot {
            let number = get(msg, "ShotNumber").and_then(number).unwrap_or(0.0);
            link.shot(&self.name, number.to_bits(), m);
        }
        let text = if shot.is_some() { "Shot received successfully" } else { "Heartbeat received" };
        self.reply(json!({"Code": 200, "Message": text}));
    }

    fn reply(&mut self, v: Value) {
        self.out.push_back(v.to_string().into_bytes());
    }

    fn flush(&mut self) -> io::Result<()> {
        // A client that never reads its replies is broken.
        if self.out.len() > 500 {
            return Err(ErrorKind::WriteZero.into());
        }
        if self.sent.is_some_and(|t| t.elapsed() < GAP) {
            return Ok(());
        }
        let Some(m) = self.out.front_mut() else { return Ok(()) };
        match self.stream.write(m) {
            Ok(n) if n < m.len() => drop(m.drain(..n)),
            Ok(_) => {
                self.out.pop_front();
                self.sent = Some(Instant::now());
            }
            Err(e) if matches!(e.kind(), ErrorKind::WouldBlock | ErrorKind::Interrupted) => {}
            Err(e) => return Err(e),
        }
        Ok(())
    }
}

/// Take the complete JSON objects out of `buf` and leave an unfinished one.
/// Also says whether anything else was thrown away.
fn split(buf: &mut Vec<u8>) -> (Vec<Value>, bool) {
    let (mut found, mut bad, mut at) = (Vec::new(), false, 0);
    while at < buf.len() {
        let rest = &buf[at..];
        let Some(skip) = rest.iter().position(|b| *b == b'{') else {
            bad |= rest.iter().any(|b| !b.is_ascii_whitespace() && *b != 0);
            at = buf.len();
            break;
        };
        bad |= rest[..skip].iter().any(|b| !b.is_ascii_whitespace() && *b != 0);
        at += skip;
        let mut stream = serde_json::Deserializer::from_slice(&buf[at..]).into_iter::<Value>();
        match stream.next() {
            Some(Ok(v)) => {
                at += stream.byte_offset();
                found.push(v);
            }
            Some(Err(e)) if e.is_eof() => break,
            // Broken: carry on at the next brace.
            _ => (at, bad) = (at + 1, true),
        }
    }
    buf.drain(..at);
    if buf.len() > MAX_BUFFER {
        buf.clear();
        bad = true;
    }
    (found, bad)
}

/// Field names differ in case between programs ("APIversion", "APIVersion").
fn get<'a>(v: &'a Value, key: &str) -> Option<&'a Value> {
    v.as_object()?.iter().find(|(k, _)| k.eq_ignore_ascii_case(key)).map(|(_, v)| v)
}

fn number(v: &Value) -> Option<f64> {
    v.as_f64().or_else(|| v.as_str()?.trim().parse().ok())
}

/// `None` when the message holds neither a shot nor a swing. The protocol
/// always sends every field, so a zero often means "not measured".
fn read_shot(msg: &Value, flag: &dyn Fn(&str) -> Option<bool>) -> Option<Measurements> {
    let block = |name, says| get(msg, name).filter(|b| b.is_object() && flag(says) != Some(false));
    let (ball, club) = (block("BallData", "ContainsBallData"), block("ClubData", "ContainsClubData"));
    let read = |b: Option<&Value>, k| get(b?, k).and_then(number);
    let set = |b, k| read(b, k).filter(|v| *v != 0.0);
    let club_speed = set(club, "Speed").or(set(club, "SpeedAtImpact")).map(|v| v * MPH);
    if ball.is_none() && club_speed.is_none() {
        return None;
    }
    let metres = get(msg, "Units").and_then(Value::as_str).is_some_and(|u| u.to_ascii_lowercase().starts_with("met"));
    let spin = set(ball, "TotalSpin");
    let (back, side) = (set(ball, "BackSpin"), read(ball, "SideSpin"));
    let axis = read(ball, "SpinAxis").filter(|_| spin.is_some());
    // Some programs send the total with the sides and leave the axis at zero.
    let axis = match (axis, back, side) {
        (None | Some(0.0), Some(b), Some(s)) if s != 0.0 => Some(s.atan2(b.abs()).to_degrees()),
        _ => axis,
    };
    let [path, face, attack] = ["Path", "FaceToTarget", "AngleOfAttack"].map(|k| read(club, k));
    let mut more = Measured::default();
    for (v, key, unit) in [
        (Number::Loft, "Loft", 1.0),
        (Number::Lie, "Lie", 1.0),
        (Number::ImpactSpeed, "SpeedAtImpact", MPH),
        (Number::ImpactAcross, "HorizontalFaceImpact", 1.0),
        (Number::ImpactHigh, "VerticalFaceImpact", 1.0),
        (Number::Closure, "ClosureRate", 1.0),
    ] {
        more.set(v, set(club, key).map(|x| x * unit));
    }
    Some(Measurements {
        ball_speed: read(ball, "Speed").map(|v| v * MPH),
        angle: read(ball, "VLA").filter(|v| *v != 0.0),
        direction: read(ball, "HLA"),
        spin,
        axis,
        backspin: back,
        sidespin: side.filter(|_| back.is_some()),
        club_speed,
        path,
        face,
        attack,
        carry: set(ball, "CarryDistance").map(|v| if metres { v } else { v * YARD }),
        spin_estimated: false,
        more,
    })
}

fn code(club: Club) -> &'static str {
    match club {
        Club::Driver => "DR",
        Club::Wood3 => "W3",
        Club::Wood5 => "W5",
        Club::Hybrid4 => "H4",
        Club::Iron4 => "I4",
        Club::Iron5 => "I5",
        Club::Iron6 => "I6",
        Club::Iron7 => "I7",
        Club::Iron8 => "I8",
        Club::Iron9 => "I9",
        Club::Pitching => "PW",
        Club::Gap => "GW",
        Club::Sand => "SW",
        Club::Lob => "LW",
        Club::Putter => "PT",
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::link::testing::{rejected, shot, state, until};
    use crate::{DEFAULT_PORT, Event, Reject, Sensor, Source};
    use fairwhirl_core::Rng;

    fn server(setup: Setup) -> (Sensor, u16) {
        let mut s = Sensor::start(Source::OpenConnect { port: 0, lan: false }, setup);
        let text = state(&mut s, State::Searching).message;
        let port = text.trim_end_matches('.').rsplit(' ').next().unwrap().parse().unwrap();
        (s, port)
    }

    struct Peer(TcpStream);
    impl Peer {
        fn new(port: u16) -> Self {
            let s = TcpStream::connect((Ipv4Addr::LOCALHOST, port)).unwrap();
            s.set_read_timeout(Some(Duration::from_secs(5))).unwrap();
            Self(s)
        }
        fn send(&mut self, text: &str) {
            self.0.write_all(text.as_bytes()).unwrap();
        }
        /// One read must hold exactly one message.
        fn reply(&mut self) -> Value {
            let mut b = [0; 4096];
            let n = self.0.read(&mut b).unwrap();
            serde_json::from_slice(&b[..n]).unwrap_or_else(|e| panic!("{e}: {:?}", String::from_utf8_lossy(&b[..n])))
        }
    }

    fn message(device: &str, number: u32, speed: f64) -> String {
        json!({
            "DeviceID": device, "Units": "Yards", "ShotNumber": number, "APIversion": "1",
            "BallData": {"Speed": speed, "SpinAxis": -13.2, "TotalSpin": 3250.0, "BackSpin": 0.0, "SideSpin": 0.0,
                "HLA": 2.3, "VLA": 14.3, "CarryDistance": 200.0},
            "ClubData": {"Speed": 100.0, "AngleOfAttack": -1.0, "FaceToTarget": 1.0, "Path": 0.5},
            "ShotDataOptions": {"ContainsBallData": true, "ContainsClubData": true, "LaunchMonitorIsReady": true,
                "LaunchMonitorBallDetected": true, "IsHeartBeat": false}
        })
        .to_string()
    }
    fn heartbeat(device: &str, ready: bool) -> String {
        json!({"DeviceID": device, "ShotNumber": 0, "ShotDataOptions": {"ContainsBallData": false,
            "ContainsClubData": false, "LaunchMonitorIsReady": ready, "IsHeartBeat": true}})
        .to_string()
    }

    #[test]
    fn a_whole_visit() {
        let (mut s, port) = server(Setup { hand: Hand::Left, ..Default::default() });
        let mut p = Peer::new(port);
        p.send(&heartbeat("visit", false));
        assert_eq!(p.reply()["Code"], 200);
        assert_eq!(
            p.reply(),
            json!({"Code": 201, "Message": "Player Information", "Player": {"Handed": "LH", "Club": "DR", "DistanceToTarget": 0.0}})
        );
        assert_eq!(state(&mut s, State::Connected).device.as_deref(), Some("visit"));
        p.send(&heartbeat("visit", true));
        assert_eq!(p.reply()["Code"], 200);
        state(&mut s, State::Ready);
        s.update(|x| x.club = Club::Putter);
        assert_eq!(p.reply()["Player"]["Club"], "PT");
        s.update(|x| x.club = Club::Wood3);
        assert_eq!(p.reply()["Player"]["Club"], "W3");
        s.update(|x| x.to_pin_m = Some(150.0 * YARD));
        assert_eq!(p.reply()["Player"], json!({"Handed": "LH", "Club": "W3", "DistanceToTarget": 150.0}));
        p.send(&message("visit", 13, 147.5));
        assert_eq!(p.reply()["Message"], "Shot received successfully");
        let x = shot(&mut s);
        let l = x.reading().launch;
        assert!((l.speed - 147.5 * MPH).abs() < 1e-9 && !x.putt);
        assert_eq!((l.angle, l.direction, l.spin, l.axis), (14.3, 2.3, 3250.0, -13.2));
        assert_eq!((x.measured.face, x.measured.path, x.measured.attack), (Some(1.0), Some(0.5), Some(-1.0)));
        assert!((x.measured.carry.unwrap() - 200.0 * YARD).abs() < 1e-9);
        drop(p);
        state(&mut s, State::Searching);
    }

    /// All of the protocol's club data, and nothing where there is only the zero of a field nobody filled in.
    #[test]
    fn every_club_value_arrives() {
        let read = |club: Value| {
            let m = read_shot(&json!({"BallData": {"Speed": 100.0}, "ClubData": club}), &|_| None).unwrap();
            let (ball_speed, measured) = m.check(false).unwrap();
            crate::Shot { id: 1, source: "t", device: "t".into(), putt: false, ball_speed, measured }.numbers()
        };
        let n = read(json!({"Speed": 80.0, "AngleOfAttack": -4.0, "FaceToTarget": 2.0, "Lie": 1.5, "Loft": 21.0, "Path": -1.0,
            "SpeedAtImpact": 79.0, "VerticalFaceImpact": -3.0, "HorizontalFaceImpact": 6.0, "ClosureRate": 2100.0}));
        for (v, want) in [
            (Number::Attack, -4.0),
            (Number::FaceToPath, 3.0),
            (Number::Lie, 1.5),
            (Number::Loft, 21.0),
            (Number::ImpactSpeed, 79.0 * MPH),
            (Number::ImpactHigh, -3.0),
            (Number::ImpactAcross, 6.0),
            (Number::Closure, 2100.0),
        ] {
            assert!((n.sure(v).unwrap() - want).abs() < 1e-3, "{v:?} {n:?}");
        }
        let n = read(json!({"Speed": 80.0, "AngleOfAttack": 0.0, "FaceToTarget": 0.0, "Lie": 0.0, "Loft": 0.0, "Path": 0.0,
            "SpeedAtImpact": 0.0, "VerticalFaceImpact": 0.0, "HorizontalFaceImpact": 0.0, "ClosureRate": 0.0}));
        let there = |v: &Number| n.sure(*v).is_some();
        let all: Vec<_> = Number::ALL.iter().copied().filter(there).collect();
        assert_eq!(all, [Number::BallSpeed, Number::ClubSpeed, Number::Smash]);
    }

    #[test]
    fn split_and_joined_messages() {
        let (mut s, port) = server(Setup::default());
        let mut p = Peer::new(port);
        let text = message("bits", 1, 100.0);
        for part in text.as_bytes().chunks(97) {
            p.0.write_all(part).unwrap();
            p.0.flush().unwrap();
            std::thread::sleep(Duration::from_millis(6));
        }
        assert_eq!(shot(&mut s).measured.spin, Some(3250.0));
        p.send(&format!("{}{}\r\n{}", message("bits", 2, 101.0), heartbeat("bits", true), message("bits", 3, 102.0)));
        assert!((shot(&mut s).ball_speed - 101.0 * MPH).abs() < 1e-9);
        assert!((shot(&mut s).ball_speed - 102.0 * MPH).abs() < 1e-9);
        let codes: Vec<_> = (0..5).map(|_| p.reply()["Code"].as_u64().unwrap()).collect();
        assert_eq!(codes.iter().filter(|c| **c == 200).count(), 4);
        assert_eq!(codes.iter().filter(|c| **c == 201).count(), 1);
    }

    #[test]
    fn repeats_count_once_across_reconnects() {
        let (mut s, port) = server(Setup::default());
        let mut p = Peer::new(port);
        p.send(&message("again", 1, 120.0));
        shot(&mut s);
        p.send(&message("again", 1, 120.0));
        assert_eq!(rejected(&mut s), Reject::Duplicate);
        drop(p);
        let mut p = Peer::new(port);
        p.send(&message("again", 1, 120.0));
        assert_eq!(rejected(&mut s), Reject::Duplicate);
        drop(p);
        // Sent again under a new number.
        let mut p = Peer::new(port);
        p.send(&message("again", 2, 120.0));
        assert_eq!(rejected(&mut s), Reject::Duplicate);
        p.send(&message("again", 3, 121.0));
        shot(&mut s);
    }

    #[test]
    fn swings_and_misreads_are_answered_but_not_played() {
        let (mut s, port) = server(Setup::default());
        let mut p = Peer::new(port);
        p.send(r#"{"DeviceID":"m","ShotNumber":1,"ClubData":{"Speed":90},"ShotDataOptions":{"ContainsBallData":false,"ContainsClubData":true}}"#);
        assert_eq!(rejected(&mut s), Reject::PracticeSwing);
        assert_eq!(p.reply()["Code"], 200);
        p.send(r#"{"DeviceID":"m","ShotNumber":2,"BallData":{"Speed":0,"VLA":0},"ShotDataOptions":{"ContainsBallData":true}}"#);
        assert_eq!(rejected(&mut s), Reject::NoBallData);
        p.send(r#"{"DeviceID":"m","ShotNumber":3,"BallData":{"Speed":900}}"#);
        assert_eq!(rejected(&mut s), Reject::Implausible("ball speed"));
        // Text numbers and a bare ball speed are fine.
        p.send(r#"{"deviceid":"m","shotnumber":"4","balldata":{"speed":"100"}}"#);
        assert!((shot(&mut s).ball_speed - 100.0 * MPH).abs() < 1e-9);
    }

    #[test]
    fn several_clients_and_garbage() {
        let (mut s, port) = server(Setup::default());
        let mut good = Peer::new(port);
        good.send(&heartbeat("good", true));
        let mut noisy = Peer::new(port);
        noisy.send("hello } ] \u{1F3CC} {\"a\": nonsense} [1,2");
        assert_eq!(noisy.reply()["Code"], 501);
        let mut web = Peer::new(port);
        web.send(&format!("POST / HTTP/1.1\r\n\r\n{}", message("web", 1, 99.0)));
        assert_eq!(web.0.read(&mut [0; 64]).unwrap_or(0), 0, "web pages are shut out");
        good.send(&message("good", 1, 130.0));
        assert_eq!(shot(&mut s).device, "good");
        noisy.send(&message("noisy", 1, 131.0));
        assert_eq!(shot(&mut s).device, "noisy");
        drop(noisy);
        until(&mut s, |e| matches!(e, Event::Status(x) if x.device.as_deref() == Some("good")).then_some(()));
    }

    #[test]
    fn random_bytes_never_panic() {
        let mut rng = Rng::new(11);
        let good = message("x", 1, 100.0).into_bytes();
        for _ in 0..3000 {
            let mut b = good.clone();
            for _ in 0..1 + rng.below(6) {
                let i = rng.below(b.len());
                match rng.below(4) {
                    0 => b[i] = rng.next_u64() as u8,
                    1 => b.truncate(i.max(1)),
                    2 => b.insert(i, b"{}[]\",:0e-"[rng.below(10)]),
                    _ => drop(b.remove(i)),
                }
                if b.is_empty() {
                    b.push(b'{');
                }
            }
            let (found, _) = split(&mut b);
            for v in &found {
                if let Some(m) = read_shot(v, &|_| None) {
                    let _ = m.check(false);
                }
            }
            // Whatever is left over, a later good message still gets through.
            b.push(b'"');
            b.extend_from_slice(b"}\n");
            b.extend_from_slice(&good);
            b.extend_from_slice(&good);
            split(&mut b);
        }
        let mut deep = vec![b'{'; MAX_BUFFER * 2];
        split(&mut deep);
        let mut long = [&b"{\"a\":\""[..], &vec![b'x'; MAX_BUFFER]].concat();
        assert!(split(&mut long).1 && long.is_empty());
    }

    #[test]
    fn a_taken_port_is_reported_with_a_free_one() {
        for ip in [Ipv4Addr::LOCALHOST, Ipv4Addr::UNSPECIFIED] {
            let other = TcpListener::bind((ip, 0)).unwrap();
            let port = other.local_addr().unwrap().port();
            let mut s = Sensor::start(Source::OpenConnect { port, lan: false }, Setup::default());
            let e = state(&mut s, State::Error);
            assert!(e.message.contains(&format!("Port {port} is already used")), "{}", e.message);
            let free = e.free_port.unwrap();
            let mut s = Sensor::start(Source::OpenConnect { port: free, lan: false }, Setup::default());
            state(&mut s, State::Searching);
            Peer::new(free);
        }
    }

    #[test]
    fn network_access_is_said_plainly() {
        let mut s = Sensor::start(Source::OpenConnect { port: 0, lan: true }, Setup::default());
        assert!(state(&mut s, State::Searching).message.contains("open to your whole network"));
    }

    #[test]
    fn a_forbidden_port_is_no_error() {
        let mut s = Sensor::start(Source::OPEN_CONNECT, Setup::default());
        let e = until(&mut s, |e| if let Event::Status(x) = e { x.port.map(|_| x.clone()) } else { None });
        // Containers often allow low ports, then it is the usual one.
        let port = e.port.unwrap();
        assert!(e.state == State::Searching && e.message.contains(&format!("port {port}")), "{}", e.message);
        assert!(port == DEFAULT_PORT || port > 1024 && e.message.contains("Set that port"), "{}", e.message);
        Peer::new(port);
    }
}
