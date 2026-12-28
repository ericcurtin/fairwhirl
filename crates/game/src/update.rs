// SPDX-License-Identifier: Apache-2.0
//! Newer versions come by themselves: a quiet thread looks for them after the title is there,
//! fetches what is missing, and the next start changes over. See the crate `fairwhirl-update`.

use crate::app::Updates;
use bevy::prelude::*;

/// What is known about newer versions, for the settings.
#[cfg_attr(not(feature = "desktop"), allow(dead_code))]
#[derive(Resource, Clone, Debug, Default, PartialEq)]
pub enum News {
    /// Built from source, or from another shop.
    #[default]
    None,
    /// Something is wrong with the updater itself. The game goes on.
    Off,
    Quiet,
    Looking,
    Newest,
    /// A version and how many megabytes it takes.
    Found(String, u64),
    /// How much of it is here, in percent.
    Loading(String, u64),
    Ready(String),
    /// Ready, but the system of the phone wants to ask first.
    #[cfg_attr(not(target_os = "android"), allow(dead_code))]
    Asks(String),
    /// Out, but this device only takes it from elsewhere.
    #[cfg_attr(not(target_os = "ios"), allow(dead_code))]
    Elsewhere(String),
    Trouble(String),
}

impl News {
    pub fn line(&self, mode: Updates) -> String {
        match self {
            Self::None => "This copy does not update itself.".into(),
            Self::Off => "Something went wrong. No updates until the next start.".into(),
            Self::Quiet => match mode {
                Updates::Automatic => "New versions come by themselves.",
                Updates::Ask => "You are asked before a new version is fetched.",
                Updates::Off => "Nothing is looked for or fetched.",
            }
            .into(),
            Self::Looking => "Looking for a new version.".into(),
            Self::Newest => "This is the newest version.".into(),
            Self::Found(v, mb) => format!("Version {v} is there, {mb} MB."),
            Self::Loading(v, part) => format!("Fetching version {v}, {part}%."),
            Self::Ready(v) if cfg!(target_os = "android") => format!("Version {v} is ready and comes when you leave the game."),
            Self::Ready(v) => format!("Version {v} is ready and comes with the next start."),
            Self::Asks(v) => format!("Version {v} is ready. Your phone asks once if it may come."),
            Self::Elsewhere(v) => format!("Version {v} is out. How to get it here is in the install guide."),
            Self::Trouble(s) => s.clone(),
        }
    }

    /// The word on the button, if there is something to do.
    pub fn button(&self) -> Option<&'static str> {
        match self {
            Self::None | Self::Off | Self::Looking | Self::Loading(..) => None,
            Self::Quiet | Self::Newest | Self::Elsewhere(_) | Self::Trouble(_) => Some("Check now"),
            Self::Found(..) => Some("Get it now"),
            Self::Asks(_) => Some("Install it now"),
            Self::Ready(_) if cfg!(target_os = "android") => Some("Install it now"),
            Self::Ready(_) => Some("Start it now"),
        }
    }
}

#[cfg(not(feature = "desktop"))]
mod work {
    use super::*;
    pub fn begin(_: &crate::studio::Args) -> Option<AppExit> {
        None
    }
    pub fn now() -> AppExit {
        AppExit::error()
    }
    pub fn press(_: &News) -> bool {
        false
    }
    pub fn leave() {}
    pub fn on_trial() -> bool {
        false
    }
    pub fn plug(_: &mut App) {}
    pub const THREAD: &str = "updates";
}

#[cfg(feature = "desktop")]
mod work {
    #[cfg(target_os = "android")]
    use super::android;
    use super::*;
    use crate::{
        app::{Profile, Screen, Toast, ToastKind},
        studio::Args,
    };
    #[cfg(any(target_os = "android", target_os = "ios"))]
    use fairwhirl_update::home::Kind;
    pub use fairwhirl_update::home::on_trial;
    use fairwhirl_update::{Begin, Control, Fault, Home, RELEASES, Updater, Version, Web, humble, known};
    use std::{
        num::NonZeroU8,
        sync::{
            Arc, Mutex, OnceLock,
            atomic::{AtomicBool, AtomicU8, Ordering::Relaxed},
            mpsc::{Receiver, RecvTimeoutError, Sender, channel},
        },
        thread,
        time::Duration,
    };

