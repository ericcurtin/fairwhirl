// SPDX-License-Identifier: Apache-2.0
#![cfg_attr(windows, windows_subsystem = "windows")]

/// Android starts here, with this program built as a library.
#[cfg(target_os = "android")]
#[unsafe(no_mangle)]
fn android_main(android: bevy::android::android_activity::AndroidApp) {
    fairwhirl::on_android(android);
}

fn main() -> bevy::app::AppExit {
    fairwhirl::run(fairwhirl::Desktop)
}
