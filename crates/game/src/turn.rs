// SPDX-License-Identifier: Apache-2.0
//! Which way up a phone shows the game. The system turns the picture when it is asked to, and nothing starts again
//! for it: the window only gets another size.

use crate::{
    app::{Hud, Monitor, Profile, Round, Screen, SensorKind, Stage},
    display::PHONE,
    play::{Game, input},
    studio::Args,
};
use bevy::prelude::*;
use fairwhirl_sensors::State as Link;
use serde::{Deserialize, Serialize};

/// The setting "Screen".
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum Hold {
    /// Upright, but sideways with a launch monitor. Tablets as they are held.
    #[default]
    Auto,
    Upright,
    Sideways,
    /// As it is held.
    Free,
}

impl Hold {
    pub const ALL: [Self; 4] = [Self::Auto, Self::Upright, Self::Sideways, Self::Free];
}

/// What the system is asked for. Sideways means either side.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Way {
    Upright,
    Sideways,
    Free,
}

/// Whether there is anything but sideways. Without it everything is as it was before there was a choice.
pub const OPEN: bool = cfg!(feature = "upright");

/// How phones are held when nobody has said anything.
const USUAL: Way = if OPEN { Way::Upright } else { Way::Sideways };

/// What `Hold::Auto` means.
pub const AUTO: &str = match USUAL {
    Way::Upright => "Upright, but sideways with a launch monitor. Tablets as you hold them.",
    _ => "Sideways. Tablets as you hold them.",
};

/// Seconds a launch monitor may be gone, in the menus, before the picture turns back.
const GONE: f32 = 20.0;

pub fn way(hold: Hold, tablet: bool, monitor: bool) -> Way {
    match hold {
        _ if !OPEN => Way::Sideways,
        Hold::Upright => Way::Upright,
        Hold::Sideways => Way::Sideways,
        Hold::Free => Way::Free,
        Hold::Auto if tablet => Way::Free,
        Hold::Auto if monitor => Way::Sideways,
        Hold::Auto => USUAL,
    }
}

/// Whether a launch monitor is played with. It stays so for the whole round, and when the connection is lost for a while.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Played {
    on: bool,
    gone: f32,
}

impl Played {
    pub fn step(&mut self, chosen: bool, linked: bool, round: Option<bool>, dt: f32) -> bool {
        if chosen && linked || round == Some(true) {
            *self = Self { on: true, gone: 0.0 };
        } else if round.is_none() {
            self.gone += dt;
            self.on &= chosen && self.gone < GONE;
        }
        self.on
    }
}

#[derive(Resource, Debug, Default)]
pub struct Turn {
    /// There is something to turn.
    pub phone: bool,
    pub tablet: bool,
    played: Played,
    /// What was asked for last.
    pub now: Option<Way>,
    /// The screen stays on without a touch.
    awake: bool,
}

pub struct TurnPlugin;

impl Plugin for TurnPlugin {
    fn build(&self, app: &mut App) {
        app.init_resource::<Turn>().add_systems(PreUpdate, turn);
    }
}

/// Nobody aims, swings or watches a ball.
fn quiet(screen: Screen, hud: &Hud, game: Option<&Game>, keys: &input::Keys) -> bool {
    let between = match hud.stage {
        Stage::Aim => game.is_none_or(|g| !g.held()) && !keys.busy(),
        Stage::Loading | Stage::Flyover | Stage::HoleOver => true,
        Stage::Swing | Stage::Flight | Stage::Rest | Stage::Replay => false,
    };
    screen != Screen::Play || hud.paused || between
}

