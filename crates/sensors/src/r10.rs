// SPDX-License-Identifier: Apache-2.0
//! Garmin Approach R10 through the `tenover` crate, which speaks the protocol.
//! This module keeps the link alive and turns its events into ours.
use crate::link::{Hint, Link, State};
use crate::shot::{Measurements, Reject};
use fairwhirl_core::{Value, units::YARD};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::Receiver;
use std::sync::{Mutex, TryLockError};
use std::thread;
use std::time::{Duration, Instant};
use tenover::{
    Client, DeviceError, DeviceState, Environment, ErrorCode, ErrorSeverity, Event, ShotData, ShotKind, SpinCalcType, SwingData,
    Transport,
};

const NAME: &str = "Approach R10";

/// What to tell the player.
type Problem = (State, String);

/// The Bluetooth side, so that tests can play the device.
trait Radio: Sync {
    type Link: Transport + Send;
    /// Find and connect. Gives up soon after `cancel` is set.
    fn connect(&self, tries: u32, cancel: &AtomicBool) -> Result<Self::Link, Problem>;
    /// Start reading the battery. The answer may never come.
    fn battery(&self, link: &Self::Link) -> Receiver<u8>;
}

struct Pace {
    retry: Duration,
    retry_max: Duration,
    /// Longest silence while starting up.
    start: Duration,
    /// Wait before waking a monitor that reported a fault or stays asleep.
    wake: Duration,
    /// Silence before asking whether it is still there, and then for an answer.
    quiet: Duration,
    answer: Duration,
    battery: Duration,
}

const PACE: Pace = Pace {
    retry: Duration::from_secs(1),
    retry_max: Duration::from_secs(15),
    start: Duration::from_secs(20),
    wake: Duration::from_secs(10),
    quiet: Duration::from_secs(45),
    answer: Duration::from_secs(10),
    battery: Duration::from_secs(300),
};

pub(crate) fn run(link: &Link) {
    // The last user may still be letting go of the monitor.
    static BUSY: Mutex<()> = Mutex::new(());
    let _busy = loop {
        match BUSY.try_lock() {
            Ok(g) => break g,
            Err(TryLockError::Poisoned(g)) => break g.into_inner(),
            Err(TryLockError::WouldBlock) => {
                link.state(State::Searching, "Closing the last Bluetooth connection.");
                if !link.wait(Duration::from_millis(20)) {
                    return;
                }
            }
        }
    };
    keep(link, &ble::Bluetooth, &PACE);
}

fn keep<R: Radio>(link: &Link, radio: &R, pace: &Pace) {
    let (mut fails, mut known) = (0u32, false);
    while !link.stopped() {
        if fails == 0 && !known {
            link.state(State::Searching, "Looking for the R10. Switch it on and close the Garmin Golf app.");
        }
        let started = Instant::now();
        let problem = match connect(link, radio, fails) {
            Ok(t) => {
                known = true;
                link.connected();
                link.update(|s| {
                    (s.state, s.message) = (State::Connecting, "Found the R10. Starting it.".into());
                    s.device = Some(NAME.into());
                });
                let end = session(link, radio, t, pace);
                link.update(|s| (s.battery, s.hint) = (None, None));
                if started.elapsed() > pace.start {
                    fails = 0;
                }
                end.map(|text| (State::Error, text))
            }
            Err(e) => Some(e),
        };
        if link.stopped() {
            return;
        }
        fails += 1;
        match problem {
            // Once known, "not found" only means that it sleeps.
            Some((state, text)) if !known || state != State::Searching => link.state(state, text),
            _ => link.state(State::Asleep, "The R10 is asleep, off or out of range. Press its button to wake it."),
        }
        link.wait((pace.retry * 2u32.pow(fails.min(5) - 1)).min(pace.retry_max));
    }
}

fn connect<R: Radio>(link: &Link, radio: &R, tries: u32) -> Result<R::Link, Problem> {
    let cancel = AtomicBool::new(false);
    thread::scope(|s| {
        let work = s.spawn(|| radio.connect(tries, &cancel));
        while !work.is_finished() {
            if !link.wait(Duration::from_millis(20)) {
                cancel.store(true, Ordering::SeqCst);
                thread::sleep(Duration::from_millis(5));
            }
        }
        work.join().unwrap_or_else(|_| Err((State::Error, "Bluetooth failed. Trying again.".into())))
    })
}

