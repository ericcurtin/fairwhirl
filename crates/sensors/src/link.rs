// SPDX-License-Identifier: Apache-2.0
use crate::Source;
use crate::shot::{Hash, Measurements, Reject, Shot, rolls};
use fairwhirl_core::Club;
use std::cell::RefCell;
use std::collections::{HashMap, HashSet, VecDeque};
use std::fmt;
use std::panic::{AssertUnwindSafe, catch_unwind};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::{Receiver, Sender, channel};
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};
use std::thread::{self, JoinHandle};
use std::time::{Duration, Instant};

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum State {
    #[default]
    Off,
    Searching,
    Connecting,
    /// Connected, but not ready for a shot.
    Connected,
    /// Hit away.
    Ready,
    /// Known, but asleep, switched off or out of range.
    Asleep,
    Error,
}

/// Something the player should put right. `Display` gives a sentence.
#[derive(Clone, Debug, PartialEq)]
pub enum Hint {
    /// Degrees, when the monitor says.
    NotLevel {
        roll: Option<f32>,
        pitch: Option<f32>,
    },
    TooHot,
    Interference,
    NoBall,
    Other(String),
}

impl fmt::Display for Hint {
    fn fmt(&self, f: &mut fmt::Formatter) -> fmt::Result {
        match self {
            Hint::NotLevel { roll: Some(r), pitch: Some(p) } => {
                write!(f, "The monitor is not level. Side to side {r:.1}°, front to back {p:.1}°.")
            }
            Hint::NotLevel { .. } => f.write_str("The monitor is not level."),
            Hint::TooHot => f.write_str("The monitor is too hot. Move it into the shade."),
            Hint::Interference => f.write_str("Something disturbs the radar. Move metal, fans and people away from it."),
            Hint::NoBall => f.write_str("Place a ball in front of the monitor."),
            Hint::Other(s) => f.write_str(s),
        }
    }
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Status {
    pub state: State,
    /// One plain sentence for the player.
    pub message: String,
    pub device: Option<String>,
    /// Percent. Empty when the monitor does not say.
    pub battery: Option<u8>,
    pub hint: Option<Hint>,
    /// When the Open Connect port could not be opened: one that is free.
    pub free_port: Option<u16>,
    /// The port that Open Connect really waits on. Another than the chosen one where the system keeps that for itself.
    pub port: Option<u16>,
}

#[derive(Clone, Debug, PartialEq)]
pub enum Event {
    Status(Status),
    Shot(Box<Shot>),
    /// A reading that was not used, and why.
    Rejected(Reject),
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Hand {
    #[default]
    Right,
    Left,
}

/// What the game tells the monitor.
#[derive(Clone, Debug, PartialEq)]
pub struct Setup {
    /// Shots only count while armed.
    pub armed: bool,
    /// The club the game suggests, for monitors that want to be told. It never changes a shot.
    pub club: Club,
    /// The ball lies on the green and a real putt is waited for.
    pub putting: bool,
    pub hand: Hand,
    pub altitude_m: f64,
    pub temperature_c: f64,
    /// Monitor to ball. Empty keeps what the monitor has.
    pub tee_distance_m: Option<f64>,
    /// Ball to flag for the next shot. Some connector programs only get ready when they are told.
    pub to_pin_m: Option<f64>,
}

impl Default for Setup {
    fn default() -> Self {
        Self {
            armed: true,
            club: Club::Driver,
            putting: false,
            hand: Hand::Right,
            altitude_m: 0.0,
            temperature_c: 20.0,
            tee_distance_m: None,
            to_pin_m: None,
        }
    }
}

/// Anything that produces shots. Runs on its own thread and must return soon
/// after [`Link::stopped`] turns true.
pub trait Driver: Send + 'static {
    fn run(self, link: &Link);
}

/// A running monitor. Dropping it stops its thread.
pub struct Sensor {
    // The mutex only makes the handle `Sync`; `poll` never locks it.
    events: Mutex<Receiver<Event>>,
    shared: Arc<Shared>,
    status: Status,
    thread: Option<JoinHandle<()>>,
}

struct Shared {
    stop: AtomicBool,
    setup: Mutex<Setup>,
}

fn lock<T>(m: &Mutex<T>) -> MutexGuard<'_, T> {
    m.lock().unwrap_or_else(PoisonError::into_inner)
}

