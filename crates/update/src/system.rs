// SPDX-License-Identifier: Apache-2.0
//! What each system does in its own way.

use std::path::Path;

/// Everything else goes before the thread that calls this.
pub fn humble() {
    #[cfg(any(target_os = "linux", target_os = "android"))]
    // SAFETY: changes nothing but how this thread is scheduled.
    unsafe {
        libc::setpriority(libc::PRIO_PROCESS, libc::gettid() as libc::id_t, 19);
    }
    #[cfg(target_vendor = "apple")]
    // SAFETY: as above.
    unsafe {
        libc::pthread_set_qos_class_self_np(libc::qos_class_t::QOS_CLASS_BACKGROUND, 0);
    }
    #[cfg(windows)]
    // SAFETY: as above.
    unsafe {
        use windows_sys::Win32::System::Threading::{GetCurrentThread, SetThreadPriority, THREAD_MODE_BACKGROUND_BEGIN};
        SetThreadPriority(GetCurrentThread(), THREAD_MODE_BACKGROUND_BEGIN);
    }
}

/// Bytes free for the player on the disk of this folder.
#[cfg(unix)]
pub fn room(dir: &Path) -> Option<u64> {
    use std::os::unix::ffi::OsStrExt;
    let dir = std::ffi::CString::new(dir.as_os_str().as_bytes()).ok()?;
    let mut s = std::mem::MaybeUninit::<libc::statvfs>::uninit();
    // SAFETY: the path ends with a zero, and `s` is only read when the call has filled it.
    let s = unsafe { if libc::statvfs(dir.as_ptr(), s.as_mut_ptr()) != 0 { return None } else { s.assume_init() } };
    #[allow(clippy::unnecessary_cast)]
    Some(s.f_bavail as u64 * s.f_frsize as u64)
}

#[cfg(windows)]
pub fn room(dir: &Path) -> Option<u64> {
    let (dir, mut free) = (wide(dir.as_os_str()), 0);
    let none = std::ptr::null_mut();
    // SAFETY: the path ends with a zero and lives until it returns.
    let ok = unsafe { windows_sys::Win32::Storage::FileSystem::GetDiskFreeSpaceExW(dir.as_ptr(), &mut free, none, none) };
    (ok != 0).then_some(free)
}

#[cfg(windows)]
fn wide(s: impl AsRef<std::ffi::OsStr>) -> Vec<u16> {
    std::os::windows::ffi::OsStrExt::encode_wide(s.as_ref()).chain([0]).collect()
}

/// The program that is started next may open its window in front.
pub fn step_aside() {
    #[cfg(windows)]
    // SAFETY: only gives away a right.
    unsafe {
        use windows_sys::Win32::UI::WindowsAndMessaging::{ASFW_ANY, AllowSetForegroundWindow};
        AllowSetForegroundWindow(ASFW_ANY);
    }
}

/// The number that Windows shows under "Installed apps". The rest of the entry is the installer's.
#[cfg(windows)]
pub fn tell(program: &Path, version: crate::Version) {
    use windows_sys::Win32::System::Registry::{HKEY_CURRENT_USER, REG_SZ, RRF_RT_REG_SZ, RegGetValueW, RegSetKeyValueW};
    // The AppId in packaging/windows.iss.
    let key = wide(r"Software\Microsoft\Windows\CurrentVersion\Uninstall\{6F0B8C0E-3B0B-4B7E-9C55-FA1C3A2D9E17}_is1");
    let (mut at, mut size) = ([0_u16; 1024], 2048_u32);
    let name = wide("InstallLocation");
    // SAFETY: the texts end with a zero, and the size of the place for the answer is told in bytes.
    let found = unsafe {
        let (out, none) = (at.as_mut_ptr().cast(), std::ptr::null_mut());
        RegGetValueW(HKEY_CURRENT_USER, key.as_ptr(), name.as_ptr(), RRF_RT_REG_SZ, none, out, &mut size)
    };
    let at = String::from_utf16_lossy(&at[..(size as usize / 2).saturating_sub(1).min(1024)]);
    let same = |a: &Path, b: &Path| a.canonicalize().ok().zip(b.canonicalize().ok()).is_some_and(|(a, b)| a == b);
    // Another copy may be the installed one.
    if found != 0 || !program.parent().is_some_and(|p| same(p, Path::new(&at))) {
        return;
    }
    for (name, text) in [("DisplayVersion", version.to_string()), ("DisplayName", format!("Fairwhirl {version}"))] {
        let (name, text) = (wide(name), wide(text));
        // SAFETY: as above.
        unsafe {
            RegSetKeyValueW(HKEY_CURRENT_USER, key.as_ptr(), name.as_ptr(), REG_SZ, text.as_ptr().cast(), text.len() as u32 * 2);
        }
    }
}
#[cfg(not(windows))]
pub fn tell(_: &Path, _: crate::Version) {}