/// One connection, until it is lost or stopped. Returns what to tell the
/// player, if there is more to say than that it is gone.
fn session<R: Radio>(link: &Link, radio: &R, transport: R::Link, pace: &Pace) -> Option<String> {
    let (mut battery, mut battery_at) = (None, None::<Instant>);
    let mut client = Client::new(transport, 23);
    client.start().ok()?;
    let mut heard = Instant::now();
    let mut handle = 0;
    let mut up = false; // the handshake is done
    let mut waiting = false; // for a shot
    let mut wake_at = None;
    let mut told: Option<Environment> = None;
    let (mut answers, mut asked) = (false, None::<Instant>);
    let (mut idle, mut errors) = (0, 0);
    while !link.stopped() {
        let polled = client.poll();
        let now = Instant::now();
        match polled {
            Ok(None) => {
                idle += 1;
                // One poll takes one small piece, so look a few times.
                if idle > 3 {
                    thread::sleep(Duration::from_millis(5));
                }
            }
            Ok(Some(e)) => {
                (idle, errors, heard) = (0, 0, now);
                match e {
                    Event::Registered { handle: h } => handle = h,
                    Event::HandshakeComplete => {
                        up = true;
                        link.state(State::Connected, "Connected. Waking the R10.");
                    }
                    Event::Subscribed { success: false } => {
                        return Some("The R10 refused to share its shots. Switch it off and on again.".into());
                    }
                    Event::WakeResult { status: 2 } => {
                        link.state(State::Asleep, "The R10 did not wake up. Trying again.");
                        wake_at = Some(now + pace.wake);
                    }
                    Event::Ready => {
                        (waiting, wake_at) = (true, None);
                        link.update(|s| (s.state, s.message, s.hint) = (State::Ready, "Ready. Hit away.".into(), None));
                    }
                    Event::StateChange(state) => {
                        waiting = false;
                        wake_at = matches!(state, DeviceState::Standby | DeviceState::Error).then(|| now + pace.wake);
                        match state {
                            DeviceState::Standby => link.state(State::Asleep, "The R10 fell asleep. Waking it."),
                            DeviceState::NoiseCheck => link.state(State::Connected, "The R10 is checking its surroundings."),
                            DeviceState::Recording | DeviceState::Processing => {
                                link.state(State::Connected, "Measuring the shot.")
                            }
                            DeviceState::Error => {
                                let text = "The R10 cannot measure. Check that it is level, cool and has a clear view.";
                                link.state(State::Error, text);
                            }
                            _ => {}
                        }
                    }
                    Event::DeviceError(e) => {
                        let hint = hint(&e);
                        if e.severity != ErrorSeverity::Warning {
                            waiting = false;
                            wake_at = Some(now + pace.wake);
                            link.state(State::Error, hint.to_string());
                        }
                        link.update(|s| s.hint = Some(hint));
                    }
                    Event::EnvironmentResult { .. } => (answers, asked) = (true, None),
                    Event::Shot(s) => {
                        let m = measurements(&s);
                        if s.kind == ShotKind::Warmup && m.club_speed.or(m.ball_speed).is_some() {
                            // Whatever the radar took for a ball.
                            link.reject(Reject::PracticeSwing);
                        } else if s.ball.is_none() && m.club_speed.is_none() {
                            link.reject(Reject::NoBallData);
                        } else {
                            link.shot(NAME, s.shot_id.into(), m);
                        }
                    }
                    _ => {}
                }
            }
            Err(tenover::Error::Transport(_)) => return None,
            Err(tenover::Error::MultiLinkRegister(_)) => {
                return Some("The R10 is busy with another app. Close the Garmin Golf app on your phone.".into());
            }
            // A damaged message is dropped; the R10 sends it again.
            Err(_) => {
                errors += 1;
                if errors > 20 {
                    return Some("The Bluetooth signal is poor. Move the R10 closer.".into());
                }
            }
        }

        if !up && now - heard > pace.start {
            return Some("The R10 does not answer. Remove it from the Bluetooth settings and pair it again.".into());
        }
        // After a fault or in standby the R10 says nothing more until woken.
        if up && wake_at.is_some_and(|t| now >= t) {
            wake_at = Some(now + pace.wake);
            wake(client.transport_mut(), handle).ok()?;
        }
        if waiting {
            let want = environment(link);
            let changed = told.as_ref().is_none_or(|t| !same(t, &want));
            // An R10 that was switched off can look connected, so ask now and
            // then. Only trust silence once it is known to answer.
            if changed || (asked.is_none() && now - heard > pace.quiet) {
                client.send_environment(&want).ok()?;
                (told, asked, heard) = (Some(want), Some(now), now);
            }
            if answers && asked.is_some_and(|t| now - t > pace.answer) {
                return None;
            }
        }
        if let Some(level) = battery.as_ref().and_then(|b: &Receiver<u8>| b.try_recv().ok()) {
            link.update(|s| s.battery = Some(level.min(100)));
        }
        if waiting && battery_at.is_none_or(|t| now - t > pace.battery) {
            (battery, battery_at) = (Some(radio.battery(client.transport())), Some(now));
        }
    }
    None
}

