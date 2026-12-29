// SPDX-License-Identifier: Apache-2.0
//! Runs drivers that follow the `flightrelay` driver contract. The drivers
//! speak the device protocols; this only hosts them.
use crate::link::{Hand, Hint, Link, Setup, State};
use crate::shot::{Hash, Measurements, Reject};
use fairwhirl_core::{Club, Measured, Value};
use flightrelay::driver::{
    Activity, Backoff, ConnectCtx, ConnectHost, DeviceEvent, DeviceStatus, DriverConfig, Events, FrpDriver, FrpSession,
    HostFlags, IDLE, Level, SessionEnd, Stop, TurnHints,
};
use flightrelay::{ClubData, FaceImpact, FrpBody, Handedness, Launch, Mode, blockers};
use std::cell::RefCell;
use std::collections::HashMap;
use std::time::{Duration, Instant};

#[cfg(feature = "flightscope")]
pub(crate) fn flightscope(link: &Link, outdoors: bool) {
    use ironsight::config::{Config, FlightScopeEnvironment as Place};
    let config = |s: &Setup| {
        let mut c = Config::default();
        c.environment = Some(if outdoors { Place::Outdoor } else { Place::LimitedFlight });
        c.range = s.tee_distance_m.filter(|d| d.is_finite() && *d > 0.0).map(flightrelay::Distance::Meters);
        c
    };
    let find = "Looking for the monitor. Join its Wi-Fi network, whose name starts with FS.";
    host::<ironsight::driver::Mevo>(link, "FlightScope", find, config);
}

#[cfg(all(feature = "square", any(windows, target_os = "macos", target_os = "linux")))]
pub(crate) fn square(link: &Link) {
    let find = "Looking for the Square Omni. Switch it on. It does not need pairing.";
    host::<allsquare::driver::Omni>(link, "Square Omni", find, |_| Default::default());
}

#[cfg(feature = "exputt")]
pub(crate) fn exputt(link: &Link, address: Option<std::net::IpAddr>) {
    let config = |_: &Setup| {
        let mut c = threeputt::Config::default();
        c.address = address.map(|a| a.to_string());
        c
    };
    let find = "Looking for the ExPutt. Put it in mobile mode on this network, or enter its address.";
    host::<threeputt::driver::ExPutt>(link, "ExPutt", find, config);
}

fn hints(s: &Setup) -> TurnHints {
    use flightrelay::Club as F;
    let club = match s.club {
        Club::Driver => F::Driver,
        Club::Wood3 => F::Wood3,
        Club::Wood5 => F::Wood5,
        Club::Hybrid4 => F::Hybrid4,
        Club::Iron4 => F::Iron4,
        Club::Iron5 => F::Iron5,
        Club::Iron6 => F::Iron6,
        Club::Iron7 => F::Iron7,
        Club::Iron8 => F::Iron8,
        Club::Iron9 => F::Iron9,
        Club::Pitching => F::PitchingWedge,
        Club::Gap => F::GapWedge,
        Club::Sand => F::SandWedge,
        Club::Lob => F::LobWedge,
        Club::Putter => F::Putter,
    };
    TurnHints::default()
        .with_club(club)
        .with_handedness(if s.hand == Hand::Left { Handedness::Left } else { Handedness::Right })
        .with_mode(if s.club == Club::Putter { Mode::Putting } else { Mode::Full })
}

/// The host's side while a driver connects.
struct Waiting<'a> {
    link: &'a Link,
    stop: &'a Stop,
    hints: TurnHints,
}

impl ConnectHost for Waiting<'_> {
    fn tick(&mut self) {
        if self.link.stopped() {
            self.stop.stop();
        }
        self.hints = hints(&self.link.setup());
    }
    fn hints(&self) -> &TurnHints {
        &self.hints
    }
}

/// What came of one shot so far. The last is the carry.
type Seen = (Launch, ClubData, FaceImpact, Option<f64>);

/// Collects what a driver says and passes it on.
struct Ear<'a> {
    link: &'a Link,
    device: &'static str,
    up: bool,
    status: DeviceStatus,
    shots: HashMap<String, Seen>,
}