    /// After the title, between two looks, and after one without a network.
    const FIRST: Duration = Duration::from_secs(5);
    const OFTEN: Duration = Duration::from_secs(4 * 3600);
    const AGAIN: Duration = Duration::from_secs(600);

    enum Order {
        /// As if the time had come.
        Turn,
        Look,
        Get,
        /// Get it and put it in place while the player waits.
        #[cfg_attr(not(target_os = "android"), allow(dead_code))]
        Install,
    }

    struct Desk {
        home: Home,
        own: Version,
        news: Mutex<News>,
        control: Control,
        mode: AtomicU8,
        again: AtomicBool,
        /// The system wants to ask the player first.
        #[cfg_attr(not(target_os = "android"), allow(dead_code))]
        asks: AtomicBool,
        thrifty: AtomicBool,
        orders: Mutex<Option<Sender<Order>>>,
    }

    static DESK: OnceLock<Arc<Desk>> = OnceLock::new();
    /// Not for scripts.
    static WANTED: AtomicBool = AtomicBool::new(false);
    static FAILED: AtomicBool = AtomicBool::new(false);
    /// Another app is in front, and no round is open.
    #[cfg(target_os = "android")]
    static GONE: AtomicBool = AtomicBool::new(false);
    /// The player has asked for the new version and is on the way through the questions of the system.
    #[cfg(target_os = "android")]
    static WISH: AtomicBool = AtomicBool::new(false);

    /// The name of every thread here. If one falls, the game goes on, see `crash.rs`.
    pub const THREAD: &str = "updates";

    /// Something is wrong with the updater itself: it is off until the next start.
    pub(super) fn fail(why: &str) {
        warn!("no updates until the next start: {why}");
        FAILED.store(true, Relaxed);
    }

    pub(super) fn failed() -> bool {
        FAILED.load(Relaxed)
    }

    fn aside(f: impl FnOnce() + Send + 'static) {
        let work = || {
            if std::panic::catch_unwind(std::panic::AssertUnwindSafe(f)).is_err() {
                fail("a thread fell");
            }
        };
        if let Err(e) = thread::Builder::new().name(THREAD.into()).spawn(work) {
            warn!("no thread for updates: {e}");
        }
    }

    /// This copy, if it is one of our packages.
    fn home() -> Option<(Home, Version)> {
        let own = option_env!("FAIRWHIRL_VERSION")?.parse().ok()?;
        let work = crate::store::folder()?.join("updates");
        #[cfg(target_os = "android")]
        let home = Home { program: android::package()?, kind: Kind::System, work };
        // Only to look: an app cannot change itself there.
        #[cfg(target_os = "ios")]
        let home = Home { program: work.clone(), kind: Kind::System, work };
        #[cfg(not(any(target_os = "android", target_os = "ios")))]
        let home = Home::find(work)?;
        Some((home, own))
    }

    /// Courses come from the same place, signed with the same key.
    pub fn shop(dir: std::path::PathBuf) -> fairwhirl_update::Result<fairwhirl_update::courses::Shop> {
        Ok(fairwhirl_update::courses::Shop { web: Web::usual()?, releases: RELEASES.into(), keys: known(), dir })
    }

    fn updater(own: Version) -> fairwhirl_update::Result<Updater> {
        Ok(Updater {
            web: Web::usual()?,
            releases: RELEASES.into(),
            keys: known(),
            package: format!(
                "{}-{}",
                std::env::consts::OS,
                if cfg!(target_arch = "aarch64") { "arm64" } else { std::env::consts::ARCH }
            ),
            own,
        })
    }

    pub fn begin(args: &Args) -> Option<AppExit> {
        WANTED.store(args.demo.is_none() && !args.headless, Relaxed);
        // On a phone the system changes over, so there is nothing to do before the title.
        if cfg!(target_os = "android") || !WANTED.load(Relaxed) {
            return None;
        }
        let (home, own) = home()?;
        if let Begin::Leave(code) = home.begin(own) {
            return Some(NonZeroU8::new(code.clamp(0, 255) as u8).map_or(AppExit::Success, AppExit::Error));
        }
        Desk::open(home, own);
        None
    }