fn environment(link: &Link) -> Environment {
    let s = link.setup();
    let real = |v: f64| Some(v as f32).filter(|v| v.is_finite());
    Environment {
        temperature: real(s.temperature_c),
        altitude: real(s.altitude_m),
        tee_distance_yd: s.tee_distance_m.and_then(|m| real(m / YARD)),
        ..Default::default()
    }
}

fn same(a: &Environment, b: &Environment) -> bool {
    (a.temperature, a.altitude, a.tee_distance_yd) == (b.temperature, b.altitude, b.tee_distance_yd)
}

fn hint(e: &DeviceError) -> Hint {
    match e.code {
        ErrorCode::NotLevel => Hint::NotLevel { roll: e.tilt.map(|t| t.0), pitch: e.tilt.map(|t| t.1) },
        ErrorCode::Overheating => Hint::TooHot,
        ErrorCode::RadarSaturation => Hint::Interference,
        _ => Hint::Other("The R10 reports a problem. Switch it off and on again if it stays.".into()),
    }
}

fn measurements(s: &ShotData) -> Measurements {
    let mut m = Measurements::default();
    if let Some(b) = &s.ball {
        m.ball_speed = Some(b.ball_speed.into());
        m.angle = Some(b.launch_angle.into());
        m.direction = Some(b.launch_direction.into());
        if b.total_spin > 0.0 {
            (m.spin, m.axis) = (Some(b.total_spin.into()), Some(b.spin_axis.into()));
            // With an unmarked ball the R10 works the spin out itself.
            m.spin_estimated = b.spin_calc_type == SpinCalcType::Estimated;
        }
        // Only the marks of a ball let it see the spin itself. `tenover` does not hand on what the R10 says of a plain one.
        m.more.set(Value::Marked, (b.spin_calc_type == SpinCalcType::Measured).then_some(1.0));
    }
    if let Some(c) = &s.club {
        m.club_speed = Some(f64::from(c.club_head_speed)).filter(|v| *v > 0.0);
        (m.face, m.path, m.attack) = (Some(c.face_angle.into()), Some(c.path_angle.into()), Some(c.attack_angle.into()));
    }
    if let Some(t) = &s.swing {
        for (v, x) in times(t) {
            m.more.set(v, x);
        }
    }
    m
}

/// How long the parts of the swing took, seconds. A moment that was not seen is zero.
fn times(t: &SwingData) -> [(Value, Option<f64>); 3] {
    let span = |from: u32, to: u32| (from > 0 && to > from).then(|| f64::from(to - from) / 1000.0);
    [
        (Value::Backswing, span(t.backswing_start, t.downswing_start)),
        (Value::Downswing, span(t.downswing_start, t.impact)),
        (Value::FollowThrough, span(t.impact, t.follow_through_end)),
    ]
}

/// The wake command as it crosses the air: `tenover` sends it by itself but
/// has no call for it. A test builds the same bytes with its codec.
#[rustfmt::skip]
const WAKE: [u8; 28] = [
    0x00, 0x02, 0x19, 0x05, 0xb3, 0x13, 0xff, 0x7f, 0x01, 0x01, 0x01, 0x02, 0x05, 0x01,
    0x01, 0x02, 0x05, 0x01, 0x01, 0x05, 0xb2, 0x02, 0x02, 0x1a, 0x03, 0xd5, 0x05, 0x00,
];

/// Send it in pieces of 20 bytes that start with the channel handle.
fn wake(t: &mut impl Transport, handle: u8) -> std::io::Result<()> {
    WAKE.chunks(19).try_for_each(|c| t.write(&[&[handle], c].concat()))
}