impl Ear<'_> {
    fn hear(&mut self, e: DeviceEvent) {
        match e {
            DeviceEvent::Status(s) => {
                self.status = s;
                self.show();
            }
            DeviceEvent::StatusChange(c) => {
                self.status.apply(c);
                self.show();
            }
            DeviceEvent::ShotDiscarded => self.link.reject(Reject::Misread),
            DeviceEvent::Frp(FrpBody::ShotLaunch(l)) => self.shots.entry(l.key.shot_id).or_default().0 = l.launch,
            DeviceEvent::Frp(FrpBody::ShotClub(c)) => self.shots.entry(c.key.shot_id).or_default().1 = c.club,
            DeviceEvent::Frp(FrpBody::ShotImpact(i)) => self.shots.entry(i.key.shot_id).or_default().2 = i.impact,
            DeviceEvent::Frp(FrpBody::ShotFlight(f)) => {
                self.shots.entry(f.key.shot_id).or_default().3 = f.flight.carry_distance.map(|d| d.as_meters());
            }
            DeviceEvent::Frp(FrpBody::ShotFinished(f)) => {
                // Started but never read.
                let Some((launch, club, face, carry)) = self.shots.remove(&f.key.shot_id) else {
                    return self.link.reject(Reject::Misread);
                };
                self.shots.clear();
                let key = Hash::new().text(&f.key.shot_id).0;
                self.link.shot(self.device, key, measurements(&launch, &club, &face, carry));
            }
            DeviceEvent::Frp(FrpBody::BusAlert(a)) if self.up => {
                self.link.update(|s| s.hint = Some(Hint::Other(a.message)));
            }
            _ => {}
        }
    }

    fn show(&self) {
        if !self.up {
            return;
        }
        let s = &self.status;
        let angle = |k: &str| s.telemetry.get(k).and_then(|v| v.trim_end_matches('°').parse().ok());
        let tilted = s.flagged.contains("tilt") || s.flagged.contains("roll");
        let hint = if tilted {
            Some(Hint::NotLevel { roll: angle("roll"), pitch: angle("tilt") })
        } else {
            s.blockers.iter().any(|b| b == blockers::NO_BALL).then_some(Hint::NoBall)
        };
        self.link.update(|out| {
            (out.battery, out.hint) = (s.battery_pct, hint);
            (out.state, out.message) = match &out.hint {
                _ if s.blockers.is_empty() => (State::Ready, "Ready. Hit away.".into()),
                Some(Hint::NoBall) => (State::Connected, Hint::NoBall.to_string()),
                _ => (State::Connected, format!("Connected. The {} is getting ready.", self.device)),
            };
        });
    }
}

fn measurements(l: &Launch, c: &ClubData, face: &FaceImpact, carry: Option<f64>) -> Measurements {
    let mut more = Measured::default();
    let long = |d: Option<flightrelay::Distance>, unit: f64| d.map(|d| d.as_meters() * unit);
    for (v, x) in [
        (Value::Loft, c.dynamic_loft),
        (Value::SpinLoft, c.spin_loft),
        (Value::Smash, c.smash_factor),
        (Value::AfterSpeed, c.club_speed_post.map(|v| v.as_mps())),
        (Value::Plane, c.swing_plane_vertical),
        (Value::PlaneSide, c.swing_plane_horizontal),
        (Value::LowPoint, long(c.low_point_distance, 1.0)),
        (Value::ImpactAcross, long(face.lateral.or(c.club_offset), 1000.0)),
        (Value::ImpactHigh, long(face.vertical.or(c.club_height), 1000.0)),
    ] {
        // An exact zero is a field that was not filled in.
        more.set(v, x.filter(|x| *x != 0.0));
    }
    Measurements {
        ball_speed: l.launch_speed.map(|v| v.as_mps()),
        angle: l.launch_elevation,
        direction: l.launch_azimuth,
        spin: l.total_spin_rpm.filter(|s| *s != 0).map(f64::from),
        axis: l.spin_axis,
        backspin: l.backspin_rpm.filter(|s| *s != 0).map(f64::from),
        sidespin: l.sidespin_rpm.map(f64::from),
        club_speed: c.club_speed.map(|v| v.as_mps()),
        path: c.path,
        face: c.face_angle,
        attack: c.attack_angle,
        carry,
        spin_estimated: false,
        more,
    }
}