fn turn(
    mut t: ResMut<Turn>,
    (args, me, monitor): (Res<Args>, Res<Profile>, Res<Monitor>),
    (screen, hud, keys): (Res<State<Screen>>, Res<Hud>, Res<input::Keys>),
    (round, game): (Option<Res<Round>>, Option<Res<Game>>),
    time: Res<Time<Real>>,
    mut commands: Commands,
) {
    t.phone = PHONE || args.phone;
    if !t.phone {
        return;
    }
    #[cfg(target_os = "android")]
    if t.now.is_none() {
        t.tablet = android::tablet();
    }
    let chosen = me.settings.sensor != SensorKind::Off;
    let linked = !matches!(monitor.status.state, Link::Off | Link::Searching | Link::Connecting | Link::Error);
    // The results still belong to it.
    let playing = matches!(screen.get(), Screen::Play | Screen::Results);
    let with = round.filter(|_| playing).map(|r| r.with_sensor || monitor.kind != SensorKind::Off && linked);
    let played = t.played.step(chosen, linked, with, time.delta_secs());
    // Whoever plays with real clubs does not touch the screen for minutes.
    if t.awake != played {
        t.awake = played;
        #[cfg(target_os = "android")]
        android::awake(played);
        #[cfg(all(target_os = "ios", feature = "desktop"))]
        commands.queue(move |_: &mut World| awake(played));
    }
    if !OPEN {
        return;
    }
    let want = way(me.settings.hold, t.tablet, played);
    if t.now == Some(want) || t.now.is_some() && !quiet(*screen.get(), &hud, game.as_deref(), &keys) {
        return;
    }
    info!("the screen: {want:?}");
    t.now = Some(want);
    #[cfg(target_os = "android")]
    android::ask(want);
    commands.queue(move |w: &mut World| {
        #[cfg(all(target_os = "ios", feature = "desktop"))]
        ios(w, want);
        crate::studio::turned(w, want);
    });
}

#[cfg(all(target_os = "ios", feature = "desktop"))]
fn ios(w: &mut World, way: Way) {
    use bevy::window::PrimaryWindow;
    use winit::platform::ios::{ValidOrientations, WindowExtIOS};
    let Ok(e) = w.query_filtered::<Entity, With<PrimaryWindow>>().single(w) else { return };
    bevy::winit::WINIT_WINDOWS.with_borrow(|all| {
        if let Some(window) = all.get_window(e) {
            window.set_valid_orientations(match way {
                Way::Upright => ValidOrientations::Portrait,
                Way::Sideways => ValidOrientations::Landscape,
                Way::Free => ValidOrientations::LandscapeAndPortrait,
            });
        }
    });
}

#[cfg(all(target_os = "ios", feature = "desktop"))]
fn awake(on: bool) {
    use objc2_foundation::MainThreadMarker;
    if let Some(main) = MainThreadMarker::new() {
        // SAFETY: a switch of the app, set from its main thread.
        unsafe { objc2_ui_kit::UIApplication::sharedApplication(main).setIdleTimerDisabled(on) };
    }
}

#[cfg(target_os = "android")]
pub mod android {
    use super::Way;
    use bevy::{
        android::{ANDROID_APP, android_activity::WindowManagerFlags},
        prelude::*,
    };
    use jni::{Env, JavaVM, errors::Result, jni_sig, jni_str, objects::JObject, refs::Global};

    /// 600 points and more from side to side, as Android itself draws the line.
    pub fn tablet() -> bool {
        ANDROID_APP.get().and_then(|a| a.config().smallest_screen_width_dp()).is_some_and(|w| w >= 600)
    }

    /// The numbers of `ActivityInfo`: upright, sideways to either side, and as it is held. Whoever has locked the
    /// screen of a tablet means it.
    fn number(way: Way) -> i32 {
        match way {
            Way::Upright => 1,
            Way::Sideways => 6,
            Way::Free => 13,
        }
    }

    pub fn awake(on: bool) {
        let Some(app) = ANDROID_APP.get() else { return };
        let (flag, none) = (WindowManagerFlags::KEEP_SCREEN_ON, WindowManagerFlags::empty());
        if on { app.set_window_flags(flag, none) } else { app.set_window_flags(none, flag) }
    }

    pub fn ask(way: Way) {
        let Some(app) = ANDROID_APP.get() else { return };
        let own = app.clone();
        app.run_on_java_main_thread(Box::new(move || {
            // SAFETY: the machine this app runs in.
            let vm = unsafe { JavaVM::from_raw(own.vm_as_ptr().cast()) };
            if let Err(e) = vm.attach_current_thread(|env| set(env, own.activity_as_ptr() as jni::sys::jobject, number(way))) {
                warn!("cannot turn the screen: {e}");
            }
        }));
    }