mod ble {
    use super::{NAME, Problem, Radio, State, battery};
    use std::sync::atomic::{AtomicBool, Ordering};
    use std::sync::mpsc::{Receiver, channel};
    use tenover::{BleError, BleTransport};

    pub struct Bluetooth;

    impl Radio for Bluetooth {
        type Link = BleTransport;

        fn connect(&self, tries: u32, cancel: &AtomicBool) -> Result<BleTransport, Problem> {
            // On Windows and macOS the search takes any Garmin device, a watch
            // too. Refuse other names at once, and one without a name at first:
            // an R10 that wakes up has none for some seconds.
            let (mut name, mut other) = (String::new(), false);
            let found = BleTransport::auto_connect_with(cancel, &mut |line| {
                if let Some((_, quoted)) = line.split_once("  \"") {
                    name = quoted.trim_end_matches('"').to_owned();
                } else if line.starts_with("matched") && name != NAME && !(name.is_empty() && tries >= 2) {
                    other = true;
                    cancel.store(true, Ordering::SeqCst);
                }
            });
            found.map_err(|e| if other { (State::Searching, refused(&name, tries).into()) } else { explain(&e) })
        }

        fn battery(&self, link: &BleTransport) -> Receiver<u8> {
            let (tx, rx) = channel();
            let address = link.device_address().to_owned();
            // On a thread of its own: Bluetooth may take its time or hang.
            let read = move || battery::read(&address).map(|v| tx.send(v));
            let _ = std::thread::Builder::new().name("sensor battery".into()).spawn(read);
            rx
        }
    }

    const STILL: &str = "Still looking for the R10. Press its button if it is asleep.";
    const OTHER: &str = "The R10 does not answer, only another Garmin device. Press the R10's button. If that does not help, switch off Bluetooth on Garmin watches nearby.";

    /// Another device gets the blame only by its name and after a few tries.
    pub(super) fn refused(name: &str, tries: u32) -> &'static str {
        if name.is_empty() || tries < 3 { STILL } else { OTHER }
    }

    const NOT_FOUND: &str = "No R10 found. Switch it on, close the Garmin Golf app on your phone, and check that the R10 is paired in this computer's Bluetooth settings.";
    const NO_BLUETOOTH: &str = "Bluetooth is off or missing on this computer. Switch it on.";
    const HALF: &str = "Found the R10 but could not open it. Remove it from the Bluetooth settings and pair it again.";

    fn explain(e: &BleError) -> Problem {
        #[cfg(target_os = "linux")]
        use tenover::bluez::BlueZError as E;
        #[cfg(not(target_os = "linux"))]
        use tenover::btleplug::BtleplugError as E;
        let (state, text) = match e {
            #[cfg(target_os = "linux")]
            BleError::BlueZ(e) => match e {
                E::DeviceNotFound => (State::Searching, NOT_FOUND),
                E::DBus(_) => (State::Error, NO_BLUETOOTH),
                _ => (State::Error, HALF),
            },
            #[cfg(not(target_os = "linux"))]
            BleError::Btleplug(e) => match e {
                E::DeviceNotFound => (State::Searching, NOT_FOUND),
                E::NoAdapter => (State::Error, NO_BLUETOOTH),
                E::CharacteristicNotFound(_) => (State::Error, HALF),
                _ => (State::Error, "Could not connect to the R10. Trying again."),
            },
            _ => (State::Error, "Could not connect to the R10. Trying again."),
        };
        (state, text.into())
    }
}

/// `tenover` does not read the battery, so ask the system. The standard
/// Bluetooth battery value; nothing here touches the shot link.
mod battery {
    #[cfg(target_os = "linux")]
    pub fn read(address: &str) -> Option<u8> {
        let bus = zbus::blocking::Connection::system().ok()?;
        let device = address.replace(':', "_");
        (0..4).find_map(|i| {
            let path = format!("/org/bluez/hci{i}/dev_{device}");
            let p = zbus::blocking::Proxy::new(&bus, "org.bluez", path, "org.bluez.Battery1").ok()?;
            p.get_property("Percentage").ok()
        })
    }

