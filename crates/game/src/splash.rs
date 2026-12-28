// SPDX-License-Identifier: Apache-2.0
//! The picture before the first one of the game. Android shows it by itself as soon as somebody
//! touches the icon, and `cargo xtask package android` makes it: the same blue and the same mark in
//! the same place as the loading picture. It goes when the game has a window, long before anything
//! is drawn there, so the game lays the same picture over its window until then.

/// The blue of the loading picture.
pub const BLUE: u32 = 0x152B4F;
/// Side of the mark in the middle of the screen, in points.
pub const MARK: f32 = 112.0;

/// The loading picture is on the screen.
#[cfg(not(target_os = "android"))]
pub fn done() {}

/// Whether nothing lies over the window any more.
#[cfg(not(target_os = "android"))]
pub fn gone() -> bool {
    true
}

/// A picture of this shape is on its way to the screen.
#[cfg(not(target_os = "android"))]
pub fn drawn(_: bool) {}

#[cfg(target_os = "android")]
pub use android::{done, drawn, gone, size};

#[cfg(target_os = "android")]
mod android {
    use super::{BLUE, MARK};
    use crate::ui::ink;
    use ndk_sys::*;
    use std::{
        ffi::{CStr, c_char, c_void},
        ptr::{null, null_mut},
        sync::{
            Condvar, Mutex, MutexGuard, OnceLock, PoisonError,
            atomic::{AtomicU8, AtomicU64, Ordering},
        },
        thread::JoinHandle,
        time::Duration,
    };

    // Only known to the bindings from Android 10 on.
    type ASurfaceControl = c_void;
    type ASurfaceTransaction = c_void;

    type OnWindow = unsafe extern "C" fn(*mut ANativeActivity, *mut ANativeWindow);
    static CREATED: OnceLock<OnWindow> = OnceLock::new();
    static RESIZED: OnceLock<OnWindow> = OnceLock::new();
    static REDRAW: OnceLock<OnWindow> = OnceLock::new();

    #[derive(Default)]
    struct State {
        mark: Option<JoinHandle<(usize, Vec<u8>)>>,
        /// Kept for a window that gets another shape before the game draws.
        drawn: Option<(usize, Vec<u8>)>,
        cover: Option<Cover>,
        done: bool,
        /// Whether the last picture of the game was wide.
        wide: Option<bool>,
    }

    static STATE: (Mutex<State>, Condvar) =
        (Mutex::new(State { mark: None, drawn: None, cover: None, done: false, wide: None }), Condvar::new());