fn host<D: FrpDriver>(link: &Link, device: &'static str, find: &'static str, config: impl Fn(&Setup) -> D::Config) {
    let mut now = config(&link.setup());
    let mut driver = match D::new(now.clone()) {
        Ok(d) => d,
        Err(e) => return link.state(State::Error, format!("The {device} settings are not right: {e}.")),
    };
    let (stop, flags) = (Stop::new(), HostFlags::new());
    flags.set_min_level(Level::Warn);
    let ear = Ear { link, device, up: false, status: DeviceStatus::not_armed(), shots: HashMap::new() };
    let ear = RefCell::new(ear);
    let mut sink = |e| ear.borrow_mut().hear(e);
    let mut backoff = Backoff::default();
    let mut attempts = 0;
    link.state(State::Searching, find);
    while !link.stopped() {
        *ear.borrow_mut() = Ear { link, device, up: false, status: DeviceStatus::not_armed(), shots: HashMap::new() };
        let mut waiting = Waiting { link, stop: &stop, hints: hints(&link.setup()) };
        let mut ctx = ConnectCtx::new(&stop, Events::new(&mut sink, &flags), &mut waiting);
        let connected = driver.connect(&mut ctx);
        let mut out = Events::new(&mut sink, &flags);
        let started = Instant::now();
        let (error, lasted) = match connected {
            Err(e) => {
                attempts += 1;
                link.state(State::Searching, format!("{find} Last try: {e}."));
                (e, None)
            }
            Ok(mut session) => {
                attempts = 0;
                link.connected();
                let model = session.identity().model.clone();
                link.update(|s| {
                    s.device = Some(model.map_or(device.into(), |m| format!("{device} {m}")));
                    s.state = State::Connecting;
                });
                ear.borrow_mut().up = true;
                ear.borrow().show();
                let end = drive::<D>(link, &mut session, &mut out, waiting.hints, &mut now, &config);
                session.close(&mut out);
                ear.borrow_mut().up = false;
                link.update(|s| (s.battery, s.hint) = (None, None));
                match end {
                    Err(e) => (e, Some(started.elapsed())),
                    Ok(()) if link.stopped() => return,
                    Ok(()) => {
                        driver.apply_config(&now);
                        continue;
                    }
                }
            }
        };
        if link.stopped() {
            return;
        }
        let end = SessionEnd::new(&error, Instant::now(), lasted, attempts);
        let Some(delay) = driver.retry_delay(&end, &mut backoff, &mut out) else {
            return link.state(State::Error, format!("The {device} stopped: {error}."));
        };
        if lasted.is_some() {
            link.state(State::Asleep, format!("Lost the {device}. It may be asleep, off or out of range."));
        }
        link.wait(delay);
        // Settings may have changed meanwhile.
        now = config(&link.setup());
        driver.apply_config(&now);
    }
}

/// Step a session. `Ok` when stopped or when new settings need a new session.
fn drive<D: FrpDriver>(
    link: &Link,
    session: &mut D::Session,
    out: &mut Events,
    mut told: TurnHints,
    now: &mut D::Config,
    config: impl Fn(&Setup) -> D::Config,
) -> Result<(), D::Error> {
    let mut looked = Instant::now();
    while !link.stopped() {
        if looked.elapsed() > Duration::from_millis(30) {
            looked = Instant::now();
            let setup = link.setup();
            let want = hints(&setup);
            if want != told {
                told = want;
                session.hints(&want, out)?;
            }
            let new = config(&setup);
            if new != *now {
                let restart = D::Config::restart_needed(now, &new);
                *now = new;
                if restart {
                    return Ok(());
                }
            }
        }
        if session.step(Instant::now(), out)? != Activity::Active {
            std::thread::sleep(IDLE);
        }
    }
    Ok(())
}

/// The real drivers against the fake devices their crates ship for tests.
#[cfg(all(
    test,
    feature = "flightscope",
    feature = "square",
    feature = "exputt",
    any(windows, target_os = "macos", target_os = "linux")
))]
mod tests {
    use super::*;
    use crate::link::testing::{rejected, shot, state, until};
    use crate::{Driver, Event, Origin, Sensor};
    use allsquare::driver::{BleLink, Omni, OmniSession};
    use allsquare::testing as square;
    use flightrelay::driver::{ConfigError, DeviceIdentity, DriverInfo};
    use ironsight::driver::{Mevo, MevoSession};
    use std::collections::VecDeque;
    use std::io;
    use std::sync::{Arc, Mutex};
    use threeputt::driver::{ExPutt, ExPuttSession};
    use threeputt::testing::{FakeDevice as Mat, PUTT_RESULT_FULL, PUTT_RESULT_PULLED};