    /// Gives a new version to the system, which keeps it until it is told to change over.
    #[cfg(target_os = "android")]
    fn hand_over(u: &Updater, n: &fairwhirl_update::News, home: &Home, c: &Control) -> fairwhirl_update::Result {
        let out = u.hand_over(n, home, c, android::open)?;
        let session = out.session;
        out.close()?;
        home.set_session(n.version, session)
    }

    /// Half a minute, in which the game is ended or something is said. True: the player is asked.
    #[cfg(target_os = "android")]
    fn wait_for_the_system() -> bool {
        for _ in 0..300 {
            match &*android::said() {
                "" => thread::sleep(Duration::from_millis(100)),
                "ask" => return android::ask(),
                why => {
                    info!("the system did not take the new version: {why}");
                    return false;
                }
            }
        }
        false
    }

    /// Whether the game is in front. If not, and no round is open, it is the best moment to change over.
    #[cfg(target_os = "android")]
    pub fn away(gone: bool) {
        GONE.store(gone, Relaxed);
        let Some(d) = DESK.get().cloned() else { return };
        if gone {
            aside(move || d.change());
        } else if WISH.swap(false, Relaxed) {
            // Back from the settings of the phone. If it is allowed now, nothing more has to be pressed.
            aside(move || {
                if let Some(n) = d.ready() {
                    d.say(n);
                }
                if android::allowed() {
                    d.install();
                }
            });
        }
    }

    /// `--update`: gets the newest version without playing.
    pub fn now() -> AppExit {
        let Some((home, own)) = home() else {
            println!("{}", News::None.line(Updates::Off));
            return AppExit::error();
        };
        let done = updater(own).and_then(|u| {
            let Some(n) = u.look(&home.bad())? else { return Ok(own) };
            println!("fetching version {}", n.version);
            u.load(&n, &home, &default())?;
            home.change(own)?;
            Ok(n.version)
        });
        match done {
            Ok(v) => println!("this is version {v}, the newest"),
            Err(e) => {
                println!("{e}");
                return AppExit::error();
            }
        }
        AppExit::Success
    }

    /// The button in the settings. True: the game ends now and starts again.
    pub fn press(news: &News) -> bool {
        let Some(d) = DESK.get() else { return false };
        let order = match news {
            #[cfg(target_os = "android")]
            News::Ready(_) | News::Asks(_) => {
                let d = d.clone();
                WISH.store(true, Relaxed);
                aside(move || d.install());
                return false;
            }
            #[cfg(not(target_os = "android"))]
            News::Ready(_) | News::Asks(_) => {
                d.again.store(true, Relaxed);
                return true;
            }
            News::Found(..) => Order::Get,
            _ => Order::Look,
        };
        d.order(order);
        false
    }

    /// The last thing of all.
    pub fn leave() {
        if let Some(d) = DESK.get() {
            d.control.stop.store(true, Relaxed);
            d.home.left();
            if d.again.load(Relaxed) {
                d.home.again();
            }
        }
    }

    pub fn plug(app: &mut App) {
        app.add_systems(OnExit(Screen::Loading), start).add_systems(Update, (follow, tell).chain());
    }

    fn start(me: Res<Profile>, mut begun: Local<bool>) {
        if std::mem::replace(&mut *begun, true) || !WANTED.load(Relaxed) {
            return;
        }
        let (mode, thrifty) = (me.settings.updates as u8, me.settings.wifi_only);
        aside(move || {
            #[cfg(target_os = "android")]
            if let Some((home, own)) = home() {
                Desk::open(home, own);
            }
            let Some(d) = DESK.get() else { return };
            d.mode.store(mode, Relaxed);
            d.thrifty.store(thrifty, Relaxed);
            let (tx, rx) = channel();
            _ = d.orders.lock().map(|mut o| *o = Some(tx));
            d.work(&rx);
        });
    }

