// SPDX-License-Identifier: Apache-2.0
//! How far camera holes, round corners and system bars reach into the screen. The course is
//! drawn below them, text and buttons stay clear.

use bevy::prelude::*;

/// Physical pixels from each edge.
#[derive(Resource, Clone, Copy, Debug, Default, PartialEq)]
pub struct Insets {
    pub left: f32,
    pub top: f32,
    pub right: f32,
    pub bottom: f32,
}

impl Insets {
    pub fn new([left, top, right, bottom]: [f32; 4]) -> Self {
        Self { left, top, right, bottom }
    }
    pub fn scaled(self, k: f32) -> Self {
        Self::new([self.left * k, self.top * k, self.right * k, self.bottom * k])
    }
    /// The same phone the other way up: the camera hole is at the top, or on the left.
    #[cfg(any(test, target_os = "android"))]
    fn turned(self, wide: bool) -> Self {
        let hole = self.top.max(self.left).max(self.right);
        if wide { Self { left: hole, top: 0.0, ..self } } else { Self { left: 0.0, top: hole, right: 0.0, ..self } }
    }
    /// What is left of a screen of this size.
    pub fn inside(self, size: Vec2) -> Vec2 {
        (size - Vec2::new(self.left + self.right, self.top + self.bottom)).max(size * 0.25)
    }
}

pub struct InsetsPlugin;

impl Plugin for InsetsPlugin {
    fn build(&self, app: &mut App) {
        app.init_resource::<Insets>();
        #[cfg(target_os = "android")]
        app.add_systems(First, android::read.after(crate::smaller::shrink));
        #[cfg(all(target_os = "ios", feature = "desktop"))]
        app.add_systems(PreUpdate, ios);
    }
}

#[cfg(target_os = "android")]
pub mod android {
    use super::*;
    use crate::app::{Hud, Screen};
    use bevy::{
        android::{ANDROID_APP, android_activity::AndroidApp},
        window::PrimaryWindow,
    };
    use jni::{Env, JavaVM, errors::Result, jni_sig, jni_str, objects::JObject, refs::Global};
    use std::sync::Mutex;

    /// Whether the window was wide then, and what was free.
    static SEEN: Mutex<Option<(bool, Insets)>> = Mutex::new(None);

    /// Turning the phone from one landscape to the other sends no event, so this asks again and again.
    pub fn read(
        mut insets: ResMut<Insets>,
        share: Res<crate::smaller::Share>,
        time: Res<Time<Real>>,
        (screen, hud): (Res<State<Screen>>, Res<Hud>),
        windows: Query<&Window, With<PrimaryWindow>>,
        mut wait: Local<f32>,
        mut last: Local<Insets>,
        mut before: Local<(bool, bool)>,
        mut known: Local<[Option<Insets>; 2]>,
    ) {
        let wide = windows.single().is_ok_and(|w| w.width() > w.height());
        if wide != before.0 {
            // What it will be, until the system says so.
            *last = known[wide as usize].unwrap_or(last.turned(wide));
        }
        // An answer from before the turn is worth nothing.
        if let Some((_, new)) = SEEN.lock().ok().and_then(|mut s| s.take()).filter(|(w, _)| *w == wide) {
            known[wide as usize] = Some(new);
            *last = new;
        }
        let new = last.scaled(share.0);
        if *insets != new {
            info!("free of holes and bars: {new:?}");
            *insets = new;
        }
        *wait -= time.delta_secs();
        // A round has the edges for itself: a finger that aims there is not the gesture for going back.
        let round = *screen.get() == Screen::Play && !hud.paused;
        let now = (wide, round);
        let news = std::mem::replace(&mut *before, now) != now;
        if *wait > 0.0 && !news {
            return;
        }
        // Just after a turn the system may not have an answer yet.
        *wait = if news { 0.05 } else { 0.3 };
        let Some(app) = ANDROID_APP.get() else { return };
        let own = app.clone();
        // The window belongs to the Java main thread.
        app.run_on_java_main_thread(Box::new(move || {
            // SAFETY: the machine this app runs in.
            let vm = unsafe { JavaVM::from_raw(own.vm_as_ptr().cast()) };
            match vm.attach_current_thread(|env| measure(env, &own, round)) {
                Ok(Some(new)) => _ = SEEN.lock().map(|mut s| *s = Some(new)),
                Ok(None) => {}
                Err(e) => warn_once!("cannot read the insets of the window: {e}"),
            }
        }));
    }