    /// The same at the very start, from what was saved.
    ///
    /// # Safety
    /// The machine of an activity that is alive, and a global reference to it.
    pub unsafe fn first(vm: *mut jni::sys::JavaVM, activity: jni::sys::jobject, saves: &str, tablet: bool) {
        if !super::OPEN {
            return;
        }
        let hold = crate::roster::device(saves.as_ref()).settings.hold;
        // SAFETY: as above.
        let vm = unsafe { JavaVM::from_raw(vm) };
        if let Err(e) = vm.attach_current_thread(|env| set(env, activity, number(super::way(hold, tablet, false)))) {
            warn!("cannot turn the screen: {e}");
        }
        if let Err(e) = vm.attach_current_thread(|env| fade(env, activity)) {
            warn!("the screen turns in the way of the system: {e}");
        }
    }

    /// The old picture fades into the new one. Otherwise the system turns it round before a grey ground.
    fn fade(env: &mut Env, raw: jni::sys::jobject) -> Result<()> {
        // SAFETY: a global reference that lives as long as the activity.
        let activity = unsafe { env.as_cast_raw::<Global<JObject>>(&raw)? };
        let window = env.call_method(activity.as_ref(), jni_str!("getWindow"), jni_sig!("()Landroid/view/Window;"), &[])?.l()?;
        let sig = jni_sig!("()Landroid/view/WindowManager$LayoutParams;");
        let how = env.call_method(&window, jni_str!("getAttributes"), sig, &[])?.l()?;
        let crossfade = 1;
        env.set_field(&how, jni_str!("rotationAnimation"), jni_sig!("I"), crossfade.into())?;
        let sig = jni_sig!("(Landroid/view/WindowManager$LayoutParams;)V");
        env.call_method(&window, jni_str!("setAttributes"), sig, &[(&how).into()])?;
        Ok(())
    }

    fn set(env: &mut Env, raw: jni::sys::jobject, number: i32) -> Result<()> {
        // SAFETY: a global reference that lives as long as the activity.
        let activity = unsafe { env.as_cast_raw::<Global<JObject>>(&raw)? };
        env.call_method(activity.as_ref(), jni_str!("setRequestedOrientation"), jni_sig!("(I)V"), &[number.into()])?;
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[cfg(not(feature = "upright"))]
    #[test]
    fn without_a_choice_it_is_always_sideways() {
        for hold in Hold::ALL {
            assert_eq!([way(hold, false, false), way(hold, true, false), way(hold, false, true)], [Way::Sideways; 3]);
        }
        assert!(!crate::director::upright(0.44), "a tall window is laid out as before");
    }

    #[cfg(feature = "upright")]
    #[test]
    fn a_choice_by_hand_comes_first() {
        for monitor in [false, true] {
            for tablet in [false, true] {
                assert_eq!(way(Hold::Upright, tablet, monitor), Way::Upright);
                assert_eq!(way(Hold::Sideways, tablet, monitor), Way::Sideways);
                assert_eq!(way(Hold::Free, tablet, monitor), Way::Free);
            }
            assert_eq!(way(Hold::Auto, true, monitor), Way::Free);
        }
        assert_eq!(way(Hold::Auto, false, true), Way::Sideways);
        assert_eq!(way(Hold::Auto, false, false), USUAL);
    }

    #[test]
    fn a_launch_monitor_keeps_it_sideways_for_the_round() {
        let mut p = Played::default();
        assert!(!p.step(true, false, None, 0.1), "chosen, but not there");
        assert!(p.step(true, true, None, 0.1));
        // Lost for a long time in the middle of a round.
        (0..900).for_each(|_| assert!(p.step(true, false, Some(false), 0.1)));
        // In the menus a short while is nothing.
        (0..100).for_each(|_| assert!(p.step(true, false, None, 0.1)));
        assert!(p.step(true, true, None, 0.1));
        (0..150).for_each(|_| assert!(p.step(true, false, None, 0.1)));
        (0..100).for_each(|_| _ = p.step(true, false, None, 0.1));
        assert!(!p.step(true, false, None, 0.1), "switched off");
        assert!(p.step(true, true, Some(false), 0.1), "it came in the middle of a hole");
        assert!(p.step(false, false, Some(false), 0.1), "and is no longer chosen, but the round goes on");
        assert!(!p.step(false, false, None, 0.1));
        assert!(p.step(true, false, Some(true), 0.1), "a round with one that is not there yet");
    }
}