impl Sensor {
    pub fn start(source: Source, setup: Setup) -> Self {
        // Simulated shots repeat on purpose, so they keep their own memory.
        let seen = if matches!(source, Source::Simulated(_)) { Arc::default() } else { everywhere() };
        Self::spawn(source.name(), source, setup, seen)
    }

    /// Run a driver of your own.
    pub fn with_driver(name: &'static str, driver: impl Driver, setup: Setup) -> Self {
        Self::spawn(name, driver, setup, everywhere())
    }

    fn spawn(source: &'static str, driver: impl Driver, setup: Setup, seen: Arc<Mutex<Seen>>) -> Self {
        let (tx, rx) = channel();
        let shared = Arc::new(Shared { stop: AtomicBool::new(false), setup: Mutex::new(setup) });
        let link = Link { tx, shared: shared.clone(), source, status: RefCell::default(), seen, fresh: RefCell::default() };
        let run = move || {
            if catch_unwind(AssertUnwindSafe(|| driver.run(&link))).is_err() {
                link.state(State::Error, format!("{source} stopped because of a fault. Choose it again to restart it."));
            } else if link.status.borrow().state != State::Error {
                link.update(|s| *s = Status::default());
            }
        };
        let thread = thread::Builder::new().name(format!("sensor {source}")).spawn(run).ok();
        let mut status = Status::default();
        if thread.is_none() {
            status = Status { state: State::Error, message: "The system could not start the sensor.".into(), ..status };
        }
        Self { events: Mutex::new(rx), shared, status, thread }
    }

    /// The next event, if any. Never blocks. Call until it returns `None`.
    pub fn poll(&mut self) -> Option<Event> {
        let e = self.events.get_mut().unwrap_or_else(PoisonError::into_inner).try_recv().ok()?;
        if let Event::Status(s) = &e {
            self.status = s.clone();
        }
        Some(e)
    }

    /// The last status that [`poll`](Self::poll) returned.
    pub fn status(&self) -> &Status {
        &self.status
    }

    pub fn setup(&self) -> Setup {
        lock(&self.shared.setup).clone()
    }

    /// Change the club, hand, arming and so on. The monitor follows.
    pub fn update(&self, change: impl FnOnce(&mut Setup)) {
        change(&mut lock(&self.shared.setup));
    }
}

impl Drop for Sensor {
    fn drop(&mut self) {
        self.shared.stop.store(true, Ordering::SeqCst);
        let Some(thread) = self.thread.take() else { return };
        // Bluetooth can take seconds to let go; it finishes on its own.
        let limit = Instant::now() + Duration::from_millis(300);
        while !thread.is_finished() && Instant::now() < limit {
            thread::sleep(Duration::from_millis(2));
        }
        if thread.is_finished() {
            let _ = thread.join();
        }
    }
}

/// Shots already handled in this run of the game.
#[derive(Default)]
struct Seen {
    ids: HashSet<u64>,
    order: VecDeque<u64>,
    /// The values of the last shot of each device.
    last: HashMap<u64, u64>,
}

fn everywhere() -> Arc<Mutex<Seen>> {
    static SEEN: std::sync::OnceLock<Arc<Mutex<Seen>>> = std::sync::OnceLock::new();
    SEEN.get_or_init(Arc::default).clone()
}

impl Seen {
    fn add(&mut self, id: u64) -> bool {
        if !self.ids.insert(id) {
            return false;
        }
        self.order.push_back(id);
        if self.order.len() > 20_000 {
            self.ids.remove(&self.order.pop_front().unwrap());
        }
        true
    }
}