    /// Brings the keyboard of the phone, or puts it away. The window system asks for it from the thread of the
    /// game, and newer versions of Android do not listen to that.
    pub fn keyboard(show: bool) {
        let Some(app) = ANDROID_APP.get() else { return };
        let own = app.clone();
        app.run_on_java_main_thread(Box::new(move || {
            // SAFETY: the machine this app runs in.
            let vm = unsafe { JavaVM::from_raw(own.vm_as_ptr().cast()) };
            if let Err(e) = vm.attach_current_thread(|env| ask(env, &own, show)) {
                warn!("no keyboard: {e}");
            }
        }));
    }

    fn ask(env: &mut Env, app: &AndroidApp, show: bool) -> Result<()> {
        let raw = app.activity_as_ptr() as jni::sys::jobject;
        // SAFETY: a global reference that lives as long as `app`.
        let activity = unsafe { env.as_cast_raw::<Global<JObject>>(&raw)? };
        let window = env.call_method(activity.as_ref(), jni_str!("getWindow"), jni_sig!("()Landroid/view/Window;"), &[])?.l()?;
        let view = env.call_method(&window, jni_str!("getDecorView"), jni_sig!("()Landroid/view/View;"), &[])?.l()?;
        let name = env.new_string("input_method")?;
        let sig = jni_sig!("(Ljava/lang/String;)Ljava/lang/Object;");
        let all = env.call_method(activity.as_ref(), jni_str!("getSystemService"), sig, &[(&name).into()])?.l()?;
        if show {
            // Zero: somebody asked for it, it is no mere guess of the game.
            let sig = jni_sig!("(Landroid/view/View;I)Z");
            env.call_method(&all, jni_str!("showSoftInput"), sig, &[(&view).into(), 0.into()])?;
        } else {
            let token = env.call_method(&view, jni_str!("getWindowToken"), jni_sig!("()Landroid/os/IBinder;"), &[])?.l()?;
            let sig = jni_sig!("(Landroid/os/IBinder;I)Z");
            env.call_method(&all, jni_str!("hideSoftInputFromWindow"), sig, &[(&token).into(), 0.into()])?;
        }
        Ok(())
    }

    fn measure(env: &mut Env, app: &AndroidApp, round: bool) -> Result<Option<(bool, Insets)>> {
        let raw = app.activity_as_ptr() as jni::sys::jobject;
        // SAFETY: a global reference that lives as long as `app`.
        let activity = unsafe { env.as_cast_raw::<Global<JObject>>(&raw)? };
        let window = env.call_method(activity.as_ref(), jni_str!("getWindow"), jni_sig!("()Landroid/view/Window;"), &[])?.l()?;
        let view = env.call_method(&window, jni_str!("getDecorView"), jni_sig!("()Landroid/view/View;"), &[])?.l()?;
        let all = env.call_method(&view, jni_str!("getRootWindowInsets"), jni_sig!("()Landroid/view/WindowInsets;"), &[])?.l()?;
        if all.is_null() {
            return Ok(None);
        }
        let mut get = |o: &JObject, name: &jni::strings::JNIStr| -> Result<f32> {
            Ok(env.call_method(o, name, jni_sig!("()I"), &[])?.i()? as f32)
        };
        let bars = [
            get(&all, jni_str!("getSystemWindowInsetLeft"))?,
            get(&all, jni_str!("getSystemWindowInsetTop"))?,
            get(&all, jni_str!("getSystemWindowInsetRight"))?,
            get(&all, jni_str!("getSystemWindowInsetBottom"))?,
        ];
        let mut most = bars;
        let hole = env.call_method(&all, jni_str!("getDisplayCutout"), jni_sig!("()Landroid/view/DisplayCutout;"), &[])?.l()?;
        if !hole.is_null() {
            let names = [
                jni_str!("getSafeInsetLeft"),
                jni_str!("getSafeInsetTop"),
                jni_str!("getSafeInsetRight"),
                jni_str!("getSafeInsetBottom"),
            ];
            for (m, name) in most.iter_mut().zip(names) {
                *m = m.max(env.call_method(&hole, name, jni_sig!("()I"), &[])?.i()? as f32);
            }
        }
        if AndroidApp::sdk_version() >= 31 {
            // From the top left, clockwise.
            for corner in 0..4 {
                let c = env
                    .call_method(
                        &all,
                        jni_str!("getRoundedCorner"),
                        jni_sig!("(I)Landroid/view/RoundedCorner;"),
                        &[corner.into()],
                    )?
                    .l()?;
                if !c.is_null() {
                    let r = env.call_method(&c, jni_str!("getRadius"), jni_sig!("()I"), &[])?.i()? as f32;
                    let side = if matches!(corner, 0 | 3) { 0 } else { 2 };
                    // The corner of a square just inside a circle.
                    most[side] = most[side].max(r * 0.293);
                }
            }
        }
        if bars.iter().any(|b| *b > 0.0) {
            hide(env, &window, &view)?;
        }
        let mut size = |name| env.call_method(&view, name, jni_sig!("()I"), &[])?.i();
        let size = (size(jni_str!("getWidth"))?, size(jni_str!("getHeight"))?);
        if crate::turn::OPEN && AndroidApp::sdk_version() >= 29 {
            edges(env, &view, round, size)?;
        }
        Ok(Some((size.0 > size.1, Insets::new(most))))
    }