    /// A driver whose connect is replaced by one to a fake device.
    trait Fake: FrpDriver {
        type Session: FrpSession<Error = Self::Error, Action = Self::Action>;
        fn open(&mut self, ctx: &mut ConnectCtx) -> Result<<Self as Fake>::Session, Self::Error>;
    }
    struct Wrap<D>(D);
    impl<D: Fake> FrpDriver for Wrap<D> {
        type Config = D::Config;
        type Error = D::Error;
        type Action = D::Action;
        type Session = <D as Fake>::Session;
        fn info(c: &D::Config) -> DriverInfo {
            D::info(c)
        }
        fn new(c: D::Config) -> Result<Self, ConfigError> {
            D::new(c).map(Self)
        }
        fn config(&self) -> &D::Config {
            self.0.config()
        }
        fn connect(&mut self, ctx: &mut ConnectCtx) -> Result<<D as Fake>::Session, D::Error> {
            self.0.open(ctx)
        }
        fn retry_delay(&mut self, _: &SessionEnd<D::Error>, _: &mut Backoff, _: &mut Events) -> Option<Duration> {
            Some(Duration::from_millis(20))
        }
        fn apply_config(&mut self, c: &D::Config) {
            self.0.apply_config(c);
        }
    }

    struct Play<D>(&'static str, std::marker::PhantomData<fn() -> D>);
    impl<D: Fake> Driver for Play<D> {
        fn run(self, link: &Link) {
            host::<Wrap<D>>(link, self.0, "Looking.", |_| Default::default());
        }
    }
    fn sensor<D: Fake>(name: &'static str, club: Club) -> Sensor {
        Sensor::with_driver(
            name,
            Play::<D>(name, std::marker::PhantomData),
            Setup { club, putting: club == Club::Putter, ..Default::default() },
        )
    }

    /// Lets the fake radar see a shot as soon as it is armed.
    struct Radar(MevoSession<ironsight::testing::FakeDevice>, ironsight::testing::FakeDevice, bool);
    impl Fake for Mevo {
        type Session = Radar;
        fn open(&mut self, ctx: &mut ConnectCtx) -> Result<Radar, Self::Error> {
            let d = ironsight::testing::FakeDevice::xi();
            Ok(Radar(self.connect_with(ctx, d.clone())?, d, false))
        }
    }
    impl FrpSession for Radar {
        type Error = ironsight::driver::Error;
        type Action = ironsight::driver::MevoAction;
        fn step(&mut self, now: Instant, out: &mut Events) -> Result<Activity, Self::Error> {
            if !self.2 && self.1.sent().iter().any(|f| f.type_id == 0xb0 && f.payload == [1, 1]) {
                self.2 = true;
                self.1.push_shot(&ironsight::testing::Shot::xi_full_swing());
            }
            self.0.step(now, out)
        }
        fn identity(&self) -> &DeviceIdentity {
            self.0.identity()
        }
        fn close(self, out: &mut Events) {
            self.0.close(out);
        }
    }

    #[test]
    fn flightscope_recorded_frames_become_a_shot() {
        let mut s = sensor::<Mevo>("FlightScope test", Club::Iron7);
        let x = shot(&mut s);
        let r = x.reading();
        assert!(r.launch.plausible() && x.ball_speed > 20.0 && r.angle == Origin::Measured, "{x:?}");
        // The device calls left positive: 8.1 left, curving right.
        let (m, l) = (&x.measured, r.launch);
        assert!((l.direction + 8.14).abs() < 0.1 && (l.spin - 7150.0).abs() < 50.0 && l.axis > 3.0, "{l:?}");
        assert!((m.path.unwrap() + 11.4).abs() < 0.1 && (m.face.unwrap() + 6.5).abs() < 0.1, "{m:?}");
        assert!(x.measured.carry.is_some() && x.measured.club_speed.is_some(), "{x:?}");
        let n = x.numbers();
        for v in [Value::Attack, Value::Loft, Value::Smash, Value::AfterSpeed, Value::Plane, Value::PlaneSide, Value::ImpactHigh]
        {
            assert!(n.sure(v).is_some(), "{v:?} {n:?}");
        }
        assert!(s.status().device.as_deref().unwrap().contains("Xi"));
    }

    static MAT: Mutex<Option<Mat>> = Mutex::new(None);
    impl Fake for ExPutt {
        type Session = ExPuttSession<Mat>;
        fn open(&mut self, ctx: &mut ConnectCtx) -> Result<ExPuttSession<Mat>, Self::Error> {
            let mat = Mat::new();
            *MAT.lock().unwrap() = Some(mat.clone());
            self.connect_with(ctx, mat)
        }
    }

    #[test]
    fn exputt_putts_and_reconnects() {
        let mut s = sensor::<ExPutt>("ExPutt test", Club::Putter);
        let putt = |text| MAT.lock().unwrap().as_ref().unwrap().push_event(text);
        state(&mut s, State::Ready);
        putt(PUTT_RESULT_FULL);
        let x = shot(&mut s);
        assert!(x.putt && (x.ball_speed - 2.503).abs() < 0.01, "{x:?}");
        let r = x.reading();
        assert_eq!((r.direction, r.angle), (Origin::Measured, Origin::Estimated));
        MAT.lock().unwrap().as_ref().unwrap().disconnect();
        state(&mut s, State::Asleep);
        state(&mut s, State::Ready);
        putt(PUTT_RESULT_FULL);
        assert_eq!(rejected(&mut s), Reject::Duplicate);
        putt(PUTT_RESULT_PULLED);
        assert!(shot(&mut s).measured.direction.unwrap() < -10.0);
    }

    static OMNI: Mutex<Option<Omega>> = Mutex::new(None);
    #[derive(Clone, Default)]
    struct Omega(Arc<Mutex<VecDeque<Vec<u8>>>>);
    impl Omega {
        /// The device sends everything twice.
        fn say(&self, frame: &[u8]) {
            self.0.lock().unwrap().extend([frame.to_vec(), frame.to_vec()]);
        }
    }
    impl allsquare::Transport for Omega {
        fn read(&mut self, buf: &mut [u8]) -> io::Result<usize> {
            let Some(f) = self.0.lock().unwrap().pop_front() else { return Err(io::ErrorKind::WouldBlock.into()) };
            buf[..f.len()].copy_from_slice(&f);
            Ok(f.len())
        }
        fn write(&mut self, _: &[u8]) -> io::Result<()> {
            Ok(())
        }
        fn read_characteristic(&mut self, _: u128) -> io::Result<Vec<u8>> {
            Ok(b"{\"lm\": \"1.0\"}".to_vec())
        }
    }
    impl BleLink for Omega {
        fn name(&self) -> &str {
            "test"
        }
        fn address(&self) -> &str {
            "00:00:00:00:00:01"
        }
        fn release(&mut self) -> allsquare::Result<()> {
            Ok(())
        }
    }
    impl Fake for Omni {
        type Session = OmniSession;
        fn open(&mut self, ctx: &mut ConnectCtx) -> Result<OmniSession, Self::Error> {
            let link = Omega::default();
            *OMNI.lock().unwrap() = Some(link.clone());
            self.connect_with(ctx, link)
        }
    }

    #[test]
    fn square_frames_become_one_shot() {
        let mut s = sensor::<Omni>("Square test", Club::Iron7);
        state(&mut s, State::Connected);
        let omni = OMNI.lock().unwrap().clone().unwrap();
        omni.say(&square::heartbeat_ack(square::DeviceState::Ready));
        state(&mut s, State::Ready);
        let mut b = square::ball_metrics();
        (b.speed, b.launch_angle, b.direction) = (50.0, 17.0, 1.5);
        (b.total_spin, b.spin_axis, b.back_spin, b.side_spin) = (6000, -3.0, 5990, -310);
        omni.say(&square::ball_notification(&b));
        std::thread::sleep(Duration::from_millis(50));
        let mut c = square::ClubMetrics::default();
        c.club_speed = Some(37.0);
        omni.say(&square::club_notification(&c));
        let x = shot(&mut s);
        let l = x.reading().launch;
        // The device calls a left tilt positive.
        assert_eq!((l.speed, l.angle, l.direction, l.spin, l.axis), (50.0, 17.0, 1.5, 6000.0, 3.0));
        assert_eq!(x.measured.club_speed, Some(37.0));
        // No spin with an iron is a misread that the driver drops.
        (b.speed, b.total_spin, b.spin_axis, b.back_spin, b.side_spin) = (51.0, 0, 0.0, 0, 0);
        omni.say(&square::ball_notification(&b));
        std::thread::sleep(Duration::from_millis(50));
        omni.say(&square::club_notification(&square::ClubMetrics::default()));
        let why = until(&mut s, |e| match e {
            Event::Rejected(r) => Some(*r),
            Event::Shot(x) => panic!("{x:?}"),
            _ => None,
        });
        assert_eq!(why, Reject::Misread);
    }
}