/// A driver's way to talk to the game.
pub struct Link {
    tx: Sender<Event>,
    shared: Arc<Shared>,
    source: &'static str,
    status: RefCell<Status>,
    seen: Arc<Mutex<Seen>>,
    /// Devices that sent a shot since the last connect.
    fresh: RefCell<HashSet<u64>>,
}

impl Link {
    pub fn stopped(&self) -> bool {
        self.shared.stop.load(Ordering::SeqCst)
    }

    /// Sleep, but wake up early when stopped. False when stopped.
    pub fn wait(&self, time: Duration) -> bool {
        let end = Instant::now() + time;
        loop {
            let left = end.saturating_duration_since(Instant::now());
            if self.stopped() || left.is_zero() {
                return !self.stopped();
            }
            thread::sleep(left.min(Duration::from_millis(10)));
        }
    }

    pub fn setup(&self) -> Setup {
        lock(&self.shared.setup).clone()
    }

    pub fn state(&self, state: State, message: impl Into<String>) {
        self.update(|s| (s.state, s.message) = (state, message.into()));
    }

    pub fn status(&self) -> Status {
        self.status.borrow().clone()
    }

    /// Change the status. The game only hears about real changes.
    pub fn update(&self, change: impl FnOnce(&mut Status)) {
        let mut s = self.status.borrow_mut();
        let old = s.clone();
        change(&mut s);
        if *s != old {
            let _ = self.tx.send(Event::Status(s.clone()));
        }
    }

    /// Call after each connect: a monitor may send its last shot again.
    pub fn connected(&self) {
        self.fresh.borrow_mut().clear();
    }

    /// Report a shot. `key` is the device's own number for it, 0 if none. A
    /// repeat has the same number and values, or is the first after a
    /// reconnect with the values of the last one before.
    pub fn shot(&self, device: &str, key: u64, m: Measurements) {
        let setup = self.setup();
        let from = Hash::new().text(self.source).text(device);
        let device_id = from.0;
        let id = from.num(key).values(&m).0;
        let values = Hash::new().values(&m).0;
        let new = {
            let mut seen = lock(&self.seen);
            let first = self.fresh.borrow_mut().insert(device_id);
            let replay = seen.last.insert(device_id, values) == Some(values) && first;
            seen.add(id) && !replay
        };
        // Remember refused shots too, or a repeat could slip in once armed.
        let event = if !new {
            Event::Rejected(Reject::Duplicate)
        } else {
            match m.check(setup.putting) {
                Err(why) => Event::Rejected(why),
                Ok(_) if !setup.armed => Event::Rejected(Reject::NotArmed),
                Ok((ball_speed, measured)) => Event::Shot(Box::new(Shot {
                    id,
                    source: self.source,
                    device: device.to_owned(),
                    putt: rolls(&measured, ball_speed, setup.putting),
                    ball_speed,
                    measured,
                })),
            }
        };
        let _ = self.tx.send(event);
    }

    /// Report a swing the monitor itself gave up on.
    pub fn reject(&self, why: Reject) {
        let _ = self.tx.send(Event::Rejected(why));
    }
}

#[cfg(test)]
pub(crate) mod testing {
    use super::*;

