// SPDX-License-Identifier: Apache-2.0
//! When the game stops by itself it leaves a note with the reason and the last lines of the
//! log. The next start says where that note is.

use crate::app::{Screen, Toast, ToastKind};
use bevy::{
    log::{
        BoxedLayer,
        tracing::{Event, Subscriber, field::Visit},
        tracing_subscriber::{Layer, layer::Context},
    },
    prelude::*,
};
use std::{collections::VecDeque, fmt::Write, path::PathBuf, sync::Mutex};

const LINES: usize = 80;
static LAST: Mutex<VecDeque<String>> = Mutex::new(VecDeque::new());

/// Where people can reach it. On Android only the shared storage is open to them.
fn file() -> Option<PathBuf> {
    #[cfg(target_os = "android")]
    let dir = bevy::android::ANDROID_APP.get()?.external_data_path()?;
    #[cfg(not(target_os = "android"))]
    let dir = crate::store::folder()?;
    Some(dir.join("crash.txt"))
}

struct Keep;

struct Words(String);

impl Visit for Words {
    fn record_debug(&mut self, field: &bevy::log::tracing::field::Field, value: &dyn std::fmt::Debug) {
        let name = if field.name() == "message" { String::new() } else { format!("{}=", field.name()) };
        write!(self.0, " {name}{value:?}").ok();
    }
}

impl<S: Subscriber> Layer<S> for Keep {
    fn on_event(&self, event: &Event<'_>, _: Context<'_, S>) {
        let m = event.metadata();
        let mut w = Words(format!("{} {} {}:", crate::app::now() % 86_400, m.level(), m.target()));
        event.record(&mut w);
        if let Ok(mut l) = LAST.lock() {
            l.push_back(w.0);
            if l.len() > LINES {
                l.pop_front();
            }
        }
    }
}

/// Listens to the log.
pub fn layer(_: &mut App) -> Option<BoxedLayer> {
    Some(Box::new(Keep))
}

/// Writes the note before anything else happens. Set after the engine's own hooks.
pub fn listen() {
    let before = std::panic::take_hook();
    std::panic::set_hook(Box::new(move |why| {
        let thread = std::thread::current().name().unwrap_or("a thread").to_string();
        let trace = std::backtrace::Backtrace::force_capture();
        // The thread that fell may hold the list.
        let last = LAST.try_lock().map(|l| Vec::from(l.clone()).join("\n")).unwrap_or_default();
        let text = format!(
            "Fairwhirl {} on {}\n{why}\nin {thread}\n\nThe log before it:\n{last}\n\n{trace}\n",
            env!("CARGO_PKG_VERSION"),
            std::env::consts::OS
        );
        if let Some(f) = file() {
            f.parent().map(std::fs::create_dir_all);
            std::fs::write(f, text).ok();
        }
        before(why);
        // A game whose picture has stopped helps nobody.
        #[cfg(target_os = "android")]
        std::process::exit(101);
    }));
}

/// The note is kept under another name, so that it is shown once.
fn tell(mut toasts: MessageWriter<Toast>) {
    let Some(f) = file().filter(|f| f.exists()) else { return };
    let old = f.with_file_name("last-crash.txt");
    if std::fs::rename(&f, &old).is_ok() {
        warn!("the game stopped last time, see {}", old.display());
        toasts.write(Toast {
            kind: ToastKind::Note,
            title: "The game stopped last time".into(),
            text: format!("What happened is in {}", old.display()),
        });
    }
}

pub struct CrashPlugin;

impl Plugin for CrashPlugin {
    fn build(&self, app: &mut App) {
        app.add_systems(OnExit(Screen::Loading), tell);
    }
    fn finish(&self, _: &mut App) {
        listen();
    }
}