    fn state() -> MutexGuard<'static, State> {
        STATE.0.lock().unwrap_or_else(PoisonError::into_inner)
    }

    pub fn done() {
        let mut s = state();
        s.done = true;
        (s.cover, s.drawn) = (None, None);
        STATE.1.notify_all();
    }

    pub fn gone() -> bool {
        state().done
    }

    pub fn drawn(wide: bool) {
        static LAST: AtomicU8 = AtomicU8::new(0);
        if LAST.swap(1 + wide as u8, Ordering::Relaxed) != 1 + wide as u8 {
            state().wide = Some(wide);
            STATE.1.notify_all();
        }
    }

    /// Right after an update the program is only on the disk, and would come from there bit by bit.
    fn fetch() {
        unsafe extern "C" fn each(info: *mut libc::dl_phdr_info, _: usize, _: *mut c_void) -> i32 {
            let own = fetch as fn() as usize;
            // SAFETY: the system describes the parts of a library that stays loaded.
            unsafe {
                let info = &*info;
                let parts = std::slice::from_raw_parts(info.dlpi_phdr, info.dlpi_phnum as usize);
                let parts = parts.iter().filter(|p| p.p_type == libc::PT_LOAD);
                let parts = parts.map(|p| ((info.dlpi_addr + p.p_vaddr) as usize, p.p_filesz as usize));
                if !parts.clone().any(|(at, size)| (at..at + size).contains(&own)) {
                    return 0;
                }
                let page = libc::sysconf(libc::_SC_PAGESIZE) as usize;
                for (at, size) in parts {
                    let from = at / page * page;
                    libc::madvise(from as *mut c_void, at + size - from, libc::MADV_WILLNEED);
                }
            }
            1
        }
        // SAFETY: `each` keeps to what it is handed.
        unsafe { libc::dl_iterate_phdr(Some(each), null_mut()) };
    }

    unsafe extern "C" {
        fn ANativeActivity_onCreate(activity: *mut ANativeActivity, state: *const c_void, size: usize);
    }

    /// The manifest names this function. It starts the game as usual, and hears of the window first.
    ///
    /// # Safety
    /// Only for Android, which hands over an activity that is alive.
    #[unsafe(no_mangle)]
    unsafe extern "C" fn fairwhirl_begin(activity: *mut ANativeActivity, saved: *const c_void, size: usize) {
        // SAFETY: the arguments go on as they came, and the callbacks belong to the activity.
        unsafe {
            _ = std::thread::Builder::new().spawn(fetch);
            let config = AConfiguration_new();
            AConfiguration_fromAssetManager(config, (*activity).assetManager);
            let side = (MARK * AConfiguration_getDensity(config) as f32 / 160.0).round() as usize;
            let tablet = AConfiguration_getSmallestScreenWidthDp(config) >= 600;
            AConfiguration_delete(config);
            // Before there is a window, so that nothing turns while the game starts.
            let saves = CStr::from_ptr((*activity).internalDataPath).to_string_lossy();
            crate::turn::android::first((*activity).vm.cast(), (*activity).clazz.cast(), saves.as_ref(), tablet);
            state().mark = std::thread::Builder::new().spawn(move || (side, ink::emblem(side).bytes())).ok();

            ANativeActivity_onCreate(activity, saved, size);
            let calls = &mut *(*activity).callbacks;
            for (call, own, usual) in [
                (&mut calls.onNativeWindowCreated, created as OnWindow, &CREATED),
                (&mut calls.onNativeWindowResized, resized, &RESIZED),
                (&mut calls.onNativeWindowRedrawNeeded, redraw, &REDRAW),
            ] {
                if let Some(before) = call.replace(own) {
                    _ = usual.set(before);
                }
            }
        }
    }

    unsafe extern "C" fn created(activity: *mut ANativeActivity, window: *mut ANativeWindow) {
        lay(window);
        if let Some(usual) = CREATED.get() {
            // SAFETY: the arguments go on as they came.
            unsafe { usual(activity, window) };
        }
    }

    static SIZE: AtomicU64 = AtomicU64::new(0);

    /// How large the window is, from the system itself. The window library says so only some pictures later.
    pub fn size() -> Option<bevy::math::UVec2> {
        let s = SIZE.load(Ordering::Relaxed);
        (s > 0).then(|| bevy::math::UVec2::new((s >> 32) as u32, s as u32))
    }

    /// Lays the picture over the window, in its shape of now.
    fn lay(window: *mut ANativeWindow) {
        // SAFETY: the window is alive while Android tells about it.
        let (w, h) = unsafe { (ANativeWindow_getWidth(window), ANativeWindow_getHeight(window)) };
        if w > 0 && h > 0 {
            SIZE.store((w as u64) << 32 | h as u64, Ordering::Relaxed);
        }
        let mut s = state();
        if s.done {
            return;
        }
        if let Some(m) = s.mark.take() {
            s.drawn = m.join().ok();
        }
        // SAFETY: the window is alive while Android tells about it.
        let new = s.drawn.as_ref().and_then(|(side, px)| unsafe { Cover::new(window, *side, px) });
        // The old one goes when the new one is there.
        s.cover = new;
    }

    unsafe extern "C" fn resized(activity: *mut ANativeActivity, window: *mut ANativeWindow) {
        lay(window);
        if let Some(usual) = RESIZED.get() {
            // SAFETY: the arguments go on as they came.
            unsafe { usual(activity, window) };
        }
    }

    /// Android takes its own picture away when this returns. Without a cover it had better wait,
    /// but after five seconds Android would say that the game does not answer.
    unsafe extern "C" fn redraw(activity: *mut ANativeActivity, window: *mut ANativeWindow) {
        if let Some(usual) = REDRAW.get() {
            // SAFETY: the arguments go on as they came.
            unsafe { usual(activity, window) };
        }
        let wait = |s: &mut State| !s.done && s.cover.is_none();
        drop(STATE.1.wait_timeout_while(state(), Duration::from_millis(3500), wait));
        // While the screen turns, Android holds the picture from before until this returns, and then fades. Too early,
        // it would fade to the old picture squeezed into the new shape.
        // SAFETY: the window is alive during this call.
        let wide = unsafe { ANativeWindow_getWidth(window) > ANativeWindow_getHeight(window) };
        let wait = |s: &mut State| s.done && s.wide.is_some_and(|w| w != wide);
        drop(STATE.1.wait_timeout_while(state(), Duration::from_millis(1500), wait));
    }

    /// Functions of Android 10 and newer, looked up because the game also runs on Android 9.
    #[derive(Clone, Copy)]
    struct Calls {
        create: unsafe extern "C" fn(*mut ANativeWindow, *const c_char) -> *mut ASurfaceControl,
        release: unsafe extern "C" fn(*mut ASurfaceControl),
        begin: unsafe extern "C" fn() -> *mut ASurfaceTransaction,
        end: unsafe extern "C" fn(*mut ASurfaceTransaction),
        apply: unsafe extern "C" fn(*mut ASurfaceTransaction),
        parent: unsafe extern "C" fn(*mut ASurfaceTransaction, *mut ASurfaceControl, *mut ASurfaceControl),
        order: unsafe extern "C" fn(*mut ASurfaceTransaction, *mut ASurfaceControl, i32),
        buffer: unsafe extern "C" fn(*mut ASurfaceTransaction, *mut ASurfaceControl, *mut AHardwareBuffer, i32),
    }

    impl Calls {
        fn find() -> Option<Self> {
            // SAFETY: the names belong to these types, see `android/surface_control.h`.
            unsafe {
                let lib = libc::dlopen(c"libandroid.so".as_ptr(), libc::RTLD_NOW);
                if lib.is_null() {
                    return None;
                }
                let get = |name: &CStr| Some(libc::dlsym(lib, name.as_ptr())).filter(|p| !p.is_null());
                Some(Self {
                    create: std::mem::transmute(get(c"ASurfaceControl_createFromWindow")?),
                    release: std::mem::transmute(get(c"ASurfaceControl_release")?),
                    begin: std::mem::transmute(get(c"ASurfaceTransaction_create")?),
                    end: std::mem::transmute(get(c"ASurfaceTransaction_delete")?),
                    apply: std::mem::transmute(get(c"ASurfaceTransaction_apply")?),
                    parent: std::mem::transmute(get(c"ASurfaceTransaction_reparent")?),
                    order: std::mem::transmute(get(c"ASurfaceTransaction_setZOrder")?),
                    buffer: std::mem::transmute(get(c"ASurfaceTransaction_setBuffer")?),
                })
            }
        }
    }

    /// The picture over the window. It goes when this is dropped.
    struct Cover {
        calls: Calls,
        surface: *mut ASurfaceControl,
    }

    // SAFETY: Android allows these calls from any thread.
    unsafe impl Send for Cover {}

    impl Cover {
        /// # Safety
        /// The window has to be alive.
        unsafe fn new(window: *mut ANativeWindow, side: usize, mark: &[u8]) -> Option<Self> {
            let calls = Calls::find()?;
            // SAFETY: all that is made here is alive until it is given back, and `paint` keeps to
            // the size that was asked for.
            unsafe {
                let (w, h) = (ANativeWindow_getWidth(window), ANativeWindow_getHeight(window));
                let usage = AHardwareBuffer_UsageFlags::AHARDWAREBUFFER_USAGE_CPU_WRITE_RARELY.0
                    | AHardwareBuffer_UsageFlags::AHARDWAREBUFFER_USAGE_GPU_SAMPLED_IMAGE.0
                    | AHardwareBuffer_UsageFlags::AHARDWAREBUFFER_USAGE_COMPOSER_OVERLAY.0;
                let mut desc = AHardwareBuffer_Desc {
                    width: w.try_into().ok()?,
                    height: h.try_into().ok()?,
                    layers: 1,
                    format: AHardwareBuffer_Format::AHARDWAREBUFFER_FORMAT_R8G8B8A8_UNORM.0,
                    usage: usage as u64,
                    stride: 0,
                    rfu0: 0,
                    rfu1: 0,
                };
                let mut buffer = null_mut();
                if AHardwareBuffer_allocate(&desc, &mut buffer) != 0 {
                    return None;
                }
                AHardwareBuffer_describe(buffer, &mut desc);
                let mut to = null_mut();
                let write = AHardwareBuffer_UsageFlags::AHARDWAREBUFFER_USAGE_CPU_WRITE_RARELY.0 as u64;
                let mut cover = None;
                if AHardwareBuffer_lock(buffer, write, -1, null(), &mut to) == 0 {
                    let (w, h, stride) = (desc.width as usize, desc.height as usize, desc.stride as usize);
                    paint(std::slice::from_raw_parts_mut(to.cast(), stride * h * 4), [w, h, stride], side, mark);
                    AHardwareBuffer_unlock(buffer, null_mut());
                    let surface = (calls.create)(window, c"start".as_ptr());
                    if !surface.is_null() {
                        let t = (calls.begin)();
                        (calls.order)(t, surface, 1);
                        (calls.buffer)(t, surface, buffer, -1);
                        (calls.apply)(t);
                        (calls.end)(t);
                        cover = Some(Self { calls, surface });
                    }
                }
                AHardwareBuffer_release(buffer);
                cover
            }
        }
    }

    impl Drop for Cover {
        fn drop(&mut self) {
            // SAFETY: the surface is alive until it is given back here.
            unsafe {
                let t = (self.calls.begin)();
                (self.calls.parent)(t, self.surface, null_mut());
                (self.calls.apply)(t);
                (self.calls.end)(t);
                (self.calls.release)(self.surface);
            }
        }
    }

    fn paint(to: &mut [u8], [w, h, stride]: [usize; 3], side: usize, mark: &[u8]) {
        let blue = [(BLUE >> 16) as u8, (BLUE >> 8) as u8, BLUE as u8];
        for p in to.chunks_exact_mut(4) {
            p.copy_from_slice(&[blue[0], blue[1], blue[2], 255]);
        }
        if side > w.min(h) {
            return;
        }
        let (x, y) = ((w - side) / 2, (h - side) / 2);
        for (i, from) in mark.chunks_exact(side * 4).enumerate() {
            let row = &mut to[((y + i) * stride + x) * 4..][..side * 4];
            for (p, m) in row.chunks_exact_mut(4).zip(from.chunks_exact(4)) {
                let a = m[3] as u32;
                for c in 0..3 {
                    p[c] = ((m[c] as u32 * a + p[c] as u32 * (255 - a) + 127) / 255) as u8;
                }
            }
        }
    }
}