    /// Passes on what the player wants and what the thread says.
    fn follow(me: Res<Profile>, screen: Res<State<Screen>>, mut news: ResMut<News>) {
        if failed() {
            _ = news.set_if_neq(News::Off);
            return;
        }
        let Some(d) = DESK.get() else { return };
        let mode = me.settings.updates as u8;
        if d.mode.swap(mode, Relaxed) != mode || d.thrifty.swap(me.settings.wifi_only, Relaxed) != me.settings.wifi_only {
            d.order(Order::Turn);
        }
        d.control.hold.store(*screen.get() == Screen::Play, Relaxed);
        let Ok(mut now) = d.news.try_lock().map(|n| n.clone()) else { return };
        if let News::Loading(_, part) = &mut now {
            // It never goes back in view.
            let before = if let News::Loading(_, p) = *news { p } else { 0 };
            *part = d.control.share().max(before);
        }
        news.set_if_neq(now);
    }

    fn tell(
        news: Res<News>,
        me: Res<Profile>,
        screen: Res<State<Screen>>,
        mut toasts: MessageWriter<Toast>,
        mut told: Local<String>,
    ) {
        if *screen.get() == Screen::Play || *screen.get() == Screen::Loading {
            return;
        }
        let (title, text, v) = match &*news {
            News::Ready(v) => ("New version ready", news.line(default()), v),
            News::Asks(v) => ("New version ready", format!("{v} can be installed in the settings, under Comfort."), v),
            News::Elsewhere(v) => ("New version", news.line(default()), v),
            News::Found(..) if me.settings.updates == Updates::Automatic => return,
            News::Found(v, mb) => ("New version", format!("{v}, {mb} MB. Get it in the settings, under Comfort."), v),
            _ => return,
        };
        if *told != *v {
            told.clone_from(v);
            toasts.write(Toast { kind: ToastKind::Note, title: title.into(), text });
        }
    }

    impl Desk {
        fn open(home: Home, own: Version) {
            let desk = Desk {
                home,
                own,
                news: News::Quiet.into(),
                control: default(),
                mode: default(),
                again: default(),
                asks: default(),
                thrifty: default(),
                orders: default(),
            };
            if let Some(n) = desk.ready() {
                desk.say(n);
            }
            DESK.set(Arc::new(desk)).ok();
        }

        fn order(&self, o: Order) {
            if let Ok(Some(tx)) = self.orders.lock().as_deref() {
                tx.send(o).ok();
            }
        }

        fn say(&self, n: News) {
            _ = self.news.lock().map(|mut s| *s = n);
        }

        fn work(&self, orders: &Receiver<Order>) {
            humble();
            self.home.title(self.own);
            let mut wait = FIRST;
            loop {
                let order = match orders.recv_timeout(wait) {
                    Ok(o) => o,
                    Err(RecvTimeoutError::Timeout) => Order::Turn,
                    Err(RecvTimeoutError::Disconnected) => return,
                };
                let mode = self.mode.load(Relaxed);
                wait = OFTEN;
                if matches!(order, Order::Turn) {
                    if mode == Updates::Off as u8 {
                        continue;
                    }
                } else {
                    self.say(News::Looking);
                }
                let get = matches!(order, Order::Get | Order::Install) || mode == Updates::Automatic as u8 && !self.costs();
                if !get && mode == Updates::Automatic as u8 {
                    // Perhaps there is Wi-Fi then.
                    wait = AGAIN;
                }
                match self.turn(get) {
                    Ok(n) => {
                        self.say(n);
                        #[cfg(target_os = "android")]
                        if GONE.load(Relaxed) {
                            self.change();
                        } else if matches!(order, Order::Install) && android::install(self.home.session()) {
                            wait_for_the_system();
                        }
                    }
                    Err(Fault::Stopped) => return,
                    Err(e) => {
                        info!("no update: {e}");
                        let quiet = matches!((&e, &order), (Fault::Net(_) | Fault::Busy, Order::Turn));
                        if matches!(e, Fault::Net(_) | Fault::Busy) {
                            wait = AGAIN;
                        }
                        self.say(match self.ready() {
                            Some(n) => n,
                            None if quiet => News::Quiet,
                            None => News::Trouble(words(&e)),
                        });
                    }
                }
            }
        }

        /// What to say when a version waits.
        fn ready(&self) -> Option<News> {
            let v = self.home.ready()?.to_string();
            #[cfg(target_os = "android")]
            if self.asks.load(Relaxed) || !android::allowed() {
                return Some(News::Asks(v));
            }
            Some(News::Ready(v))
        }