    #[cfg(windows)]
    pub fn read(address: &str) -> Option<u8> {
        use windows::Devices::Bluetooth::BluetoothLEDevice;
        use windows::Devices::Bluetooth::GenericAttributeProfile::{GattCharacteristicUuids, GattServiceUuids};
        use windows::Storage::Streams::DataReader;
        let hex: String = address.chars().filter(char::is_ascii_hexdigit).collect();
        let address = u64::from_str_radix(&hex, 16).ok()?;
        let read = || -> windows::core::Result<u8> {
            let device = BluetoothLEDevice::FromBluetoothAddressAsync(address)?.join()?;
            let services = device.GetGattServicesForUuidAsync(GattServiceUuids::Battery()?)?.join()?.Services()?;
            let level = GattCharacteristicUuids::BatteryLevel()?;
            let found = services.GetAt(0)?.GetCharacteristicsForUuidAsync(level)?.join()?.Characteristics()?;
            let value = found.GetAt(0)?.ReadValueAsync()?.join()?.Value()?;
            DataReader::FromBuffer(&value)?.ReadByte()
        };
        read().ok()
    }

    #[cfg(not(any(windows, target_os = "linux")))]
    pub fn read(_: &str) -> Option<u8> {
        None
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::link::testing::{rejected, shot, state, until};
    use crate::{Driver, Origin, Sensor, Setup};
    use fairwhirl_core::Rng;
    use std::collections::VecDeque;
    use std::io;
    use std::sync::Arc;
    use std::sync::mpsc::channel;
    use tenover::testing as t;

    /// An R10 that answers at once. It lives on between connections.
    #[derive(Default)]
    struct Fake {
        out: VecDeque<Vec<u8>>,
        inbox: Vec<u8>,
        /// Commands heard: `w` wake, `e` environment, `r` register.
        heard: String,
        connects: u32,
        absent: bool,
        cut: bool,
        mute: bool,
        battery: Option<u8>,
    }
    #[derive(Clone, Default)]
    struct Device(Arc<Mutex<Fake>>);
    struct Air(Device);

    impl Device {
        fn with<T>(&self, f: impl FnOnce(&mut Fake) -> T) -> T {
            f(&mut self.0.lock().unwrap())
        }
        /// However busy the computer is.
        fn wait(&self, done: impl Fn(&Fake) -> bool) {
            let end = Instant::now() + Duration::from_secs(20);
            while !self.with(|f| done(f)) {
                assert!(
                    Instant::now() < end,
                    "it never came: {} connects, heard {}",
                    self.with(|f| f.connects),
                    self.with(|f| f.heard.clone())
                );
                thread::sleep(Duration::from_millis(2));
            }
        }
        fn say(&self, envelope: &[u8]) {
            self.with(|f| f.out.extend(t::chunks(7, &t::protobuf_frame(envelope), 20)));
        }
        fn sensor(&self, name: &'static str) -> Sensor {
            Sensor::with_driver(name, Play(self.clone()), Setup::default())
        }
    }

    impl Fake {
        fn push(&mut self, frame: Vec<u8>) {
            self.out.extend(t::chunks(7, &frame, 20));
        }
        fn message(&mut self, kind: u16, body: &[u8]) {
            match kind {
                tenover::gfdi::MSG_CONFIGURATION => self.push(t::ack_frame(kind, 0, &[])),
                tenover::gfdi::MSG_ACK if body[..2] == tenover::gfdi::MSG_DEVICE_INFO.to_le_bytes() => {
                    self.push(t::configuration_frame());
                }
                // Behind the 14-byte header: field 30 subscribes, field 38
                // holds wake (3) or environment (11).
                tenover::gfdi::MSG_PROTOBUF_REQUEST => match (body[14], body.get(17)) {
                    (0xf2, _) => self.push(t::protobuf_frame(&t::subscribe_result_envelope(true))),
                    (0xb2, Some(0x1a)) => {
                        self.heard.push('w');
                        self.push(t::protobuf_frame(&t::wake_result_envelope(0)));
                        self.push(t::protobuf_frame(&t::state_envelope(1)));
                        self.push(t::protobuf_frame(&t::state_envelope(2)));
                    }
                    (0xb2, Some(0x5a)) => {
                        self.heard.push('e');
                        self.push(t::protobuf_frame(&t::environment_result_envelope(true)));
                    }
                    other => panic!("unknown request {other:x?}"),
                },
                _ => {}
            }
        }
    }

    impl Transport for Air {
        fn read(&mut self, buf: &mut [u8]) -> io::Result<usize> {
            self.0.with(|f| {
                if f.cut {
                    return Err(io::ErrorKind::BrokenPipe.into());
                }
                let Some(c) = f.out.pop_front() else { return Err(io::ErrorKind::WouldBlock.into()) };
                buf[..c.len()].copy_from_slice(&c);
                Ok(c.len())
            })
        }
        fn write(&mut self, data: &[u8]) -> io::Result<()> {
            self.0.with(|f| {
                assert!(data[0] == 7 && data.len() <= 20);
                if f.mute {
                    return Ok(());
                }
                f.inbox.extend(&data[1..]);
                while let Some(end) = f.inbox.iter().skip(1).position(|b| *b == 0) {
                    let one: Vec<u8> = f.inbox.drain(..end + 2).collect();
                    let frame = tenover::gfdi::parse_cobs_frame(&one[1..one.len() - 1]).unwrap();
                    f.message(frame.msg_type(), frame.payload());
                }
                Ok(())
            })
        }
        fn write_register(&mut self, _: &[u8]) -> io::Result<()> {
            self.0.with(|f| {
                f.heard.push('r');
                f.out.push_back(t::register_response(7));
                f.push(t::device_info_frame());
            });
            Ok(())
        }
    }

    impl Radio for Device {
        type Link = Air;
        fn connect(&self, _: u32, _: &AtomicBool) -> Result<Air, Problem> {
            self.with(|f| {
                f.connects += 1;
                (f.cut, f.inbox, f.out) = (false, Vec::new(), VecDeque::new());
                if f.absent { Err((State::Searching, "not there".into())) } else { Ok(()) }
            })?;
            Ok(Air(self.clone()))
        }
        fn battery(&self, _: &Air) -> Receiver<u8> {
            let (tx, rx) = channel();
            if let Some(b) = self.with(|f| f.battery) {
                tx.send(b).unwrap();
            }
            rx
        }
    }

    struct Play(Device);
    impl Driver for Play {
        fn run(self, link: &Link) {
            let ms = Duration::from_millis;
            let pace = Pace {
                retry: ms(5),
                retry_max: ms(20),
                start: ms(400),
                wake: ms(60),
                quiet: ms(150),
                answer: ms(80),
                battery: ms(50),
            };
            keep(link, &self.0, &pace);
        }
    }

    #[test]
    fn wake_bytes_match_the_codec() {
        // Request 0x7fff, offset 0, length 5 twice, then `monitor { wake {} }`.
        let head = [0xff, 0x7f, 0, 0, 0, 0, 5, 0, 0, 0, 5, 0, 0, 0];
        let body = [&head[..], &[0xb2, 0x02, 0x02, 0x1a, 0x00]].concat();
        assert_eq!(WAKE[..], t::encode_frame(tenover::gfdi::MSG_PROTOBUF_REQUEST, &body));
    }

    #[test]
    fn a_session_from_search_to_shot() {
        let d = Device::default();
        d.with(|f| f.battery = Some(64));
        let mut s = d.sensor("r10 session");
        let ready = state(&mut s, State::Ready);
        assert_eq!(ready.device.as_deref(), Some(NAME));
        until(&mut s, |e| matches!(e, crate::Event::Status(x) if x.battery == Some(64)).then_some(()));
        for phase in [3, 4] {
            d.say(&t::state_envelope(phase));
        }
        // The device calls a left tilt positive.
        d.say(&t::shot_envelope(1, 2800.0, 5.0));
        let x = shot(&mut s);
        let r = x.reading();
        let near = |a: f64, b: f64| (a - b).abs() < 1e-4;
        assert!(near(r.launch.speed, 67.0) && near(r.launch.angle, 12.5) && near(r.launch.direction, -1.2));
        assert!(near(r.launch.spin, 2800.0) && near(r.launch.axis, -5.0) && near(r.club_speed, 44.0));
        assert_eq!((r.angle, r.spin), (Origin::Measured, Origin::Estimated));
        d.say(&t::shot_envelope_untracked_club(2, 0.0, 0.0));
        let x = shot(&mut s);
        assert_eq!((x.measured.face, x.measured.spin), (None, None));
        assert!(x.reading().launch.spin > 1000.0);
    }

    #[test]
    fn reconnects_and_never_repeats_a_shot() {
        let d = Device::default();
        let mut s = d.sensor("r10 reconnect");
        state(&mut s, State::Ready);
        d.say(&t::shot_envelope(5, 2800.0, 1.0));
        shot(&mut s);
        d.with(|f| f.cut = true);
        state(&mut s, State::Asleep);
        state(&mut s, State::Ready);
        d.say(&t::shot_envelope(5, 2800.0, 1.0));
        assert_eq!(rejected(&mut s), Reject::Duplicate);
        // The counter starts again after the R10 was switched off.
        d.say(&t::shot_envelope(1, 2900.0, 2.0));
        shot(&mut s);
        assert_eq!(d.with(|f| f.connects), 2);
    }

    #[test]
    fn keeps_looking_for_an_absent_monitor() {
        let d = Device::default();
        d.with(|f| f.absent = true);
        let mut s = d.sensor("r10 absent");
        until(&mut s, |e| matches!(e, crate::Event::Status(x) if x.message == "not there").then_some(()));
        d.wait(|f| f.connects >= 3);
        d.with(|f| f.absent = false);
        state(&mut s, State::Ready);
    }

    #[test]
    fn wakes_again_after_a_fault() {
        let d = Device::default();
        let mut s = d.sensor("r10 fault");
        state(&mut s, State::Ready);
        d.say(&t::error_envelope(3, 1, Some((6.0, -2.0))));
        let e = state(&mut s, State::Error);
        assert_eq!(e.message, "The monitor is not level. Side to side 6.0°, front to back -2.0°.");
        d.say(&t::state_envelope(5));
        until(&mut s, |e| matches!(e, crate::Event::Status(x) if x.hint.is_some()).then_some(()));
        assert_eq!(state(&mut s, State::Ready).hint, None);
        assert_eq!(d.with(|f| f.heard.matches('w').count()), 2);
        assert_eq!(d.with(|f| f.connects), 1);
        // A warning leaves it ready.
        d.say(&t::error_envelope(1, 0, None));
        let hot = until(&mut s, |e| if let crate::Event::Status(x) = e { Some(x.clone()) } else { None });
        assert_eq!((hot.state, hot.hint), (State::Ready, Some(Hint::TooHot)));
    }

    #[test]
    fn standby_is_woken() {
        let d = Device::default();
        let mut s = d.sensor("r10 standby");
        state(&mut s, State::Ready);
        d.say(&t::state_envelope(0));
        state(&mut s, State::Asleep);
        state(&mut s, State::Ready);
        assert_eq!(d.with(|f| f.connects), 1);
    }

    #[test]
    fn notices_a_silent_monitor_and_sends_changes() {
        let d = Device::default();
        let mut s = d.sensor("r10 silent");
        state(&mut s, State::Ready);
        s.update(|x| x.tee_distance_m = Some(2.1));
        d.wait(|f| f.heard.matches('e').count() == 2);
        assert_eq!(d.with(|f| f.connects), 1);
        d.with(|f| f.mute = true);
        state(&mut s, State::Asleep);
        d.with(|f| f.mute = false);
        state(&mut s, State::Ready);
    }

    #[test]
    fn practice_swings_and_garbage() {
        let d = Device::default();
        let mut s = d.sensor("r10 garbage");
        state(&mut s, State::Ready);
        let mut rng = Rng::new(9);
        let frame = t::protobuf_frame(&t::shot_envelope(3, 2800.0, 0.0));
        for _ in 0..200 {
            let mut f = frame.clone();
            for _ in 0..1 + rng.below(4) {
                let i = rng.below(f.len());
                f[i] = rng.next_u64() as u8;
            }
            d.with(|x| x.out.extend(t::chunks(7, &f, 20)));
        }
        // It may reconnect meanwhile, but must come through.
        thread::sleep(Duration::from_millis(300));
        for n in 0..50 {
            d.say(&t::shot_envelope(100 + n, 3000.0, 0.0));
            thread::sleep(Duration::from_millis(10));
        }
        until(&mut s, |e| if let crate::Event::Shot(x) = e { (x.measured.spin == Some(3000.0)).then_some(()) } else { None });
    }

    #[test]
    fn a_swing_without_a_ball_is_practice() {
        let d = Device::default();
        let mut s = d.sensor("r10 practice");
        state(&mut s, State::Ready);
        // alerts { notification { monitor { shot { number 9, kind 0, club { 40 m/s } } } } }
        let club = [&[0x0d][..], &40f32.to_le_bytes()].concat();
        let shot = [&[0x08, 9, 0x10, 0, 0x22, 5][..], &club].concat();
        let report = [&[0x12, shot.len() as u8][..], &shot].concat();
        let note = [&[0x08, 8, 0xca, 0x3e, report.len() as u8][..], &report].concat();
        let channel = [&[0x1a, note.len() as u8][..], &note].concat();
        d.say(&[&[0xf2, 0x01, channel.len() as u8][..], &channel].concat());
        assert_eq!(rejected(&mut s), Reject::PracticeSwing);
    }

    /// A whole message as it crosses the air: number 42, `kind`, ball, club and the times 1000, 1500, 1800 and 2200 ms.
    fn whole(kind: u8, impact: [u8; 2]) -> Vec<u8> {
        #[rustfmt::skip]
        let mut b = vec![
            0xf2, 0x01, 0x53, 0x1a, 0x51, 0x08, 0x08, 0xca, 0x3e, 0x4c, 0x12, 0x4a, 0x08, 0x2a, 0x10, kind,
            0x1a, 0x1d, 0x0d, 0x00, 0x00, 0x48, 0x41, 0x15, 0x9a, 0x99, 0x99, 0xbf, 0x1d, 0x00, 0x00, 0x86,
            0x42, 0x25, 0x00, 0x00, 0xa0, 0x40, 0x2d, 0x00, 0x00, 0x2f, 0x45, 0x30, 0x00, 0x38, 0x01, 0x22,
            0x14, 0x0d, 0x00, 0x00, 0x30, 0x42, 0x15, 0x00, 0x00, 0xc0, 0x3f, 0x1d, 0x00, 0x00, 0x00, 0xc0,
            0x25, 0x00, 0x00, 0x60, 0xc0, 0x2a, 0x0f, 0x08, 0xe8, 0x07, 0x10, 0xdc, 0x0b, 0x18,
        ];
        b.extend(impact);
        b.extend([0x20, 0x98, 0x11, 0x28, 0xc4, 0x13]);
        b
    }

    #[test]
    fn every_value_of_the_r10_arrives() {
        let d = Device::default();
        let mut s = d.sensor("r10 values");
        state(&mut s, State::Ready);
        d.say(&whole(1, [0x88, 0x0e]));
        let n = shot(&mut s).numbers();
        for (v, want) in [
            (Value::Attack, -3.5),
            (Value::FaceToPath, 3.5),
            (Value::Backswing, 0.5),
            (Value::Downswing, 0.3),
            (Value::Tempo, 5.0 / 3.0),
            (Value::FollowThrough, 0.4),
        ] {
            assert!((n.sure(v).unwrap() - want).abs() < 1e-4, "{v:?} {n:?}");
        }
        // The R10 worked the spin out itself, so its parts are no better. A plain ball is not handed on yet.
        assert!(n.get(Value::BackSpin).is_some_and(|x| x.1) && n.get(Value::Marked).is_none());
        // The moment of the impact was not seen.
        d.say(&t::state_envelope(2));
        let mut blind = whole(1, [0x80, 0x00]);
        blind[13] = 0x2b;
        d.say(&blind);
        let n = shot(&mut s).numbers();
        assert_eq!((n.get(Value::Downswing), n.get(Value::Tempo), n.get(Value::FollowThrough)), (None, None, None));
        assert_eq!(n.sure(Value::Backswing), Some(0.5));
    }

    /// Even when the radar took something for a ball.
    #[test]
    fn a_warm_up_swing_never_counts() {
        let d = Device::default();
        let mut s = d.sensor("r10 warm-up");
        state(&mut s, State::Ready);
        d.say(&whole(0, [0x88, 0x0e]));
        assert_eq!(rejected(&mut s), Reject::PracticeSwing);
        d.say(&t::shot_envelope(43, 2800.0, 1.0));
        shot(&mut s);
    }

    #[test]
    fn drop_stops_it() {
        let d = Device::default();
        let mut s = d.sensor("r10 drop");
        state(&mut s, State::Ready);
        let start = Instant::now();
        drop(s);
        assert!(start.elapsed() < Duration::from_millis(250));
        assert_eq!(Arc::strong_count(&d.0), 1);
    }

    #[test]
    fn another_device_is_blamed_late() {
        let blamed = |name, tries| ble::refused(name, tries).contains("another");
        assert!((0..9).all(|n| !blamed("", n)));
        assert!((0..3).all(|n| !blamed("Forerunner", n)));
        assert!(blamed("Forerunner", 3));
    }
}