    /// Keeps the left and the right edge from the system's gesture, or gives them back. While the bars are hidden
    /// there is no limit to how much of them.
    fn edges(env: &mut Env, view: &JObject, own: bool, (w, h): (i32, i32)) -> Result<()> {
        static NOW: Mutex<Option<(bool, i32, i32)>> = Mutex::new(None);
        let same = NOW.lock().is_ok_and(|mut n| n.replace((own, w, h)) == Some((own, w, h)));
        if same {
            return Ok(());
        }
        let list = env.new_object(jni_str!("java/util/ArrayList"), jni_sig!("()V"), &[])?;
        let wide = w.min(h) / 8;
        for (left, right) in [(0, wide), (w - wide, w)].into_iter().filter(|_| own) {
            let all = [left.into(), 0.into(), right.into(), h.into()];
            let rect = env.new_object(jni_str!("android/graphics/Rect"), jni_sig!("(IIII)V"), &all)?;
            env.call_method(&list, jni_str!("add"), jni_sig!("(Ljava/lang/Object;)Z"), &[(&rect).into()])?;
        }
        let sig = jni_sig!("(Ljava/util/List;)V");
        env.call_method(view, jni_str!("setSystemGestureExclusionRects"), sig, &[(&list).into()])?;
        Ok(())
    }

    /// Asks for the whole screen. A swipe from the edge still shows the bars for a moment.
    fn hide(env: &mut Env, window: &JObject, view: &JObject) -> Result<()> {
        if AndroidApp::sdk_version() < 30 {
            // Sticky, no navigation, no status, and a layout that does not move when they come and go.
            let flags = 0x1000 | 0x2 | 0x4 | 0x100 | 0x200 | 0x400;
            env.call_method(view, jni_str!("setSystemUiVisibility"), jni_sig!("(I)V"), &[flags.into()])?;
            return Ok(());
        }
        let sig = jni_sig!("()Landroid/view/WindowInsetsController;");
        let c = env.call_method(window, jni_str!("getInsetsController"), sig, &[])?.l()?;
        if c.is_null() {
            return Ok(());
        }
        let bars = env
            .call_static_method(jni_str!("android/view/WindowInsets$Type"), jni_str!("systemBars"), jni_sig!("()I"), &[])?
            .i()?;
        let by_swipe = 2;
        env.call_method(&c, jni_str!("setSystemBarsBehavior"), jni_sig!("(I)V"), &[by_swipe.into()])?;
        env.call_method(&c, jni_str!("hide"), jni_sig!("(I)V"), &[bars.into()])?;
        Ok(())
    }
}

/// The inner size of a window is its safe area there.
#[cfg(all(target_os = "ios", feature = "desktop"))]
fn ios(
    windows: Query<Entity, With<bevy::window::PrimaryWindow>>,
    mut insets: ResMut<Insets>,
    _main: bevy::ecs::system::NonSendMarker,
) {
    let Ok(e) = windows.single() else { return };
    bevy::winit::WINIT_WINDOWS.with_borrow(|all| {
        let Some(w) = all.get_window(e) else { return };
        let (Ok(out), Ok(free)) = (w.outer_position(), w.inner_position()) else { return };
        let (left, top) = ((free.x - out.x) as f32, (free.y - out.y) as f32);
        let (full, size) = (w.outer_size(), w.inner_size());
        let right = full.width as f32 - size.width as f32 - left;
        let bottom = full.height as f32 - size.height as f32 - top;
        insets.set_if_neq(Insets::new([left, top, right, bottom].map(|v| v.max(0.0))));
    });
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_camera_hole_turns_with_the_phone() {
        let up = Insets::new([0.0, 95.0, 0.0, 12.0]);
        let side = Insets::new([95.0, 0.0, 0.0, 12.0]);
        assert_eq!((up.turned(true), side.turned(false)), (side, up));
        assert_eq!(Insets::new([0.0, 0.0, 95.0, 12.0]).turned(false), up);
    }
}