        /// The player waits for it.
        #[cfg(target_os = "android")]
        fn install(&self) {
            if android::ask() {
                return;
            }
            if android::install(self.home.session()) {
                wait_for_the_system();
            } else {
                // The system has thrown it away after a no, so it has to be handed over again.
                self.order(Order::Install);
            }
        }

        /// Lets the system change over while nobody looks.
        #[cfg(target_os = "android")]
        fn change(&self) {
            if !matches!(self.ready(), Some(News::Ready(_))) {
                return;
            }
            info!("the system may change over now");
            if !android::install(self.home.session()) {
                return info!("the system does not take it: {}", android::said());
            }
            for _ in 0..100 {
                thread::sleep(Duration::from_millis(100));
                match &*android::said() {
                    "" => {}
                    "ask" => {
                        // Nobody would see the question now.
                        info!("the system wants to ask first");
                        self.asks.store(true, Relaxed);
                        if let Some(n) = self.ready() {
                            self.say(n);
                        }
                        return;
                    }
                    why => return info!("the system did not take the new version: {why}"),
                }
            }
        }

        /// Whether to leave it for another time, because it would cost money.
        fn costs(&self) -> bool {
            #[cfg(target_os = "android")]
            return self.thrifty.load(Relaxed) && android::metered();
            #[cfg(not(target_os = "android"))]
            false
        }

        /// Whether this version waits to take its place.
        fn has(&self, v: Version) -> bool {
            #[cfg(target_os = "android")]
            if !android::there(self.home.session()) {
                return false;
            }
            self.home.ready() == Some(v)
        }

        fn turn(&self, get: bool) -> fairwhirl_update::Result<News> {
            self.control.step()?;
            let u = updater(self.own)?;
            if cfg!(target_os = "ios") {
                return Ok(u.newest()?.map_or(News::Newest, |h| News::Elsewhere(h.version.to_string())));
            }
            let Some(n) = u.look(&self.home.bad())? else {
                self.home.sweep();
                return Ok(News::Newest);
            };
            let v = n.version.to_string();
            if !self.has(n.version) {
                info!("version {v} is there, to be fetched now: {get}");
                if !get {
                    return Ok(News::Found(v, u.size(&n, &self.home, &self.control)?.div_ceil(1_000_000)));
                }
                self.say(News::Loading(v.clone(), 0));
                #[cfg(target_os = "android")]
                hand_over(&u, &n, &self.home, &self.control)?;
                #[cfg(not(target_os = "android"))]
                u.load(&n, &self.home, &self.control)?;
                info!("version {v} is ready");
            }
            Ok(self.ready().unwrap_or(News::Quiet))
        }
    }

    fn words(e: &Fault) -> String {
        match e {
            Fault::Net(s) if s.contains("certificate") => "No safe connection. Is the clock of this device right?".into(),
            Fault::Net(_) => "No connection. The game tries again later.".into(),
            Fault::Bad(_) => "What came is not what it should be, so it was thrown away.".into(),
            Fault::Room(b) => format!("The disk is too full. {} MB have to be free.", b.div_ceil(1_000_000)),
            Fault::Place(_) if cfg!(target_os = "macos") => {
                "The game cannot update itself here. Put Fairwhirl into your Applications folder.".into()
            }
            Fault::Place(p) => format!("The game may not write to {}, so it cannot update itself.", p.display()),
            Fault::Busy => "Another copy of the game is fetching it.".into(),
            Fault::Disk(_) | Fault::Stopped => "It could not be written to the disk.".into(),
        }
    }
}

#[cfg(target_os = "android")]
mod android;
#[cfg(target_os = "android")]
pub use work::away;
#[cfg(feature = "desktop")]
pub use work::shop;
pub use work::{THREAD, begin, leave, now, on_trial, press};
#[cfg(target_os = "android")]
use work::{fail, failed};

pub struct UpdatePlugin;

impl Plugin for UpdatePlugin {
    fn build(&self, app: &mut App) {
        app.init_resource::<News>();
        work::plug(app);
    }
}