    /// Poll until `want` matches an event, or fail after five seconds.
    pub fn until<T>(s: &mut Sensor, mut want: impl FnMut(&Event) -> Option<T>) -> T {
        let end = Instant::now() + Duration::from_secs(5);
        let mut log = Vec::new();
        while Instant::now() < end {
            match s.poll() {
                Some(e) => {
                    if let Some(t) = want(&e) {
                        return t;
                    }
                    log.push(e);
                }
                None => thread::sleep(Duration::from_millis(1)),
            }
        }
        panic!("not seen: {log:#?}");
    }
    pub fn state(s: &mut Sensor, state: State) -> Status {
        until(s, |e| matches!(e, Event::Status(x) if x.state == state).then(|| e.clone()));
        s.status().clone()
    }
    pub fn shot(s: &mut Sensor) -> Shot {
        until(s, |e| if let Event::Shot(x) = e { Some((**x).clone()) } else { None })
    }
    pub fn rejected(s: &mut Sensor) -> Reject {
        until(s, |e| match e {
            Event::Rejected(r) => Some(*r),
            Event::Shot(x) => panic!("unexpected {x:?}"),
            _ => None,
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn ball(speed: f64) -> Measurements {
        Measurements { ball_speed: Some(speed), ..Default::default() }
    }

    struct Play(fn(&Link));
    impl Driver for Play {
        fn run(self, link: &Link) {
            self.0(link);
            while link.wait(Duration::from_secs(1)) {}
        }
    }

    #[test]
    fn handle_fits_in_a_game_engine() {
        fn check<T: Send + Sync + 'static>() {}
        check::<Sensor>();
    }

    #[test]
    fn a_shot_counts_once() {
        let play = |l: &Link| {
            l.shot("a", 1, ball(50.0));
            l.shot("a", 1, ball(50.0));
            l.shot("a", 1, ball(51.0)); // the counter restarted
            l.connected();
            l.shot("a", 9, ball(51.0)); // sent again under a new number
            l.shot("a", 10, ball(51.0)); // really the same speed again
            l.shot("a", 1, ball(50.0));
        };
        let mut s = Sensor::with_driver("once", Play(play), Setup::default());
        let mut got = Vec::new();
        for _ in 0..6 {
            got.push(testing::until(&mut s, |e| match e {
                Event::Shot(x) => Some(Ok((x.id, x.ball_speed))),
                Event::Rejected(r) => Some(Err(*r)),
                _ => None,
            }));
        }
        let speeds: Vec<_> = got.iter().map(|r| r.map(|x| x.1)).collect();
        let no = Err(Reject::Duplicate);
        assert_eq!(speeds, [Ok(50.0), no, Ok(51.0), no, Ok(51.0), no]);
        // Also with a new handle.
        let mut s = Sensor::with_driver("once", Play(|l| l.shot("a", 1, ball(50.0))), Setup::default());
        assert_eq!(testing::rejected(&mut s), Reject::Duplicate);
    }

    #[test]
    fn unarmed_shots_do_not_count_later() {
        let play = |l: &Link| {
            l.shot("a", 1, ball(50.0));
            while !l.setup().armed {
                l.wait(Duration::from_millis(1));
            }
            l.shot("a", 1, ball(50.0));
            l.shot("a", 2, ball(40.0));
        };
        let mut s = Sensor::with_driver("arming", Play(play), Setup { armed: false, ..Default::default() });
        assert_eq!(testing::rejected(&mut s), Reject::NotArmed);
        s.update(|x| (x.armed, x.club) = (true, Club::Iron7));
        assert_eq!(testing::rejected(&mut s), Reject::Duplicate);
        assert_eq!(testing::shot(&mut s).ball_speed, 40.0);
    }

    #[test]
    fn drop_is_quick_even_when_a_driver_hangs() {
        for stuck in [false, true] {
            let play: fn(&Link) = if stuck { |_| thread::sleep(Duration::from_secs(3)) } else { |_| () };
            let s = Sensor::with_driver("drop", Play(play), Setup::default());
            let t = Instant::now();
            drop(s);
            assert!(t.elapsed() < Duration::from_millis(900));
        }
    }

    #[test]
    fn a_crash_is_reported() {
        let mut s = Sensor::with_driver("crash", Play(|_| panic!("on purpose")), Setup::default());
        assert!(testing::state(&mut s, State::Error).message.contains("Choose it again"));
        assert_eq!(s.poll(), None);
    }
}
