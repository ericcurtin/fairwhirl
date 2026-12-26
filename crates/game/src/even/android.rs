// SPDX-License-Identifier: Apache-2.0
//! Tells the screen of an Android phone when a picture is meant for it and asks when it was there
//! (VK_GOOGLE_display_timing). Where that is missing, the system is asked to take the pictures of
//! this game at its pace, and tells when it does.

use super::{Due, Even, Ns, Shown};
use ash::{google::display_timing::Device, vk};
use bevy::{
    prelude::*,
    render::{
        MainWorld, Render, RenderApp, RenderSystems,
        renderer::RenderDevice,
        view::window::{ExtractedWindow, SurfaceData},
    },
    window::RawHandleWrapper,
};
use wgpu::{Features, hal::api::Vulkan, rwh::RawWindowHandle};

pub fn build(app: &mut App, even: Even) {
    let Some(r) = app.get_sub_app_mut(RenderApp) else { return };
    r.insert_resource(even)
        .init_resource::<Next>()
        .add_systems(ExtractSchedule, take)
        .add_systems(Render, hand_over.in_set(RenderSystems::PrepareBindGroups));
}

/// The picture that is being drawn.
#[derive(Resource, Default)]
struct Next(Due);

pub fn now() -> Ns {
    let mut t = libc::timespec { tv_sec: 0, tv_nsec: 0 };
    // SAFETY: only writes to `t`.
    unsafe { libc::clock_gettime(libc::CLOCK_MONOTONIC, &mut t) };
    t.tv_sec as Ns * 1_000_000_000 + t.tv_nsec as Ns
}

/// The game stands still while this runs, so it is the plan of the frame it has just finished.
fn take(_: Res<MainWorld>, even: Res<Even>, mut next: ResMut<Next>) {
    if let Ok(p) = even.0.lock() {
        next.0 = p.last;
    }
}

enum Ask {
    New,
    Screen(Device),
    /// The pace that was asked for.
    System(f32),
}

struct Talk {
    ask: Ask,
    chain: vk::SwapchainKHR,
    count: u32,
    told: bool,
}

impl Default for Talk {
    fn default() -> Self {
        Talk { ask: Ask::New, chain: vk::SwapchainKHR::null(), count: 0, told: false }
    }
}

fn hand_over(
    next: Res<Next>,
    even: Res<Even>,
    device: Res<RenderDevice>,
    windows: Query<(&ExtractedWindow, &SurfaceData, &RawHandleWrapper)>,
    mut talk: Local<Talk>,
) {
    let Ok((window, data, handle)) = windows.single() else { return };
    if window.swap_chain_texture.is_none() {
        return;
    }
    if matches!(talk.ask, Ask::New) {
        talk.ask = ask(&device, &even);
    }
    if let Ask::System(asked) = &mut talk.ask {
        let most = even.0.lock().map_or(0.0, |p| p.most);
        if let RawWindowHandle::AndroidNdk(w) = handle.get_window_handle()
            && most > 0.0
            && std::mem::replace(asked, most) != most
        {
            pace::ask(w.a_native_window.as_ptr(), most);
        }
        return;
    }
    let Ask::Screen(screen) = &talk.ask else { return };
    let screen = screen.clone();
    // SAFETY: nothing of the surface is destroyed or kept.
    let Some(surface) = (unsafe { data.surface().as_hal::<Vulkan>() }) else { return };
    let Some(chain) = surface.raw_native_swapchain() else { return };
    let new = std::mem::replace(&mut talk.chain, chain) != chain;
    talk.count = if new { 0 } else { talk.count.wrapping_add(1) };
    talk.told &= !new;
    let Ok(mut plan) = even.0.lock() else { return };
    // The system may change the beat at any time.
    if talk.count % 30 == 0 {
        // SAFETY: the swapchain is the present one, a picture of it is being drawn.
        match unsafe { screen.get_refresh_cycle_duration(chain) } {
            Ok(b) => {
                let beat = b.refresh_duration as Ns;
                if plan.beat() != Some(beat) {
                    info!("the screen has a beat of {:.2} ms and holds pictures until their time", beat as f32 / 1e6);
                }
                plan.hear(beat, None);
            }
            Err(e) => warn!("the screen does not tell its beat: {e}"),
        }
    }
    // SAFETY: as above.
    for p in unsafe { screen.get_past_presentation_timing(chain) }.unwrap_or_default() {
        if p.actual_present_time > 0 {
            plan.learn(now(), Shown { id: p.present_id, at: p.actual_present_time as Ns, early: p.present_margin as Ns });
        }
    }
    // Android keeps the last time it was given, so there is always one after the first.
    let wish = plan.wish(next.0).or(talk.told.then(now)).unwrap_or(0);
    talk.told |= wish > 0;
    surface.set_next_present_time(vk::PresentTimeGOOGLE { present_id: next.0.id, desired_present_time: wish as u64 });
}

