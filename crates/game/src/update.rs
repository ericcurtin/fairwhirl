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
    Quiet,
    Looking,
    Newest,
    /// A version and how many megabytes it takes.
    Found(String, u64),
    /// How much of it is here, in percent.
    Loading(String, u64),
    Ready(String),
    Trouble(String),
}

impl News {
    pub fn line(&self, mode: Updates) -> String {
        match self {
            Self::None => "This copy does not update itself.".into(),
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
            Self::Ready(v) => format!("Version {v} is ready and comes with the next start."),
            Self::Trouble(s) => s.clone(),
        }
    }

    /// The word on the button, if there is something to do.
    pub fn button(&self) -> Option<&'static str> {
        match self {
            Self::None | Self::Looking | Self::Loading(..) => None,
            Self::Quiet | Self::Newest | Self::Trouble(_) => Some("Check now"),
            Self::Found(..) => Some("Get it now"),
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
}

#[cfg(feature = "desktop")]
mod work {
    use super::*;
    use crate::{
        app::{Profile, Screen, Toast, ToastKind},
        studio::Args,
    };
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
    }

    struct Desk {
        home: Home,
        own: Version,
        news: Mutex<News>,
        control: Control,
        mode: AtomicU8,
        again: AtomicBool,
        orders: Mutex<Option<Sender<Order>>>,
    }

    static DESK: OnceLock<Arc<Desk>> = OnceLock::new();

    /// This copy, if it is one of our packages.
    fn home() -> Option<(Home, Version)> {
        let own = option_env!("FAIRWHIRL_VERSION")?.parse().ok()?;
        Some((Home::find(crate::store::folder()?.join("updates"))?, own))
    }

    /// Builds for tests know another place, another key and another certificate.
    fn updater(own: Version) -> fairwhirl_update::Result<Updater> {
        Ok(Updater {
            web: match option_env!("FAIRWHIRL_TEST_CERT") {
                Some(f) => Web::trusting(std::fs::read(f)?),
                None => Web::new()?,
            },
            releases: option_env!("FAIRWHIRL_TEST_RELEASES").unwrap_or(RELEASES).into(),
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
        let (home, own) = home().filter(|_| args.demo.is_none() && !args.headless)?;
        if let Begin::Leave(code) = home.begin(own) {
            return Some(NonZeroU8::new(code.clamp(0, 255) as u8).map_or(AppExit::Success, AppExit::Error));
        }
        let news = home.ready().map_or(News::Quiet, |v| News::Ready(v.to_string())).into();
        let desk = Desk { home, own, news, control: default(), mode: default(), again: default(), orders: default() };
        DESK.set(Arc::new(desk)).ok();
        None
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
            News::Ready(_) => {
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
            if d.again.load(Relaxed) {
                d.home.again();
            }
        }
    }

    pub fn plug(app: &mut App) {
        app.add_systems(OnExit(Screen::Loading), start).add_systems(Update, (follow, tell).chain());
    }

    fn start(me: Res<Profile>) {
        let Some(d) = DESK.get().cloned() else { return };
        d.mode.store(me.settings.updates as u8, Relaxed);
        let (tx, rx) = channel();
        if d.orders.lock().map(|mut o| o.replace(tx)).is_ok_and(|o| o.is_none()) {
            let done = thread::Builder::new().name("updates".into()).spawn(move || d.work(&rx));
            if let Err(e) = done {
                warn!("no thread for updates: {e}");
            }
        }
    }

    /// Passes on what the player wants and what the thread says.
    fn follow(me: Res<Profile>, screen: Res<State<Screen>>, mut news: ResMut<News>) {
        let Some(d) = DESK.get() else { return };
        let mode = me.settings.updates as u8;
        if d.mode.swap(mode, Relaxed) != mode {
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

    fn tell(news: Res<News>, screen: Res<State<Screen>>, mut toasts: MessageWriter<Toast>, mut told: Local<String>) {
        if *screen.get() == Screen::Play || *screen.get() == Screen::Loading {
            return;
        }
        let (title, text, v) = match &*news {
            News::Ready(v) => ("New version ready", format!("{v} comes with the next start."), v),
            News::Found(v, mb) => ("New version", format!("{v}, {mb} MB. Get it in the settings, under Comfort."), v),
            _ => return,
        };
        if *told != *v {
            told.clone_from(v);
            toasts.write(Toast { kind: ToastKind::Note, title: title.into(), text });
        }
    }

    impl Desk {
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
                match self.turn(matches!(order, Order::Get) || mode == Updates::Automatic as u8) {
                    Ok(n) => self.say(n),
                    Err(Fault::Stopped) => return,
                    Err(e) => {
                        info!("no update: {e}");
                        let quiet = matches!((&e, &order), (Fault::Net(_), Order::Turn));
                        if matches!(e, Fault::Net(_)) {
                            wait = AGAIN;
                        }
                        self.say(match self.home.ready() {
                            Some(v) => News::Ready(v.to_string()),
                            None if quiet => News::Quiet,
                            None => News::Trouble(words(&e)),
                        });
                    }
                }
            }
        }

        fn turn(&self, get: bool) -> fairwhirl_update::Result<News> {
            self.control.step()?;
            let u = updater(self.own)?;
            let Some(n) = u.look(&self.home.bad())? else { return Ok(News::Newest) };
            let v = n.version.to_string();
            if self.home.ready() != Some(n.version) {
                if !get {
                    return Ok(News::Found(v, u.size(&n, &self.home, &self.control)?.div_ceil(1_000_000)));
                }
                self.say(News::Loading(v.clone(), 0));
                u.load(&n, &self.home, &self.control)?;
                info!("version {v} is ready");
            }
            Ok(News::Ready(v))
        }
    }

    fn words(e: &Fault) -> String {
        match e {
            Fault::Net(s) if s.contains("certificate") => "No safe connection. Is the clock of this device right?".into(),
            Fault::Net(_) => "No connection. The game tries again later.".into(),
            Fault::Bad(_) => "What came is not what it should be, so it was thrown away.".into(),
            Fault::Room(b) => format!("The disk is too full. {} MB have to be free.", b.div_ceil(1_000_000)),
            Fault::Place(p) => format!("The game may not write to {}, so it cannot update itself.", p.display()),
            Fault::Disk(_) | Fault::Stopped => "It could not be written to the disk.".into(),
        }
    }
}

pub use work::{begin, leave, now, on_trial, press};

pub struct UpdatePlugin;

impl Plugin for UpdatePlugin {
    fn build(&self, app: &mut App) {
        app.init_resource::<News>();
        work::plug(app);
    }
}
