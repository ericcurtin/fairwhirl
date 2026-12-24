// SPDX-License-Identifier: Apache-2.0
//! Where the player's progress lives, and when it is written.

use crate::app::{Book, Profile, Toast, ToastKind};
use bevy::{app::AppExit, prelude::*};
use fairwhirl_core::save::{self, Loaded};
use std::path::PathBuf;

/// `None` in demos: nothing is read or written.
#[derive(Resource)]
pub struct SaveFile(pub Option<PathBuf>);

pub fn file() -> Option<PathBuf> {
    let var = |k: &str| std::env::var_os(k).filter(|v| !v.is_empty()).map(PathBuf::from);
    let dir = if let Some(d) = var("FAIRWHIRL_DATA") {
        d
    } else if cfg!(target_os = "windows") {
        var("APPDATA")?.join("Fairwhirl")
    } else if cfg!(target_os = "macos") {
        var("HOME")?.join("Library/Application Support/Fairwhirl")
    } else if cfg!(target_os = "ios") {
        var("HOME")?.join("Documents")
    } else if cfg!(target_os = "android") {
        android()?
    } else {
        var("XDG_DATA_HOME").or_else(|| Some(var("HOME")?.join(".local/share")))?.join("fairwhirl")
    };
    Some(dir.join("save.json"))
}

#[cfg(target_os = "android")]
fn android() -> Option<PathBuf> {
    bevy::android::ANDROID_APP.get()?.internal_data_path()
}
#[cfg(not(target_os = "android"))]
fn android() -> Option<PathBuf> {
    None
}

pub struct StorePlugin {
    pub keep: bool,
}

impl Plugin for StorePlugin {
    fn build(&self, app: &mut App) {
        let path = if self.keep { file() } else { None };
        let mut note = None;
        let mut profile: Profile = match path.as_ref().map(|p| save::load(p)) {
            Some(Loaded::Good(p)) => p,
            Some(Loaded::Restored(p)) => {
                note = Some("Your save was damaged. The last good copy is in use.");
                p
            }
            Some(Loaded::Damaged) => {
                note = Some("Your save could not be read. It was kept beside the new one.");
                Profile::default()
            }
            Some(Loaded::Newer(_)) => {
                note = Some("Your save is from a newer version. Nothing will be saved.");
                Profile::default()
            }
            _ => Profile::default(),
        };
        let path = if note.is_some_and(|n| n.contains("newer")) { None } else { path };
        let book = Book {
            courses: fairwhirl_content::courses(),
            golfers: fairwhirl_content::golfers(),
            awards: fairwhirl_content::awards::achievements(),
        };
        if !book.golfers.iter().any(|g| g.id == profile.golfer) {
            profile.golfer = book.golfers[0].id.clone();
        }
        profile.progress.roll_over(crate::app::today());
        app.insert_resource(book).insert_resource(profile).insert_resource(SaveFile(path)).add_systems(Last, keep);
        if let Some(text) = note {
            app.add_systems(Startup, move |mut t: MessageWriter<Toast>| {
                t.write(Toast { kind: ToastKind::Note, title: "Save".into(), text: text.into() });
            });
        }
    }
}

/// Writes soon after a change, and always on the way out.
fn keep(
    profile: Res<Profile>,
    file: Res<SaveFile>,
    time: Res<Time<Real>>,
    mut exit: MessageReader<AppExit>,
    mut due: Local<Option<f32>>,
    mut last: Local<Option<Profile>>,
) {
    let Some(path) = &file.0 else { return };
    if profile.is_changed() && due.is_none() {
        *due = Some(1.5);
    }
    let leaving = exit.read().next().is_some();
    if let Some(t) = due.as_mut() {
        *t -= time.delta_secs();
        if *t > 0.0 && !leaving {
            return;
        }
        *due = None;
        if last.as_ref() != Some(&*profile) {
            match save::store(path, &*profile) {
                Ok(()) => *last = Some(profile.clone()),
                Err(e) => error!("could not save: {e}"),
            }
        }
    }
}