fn ask(device: &RenderDevice, even: &Even) -> Ask {
    if device.features().contains(Features::VULKAN_GOOGLE_DISPLAY_TIMING) {
        // SAFETY: only makes a table of functions, and the feature says that they are there.
        if let Some(d) = unsafe { device.wgpu_device().as_hal::<Vulkan>() } {
            return Ask::Screen(Device::new(d.shared_instance().raw_instance(), d.raw_device()));
        }
    }
    info!("the screen does not hold pictures until their time, so the system is asked to");
    let even = even.clone();
    if let Err(e) = std::thread::Builder::new().name("beat".into()).spawn(move || pace::listen(even)) {
        warn!("no thread for the beat of the screen: {e}");
    }
    Ask::System(0.0)
}

/// The pace from the choreographer of the system.
mod pace {
    use super::{Even, Ns};
    use bevy::log::{info, warn};
    use std::{
        ffi::{c_int, c_long, c_void},
        time::Duration,
    };

    #[repr(C)]
    struct Choreographer([u8; 0]);

    #[link(name = "android")]
    unsafe extern "C" {
        fn ALooper_prepare(opts: c_int) -> *mut c_void;
        fn ALooper_pollOnce(ms: c_int, fd: *mut c_int, events: *mut c_int, data: *mut *mut c_void) -> c_int;
        fn AChoreographer_getInstance() -> *mut Choreographer;
        fn AChoreographer_postFrameCallback(
            c: *mut Choreographer,
            callback: unsafe extern "C" fn(c_long, *mut c_void),
            data: *mut c_void,
        );
    }

    /// Since Android 11, so it is looked up.
    pub fn ask(window: *mut c_void, most: f32) {
        type Set = unsafe extern "C" fn(*mut c_void, f32, i8) -> i32;
        // SAFETY: the name belongs to a function of this kind, and the window has a surface.
        let done = unsafe {
            let f = libc::dlsym(libc::RTLD_DEFAULT, c"ANativeWindow_setFrameRate".as_ptr());
            (!f.is_null()).then(|| std::mem::transmute::<*mut c_void, Set>(f)(window, most, 0))
        };
        info!("asked for {most} pictures a second: {done:?}");
    }

    unsafe extern "C" fn note(at: c_long, data: *mut c_void) {
        // SAFETY: `listen` hands over a list of its own and waits on this same thread.
        unsafe { (*data.cast::<Vec<Ns>>()).push(at as Ns) };
    }

    /// Four beats in a row, twice a second. The shortest step is the length of one.
    pub fn listen(even: Even) {
        let (mut times, mut followed): (Vec<Ns>, _) = (vec![], None);
        // SAFETY: the looper and the choreographer belong to this thread, which never ends, and the
        // list lives as long.
        let c = unsafe {
            ALooper_prepare(0);
            AChoreographer_getInstance()
        };
        if c.is_null() {
            warn!("the system does not tell the beat of the screen");
            return;
        }
        loop {
            times.clear();
            for n in 1..=4 {
                let data = (&raw mut times).cast();
                // SAFETY: as above.
                unsafe {
                    AChoreographer_postFrameCallback(c, note, data);
                    while times.len() < n {
                        ALooper_pollOnce(100, std::ptr::null_mut(), std::ptr::null_mut(), std::ptr::null_mut());
                    }
                }
            }
            let beat = times.windows(2).map(|w| w[1] - w[0]).min().unwrap_or(0);
            if let Ok(mut p) = even.0.lock() {
                let follows = p.follows(beat);
                if followed.replace(follows) != Some(follows) {
                    info!("the system has a beat of {:.2} ms, follows: {follows}", beat as f32 / 1e6);
                }
                if follows {
                    p.hear(beat, times.last().copied());
                }
            }
            std::thread::sleep(Duration::from_millis(500));
        }
    }
}
