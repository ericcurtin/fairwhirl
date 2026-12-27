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
use std::{
    collections::VecDeque,
    fmt::Write,
    path::PathBuf,
    sync::{
        Mutex,
        atomic::{AtomicBool, Ordering::Relaxed},
    },
};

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
    #[cfg(feature = "steps")]
    return Some(Box::new(vec![Box::new(Keep) as BoxedLayer, Box::new(crate::steps::Steps)]));
    #[cfg(not(feature = "steps"))]
    Some(Box::new(Keep))
}

fn note(why: &std::panic::PanicHookInfo) {
    let thread = std::thread::current().name().unwrap_or("a thread").to_string();
    let trace = std::backtrace::Backtrace::force_capture();
    // The thread that fell may hold the list.
    let last = LAST.try_lock().map(|l| Vec::from(l.clone()).join("\n")).unwrap_or_default();
    let text = format!(
        "Fairwhirl {} on {}\n{why}\nin {thread}\n\nThe log before it:\n{last}\n\n{trace}\n",
        crate::VERSION,
        std::env::consts::OS
    );
    if let Some(f) = file() {
        f.parent().map(std::fs::create_dir_all);
        std::fs::write(f, text).ok();
    }
}

/// The engine has a window and a graphics card.
static UP: AtomicBool = AtomicBool::new(false);
/// Set for the program that starts instead of one that failed.
const AGAIN: &str = "FAIRWHIRL_AGAIN";

/// A computer whose graphics cannot be used would show nothing at all: no window, no words.
/// On Windows there are two ways to the graphics card, so the other one is tried first.
pub fn guard() {
    let before = std::panic::take_hook();
    std::panic::set_hook(Box::new(move |why| {
        before(why);
        if UP.load(Relaxed) || std::thread::current().name() != Some("main") {
            return;
        }
        let next = match std::env::var(AGAIN).as_deref() {
            Err(_) if std::env::var_os("WGPU_BACKEND").is_none() => Some("vulkan"),
            Ok("vulkan") => Some("dx12"),
            _ => None,
        };
        if let (true, Some(by), Ok(own)) = (cfg!(windows), next, std::env::current_exe()) {
            let mut c = std::process::Command::new(own);
            c.args(std::env::args_os().skip(1)).env("WGPU_BACKEND", by).env(AGAIN, by);
            if crate::update::on_trial() {
                // Somebody waits for this program to see whether the new version works.
                if let Ok(end) = c.status() {
                    std::process::exit(end.code().unwrap_or(101));
                }
            } else if c.spawn().is_ok() {
                std::process::exit(101);
            }
        }
        note(why);
        let place = file().map_or(String::new(), |f| format!("\n\nWhat happened is in {}", f.display()));
        say(&format!(
            "Fairwhirl cannot use the graphics of this computer. Install the newest driver of your graphics card, then try again.{place}"
        ));
    }));
}

/// A message without the engine.
fn say(text: &str) {
    #[cfg(all(windows, feature = "desktop"))]
    {
        use windows_sys::Win32::UI::WindowsAndMessaging::{MB_ICONERROR, MB_OK, MessageBoxW};
        let wide = |s: &str| s.encode_utf16().chain([0]).collect::<Vec<u16>>();
        let (text, title) = (wide(text), wide("Fairwhirl"));
        // SAFETY: both end with a zero and live until it returns.
        unsafe { MessageBoxW(std::ptr::null_mut(), text.as_ptr(), title.as_ptr(), MB_OK | MB_ICONERROR) };
    }
    let ways: &[&[&str]] = if cfg!(target_os = "macos") {
        &[&["osascript", "-e", "on run a", "-e", "display alert \"Fairwhirl\" message (item 1 of a)", "-e", "end run"]]
    } else if cfg!(target_os = "linux") {
        // Whatever the desktop has.
        &[
            &["zenity", "--error", "--title=Fairwhirl", "--no-markup", "--text"],
            &["kdialog", "--title", "Fairwhirl", "--error"],
            &["xmessage", "-center"],
            &["notify-send", "Fairwhirl"],
        ]
    } else {
        &[]
    };
    for w in ways {
        if std::process::Command::new(w[0]).args(&w[1..]).arg(text).status().is_ok_and(|s| s.code().is_some_and(|c| c < 2)) {
            break;
        }
    }
}

/// Writes the note before anything else happens. Set after the engine's own hooks.
pub fn listen() {
    let before = std::panic::take_hook();
    std::panic::set_hook(Box::new(move |why| {
        note(why);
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
        app.add_systems(OnExit(Screen::Loading), tell).add_systems(PreStartup, || UP.store(true, Relaxed));
    }
    fn finish(&self, _: &mut App) {
        listen();
    }
}
