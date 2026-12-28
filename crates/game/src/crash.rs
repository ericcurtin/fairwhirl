// SPDX-License-Identifier: Apache-2.0
//! When the game stops by itself it leaves a note with the reason and the last lines of the
//! log. The next start says where that note is.

use crate::{
    app::{Screen, Toast, ToastKind},
    studio::Args,
};
use bevy::{
    log::{
        BoxedLayer,
        tracing::{Event, Subscriber, field::Visit},
        tracing_subscriber::{Layer, layer::Context},
    },
    prelude::*,
    render::error_handler::{RenderError, RenderErrorHandler, RenderErrorPolicy},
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

fn note(why: &dyn std::fmt::Display) {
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

/// The thread the game stands and falls with. On a phone that is every one.
fn leads() -> bool {
    cfg!(target_os = "android") || std::thread::current().name() == Some("main")
}

/// Where the reason can be read, as the end of a message.
fn place() -> String {
    file().map_or(String::new(), |f| format!("\n\nWhat happened is in {}", f.display()))
}

/// A computer whose graphics cannot be used would show nothing at all: no window, no words.
/// On Windows there are two ways to the graphics card, so the other one is tried first.
pub fn guard() {
    let before = std::panic::take_hook();
    std::panic::set_hook(Box::new(move |why| {
        before(why);
        if UP.load(Relaxed) || !leads() {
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
        let help = if cfg!(target_os = "android") {
            "Fairwhirl cannot use the graphics of this device. An update of the system may help."
        } else {
            "Fairwhirl cannot use the graphics of this computer. Install the newest driver of your graphics card, then try again."
        };
        say(&format!("{help}{}", place()));
        #[cfg(target_os = "android")]
        std::process::exit(101);
    }));
}

/// The device can never run the game, which is known before anything is shown.
pub fn unfit(why: &str, text: &str) -> ! {
    note(&why);
    say(text);
    std::process::exit(1)
}

/// The graphics card refused something for good. The picture stands still from here on, so a
/// message says why, and the game ends when it was read. Asked again for every picture.
fn stopped(error: &RenderError, main: &mut World, _: &mut World) -> RenderErrorPolicy {
    static TOLD: AtomicBool = AtomicBool::new(false);
    static READ: AtomicBool = AtomicBool::new(false);
    let quiet = main.get_resource::<Args>().is_none_or(Args::alone);
    if !TOLD.swap(true, Relaxed) {
        note(&format!("the graphics stopped, {:?}: {}", error.ty, error.description));
        for mut w in main.query::<&mut Window>().iter_mut(main) {
            // On a computer it fills the screen and would hide the message.
            w.set_minimized(!quiet && cfg!(not(target_os = "android")));
        }
        std::thread::spawn(move || {
            if !quiet {
                say(&format!("The graphics of this device stopped, so Fairwhirl has to close.{}", place()));
            }
            READ.store(true, Relaxed);
            std::thread::sleep(std::time::Duration::from_secs(5));
            std::process::exit(1);
        });
    }
    if READ.load(Relaxed) {
        main.write_message(AppExit::error());
    }
    RenderErrorPolicy::StopRendering
}

/// A message without the engine. Returns when it was read.
fn say(text: &str) {
    #[cfg(target_os = "android")]
    android::say(text);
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

/// Android shows a message only from a thread that waits for touches.
#[cfg(target_os = "android")]
mod android {
    use bevy::android::ANDROID_APP;
    use jni::{Env, JavaVM, errors::Result, jni_sig, jni_str, objects::JObject, refs::Global};
    use std::{sync::mpsc, thread, time::Duration};

    fn show(env: &mut Env, text: &str) -> Result<Global<JObject<'static>>> {
        let app = ANDROID_APP.get().expect("it runs");
        let raw = app.activity_as_ptr() as jni::sys::jobject;
        // SAFETY: a global reference that lives as long as `app`.
        let activity = unsafe { env.as_cast_raw::<Global<JObject>>(&raw)? };
        env.call_static_method(jni_str!("android/os/Looper"), jni_str!("prepare"), jni_sig!("()V"), &[])?;
        let new = jni_sig!("(Landroid/content/Context;)V");
        let b = env.new_object(jni_str!("android/app/AlertDialog$Builder"), new, &[activity.as_ref().into()])?;
        let (title, text, close) = (env.new_string("Fairwhirl")?, env.new_string(text)?, env.new_string("Close")?);
        for (name, words) in [(jni_str!("setTitle"), &title), (jni_str!("setMessage"), &text)] {
            let sig = jni_sig!("(Ljava/lang/CharSequence;)Landroid/app/AlertDialog$Builder;");
            env.call_method(&b, name, sig, &[words.into()])?;
        }
        env.call_method(&b, jni_str!("setCancelable"), jni_sig!("(Z)Landroid/app/AlertDialog$Builder;"), &[false.into()])?;
        env.call_method(
            &b,
            jni_str!("setPositiveButton"),
            jni_sig!(
                "(Ljava/lang/CharSequence;Landroid/content/DialogInterface$OnClickListener;)Landroid/app/AlertDialog$Builder;"
            ),
            &[(&close).into(), (&JObject::null()).into()],
        )?;
        let d = env.call_method(&b, jni_str!("show"), jni_sig!("()Landroid/app/AlertDialog;"), &[])?.l()?;
        env.new_global_ref(d)
    }

    fn vm() -> Option<JavaVM> {
        // SAFETY: the machine this app runs in.
        ANDROID_APP.get().map(|a| unsafe { JavaVM::from_raw(a.vm_as_ptr().cast()) })
    }

    pub fn say(text: &str) {
        let (Some(vm), text) = (vm(), text.to_string()) else { return };
        let (send, shown) = mpsc::channel();
        thread::spawn(move || {
            let Some(vm) = self::vm() else { return };
            let end = vm.attach_current_thread(|env| -> Result<()> {
                send.send(show(env, &text)?).ok();
                env.call_static_method(jni_str!("android/os/Looper"), jni_str!("loop"), jni_sig!("()V"), &[])?;
                Ok(())
            });
            if let Err(e) = end {
                eprintln!("no message: {e}");
            }
        });
        let Ok(dialog) = shown.recv_timeout(Duration::from_secs(5)) else { return };
        let open = || vm.attach_current_thread(|env| env.call_method(&dialog, jni_str!("isShowing"), jni_sig!("()Z"), &[])?.z());
        while open().unwrap_or(false) {
            thread::sleep(Duration::from_millis(200));
        }
    }
}

/// Writes the note before anything else happens. Set after the engine's own hooks.
fn listen(quiet: bool) {
    let before = std::panic::take_hook();
    std::panic::set_hook(Box::new(move |why| {
        if std::thread::current().name() == Some(crate::update::THREAD) {
            // The game needs no updater.
            return before(why);
        }
        note(why);
        before(why);
        if !quiet && leads() {
            say(&format!("Fairwhirl had to stop.{}", place()));
        }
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
        app.insert_resource(RenderErrorHandler(stopped))
            .add_systems(OnExit(Screen::Loading), tell)
            .add_systems(PreStartup, || UP.store(true, Relaxed));
    }
    fn finish(&self, app: &mut App) {
        listen(app.world().get_resource::<Args>().is_none_or(Args::alone));
    }
}
