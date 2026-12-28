// SPDX-License-Identifier: Apache-2.0
//! The way to `packaging/android/Update.java`, which talks to the installer of the system. Java
//! tells what the system refuses. Anything else that goes wrong here is a fault of ours: then the
//! updater is off until the next start, and the game goes on.

use super::fail;
use bevy::android::ANDROID_APP;
use fairwhirl_update::{Fault, Result};
use jni::{
    Env, JValue, JavaVM, jni_sig, jni_str,
    objects::{JByteArray, JClass, JObject, JString},
    refs::Global,
    strings::JNIStr,
};
use std::{io, path::PathBuf};

/// Calls into Java with our class and the activity.
fn java<T>(f: impl FnOnce(&mut Env, &JClass, &JObject) -> jni::errors::Result<T>) -> Option<T> {
    if super::failed() {
        return None;
    }
    let app = ANDROID_APP.get()?;
    // SAFETY: the machine this app runs in.
    let vm = unsafe { JavaVM::from_raw(app.vm_as_ptr().cast()) };
    let raw = app.activity_as_ptr() as jni::sys::jobject;
    let done = vm.attach_current_thread(|env| -> jni::errors::Result<T> {
        // SAFETY: a global reference that lives as long as `app`.
        let activity = unsafe { env.as_cast_raw::<Global<JObject>>(&raw)? };
        let activity: &JObject = activity.as_ref();
        let inner = || {
            // A thread of ours only knows the classes of the system by itself.
            let sig = jni_sig!("()Ljava/lang/ClassLoader;");
            let loader = env.call_method(activity, jni_str!("getClassLoader"), sig, &[])?.l()?;
            let name = env.new_string("io.github.ericcurtin.fairwhirl.Update")?;
            let sig = jni_sig!("(Ljava/lang/String;)Ljava/lang/Class;");
            let class = env.call_method(&loader, jni_str!("loadClass"), sig, &[JValue::Object(&name)])?.l()?;
            let class = env.cast_local::<JClass>(class)?;
            f(env, &class, activity)
        };
        let done = inner();
        if done.is_err() && env.exception_check() {
            // Into the log of the system, with the lines of Java.
            env.exception_describe();
            env.exception_clear();
        }
        done
    });
    done.map_err(|e| fail(&e.to_string())).ok()
}

/// The package that runs.
pub fn package() -> Option<PathBuf> {
    let path = java(|env, _, me| {
        let p = env.call_method(me, jni_str!("getPackageCodePath"), jni_sig!("()Ljava/lang/String;"), &[])?.l()?;
        env.cast_local::<JString>(p)?.try_to_string(env)
    });
    path.map(PathBuf::from)
}

/// A question to Java that is answered with yes or no.
fn yes(name: &JNIStr, session: Option<i32>) -> Option<bool> {
    java(|env, class, me| {
        let me = JValue::Object(me);
        match session {
            Some(n) => env.call_static_method(class, name, jni_sig!("(Landroid/content/Context;I)Z"), &[me, n.into()])?.z(),
            None => env.call_static_method(class, name, jni_sig!("(Landroid/content/Context;)Z"), &[me])?.z(),
        }
    })
}

/// Whether the network costs money, or there is none.
pub fn metered() -> bool {
    yes(jni_str!("metered"), None).unwrap_or(true)
}

/// Whether the system changes over without a question.
pub fn allowed() -> bool {
    yes(jni_str!("allowed"), None) == Some(true)
}

/// Shows the question of the system, if it has one.
pub fn ask() -> bool {
    yes(jni_str!("ask"), None) == Some(true)
}

/// Whether the system still has what it was given.
pub fn there(session: i32) -> bool {
    yes(jni_str!("there"), Some(session)) == Some(true)
}

/// Lets the system change over, which ends the game.
pub fn install(session: i32) -> bool {
    yes(jni_str!("install"), Some(session)) == Some(true)
}

/// What became of it, see `Update.java`.
pub fn said() -> String {
    java(|env, class, _| {
        let s = env.call_static_method(class, jni_str!("said"), jni_sig!("()Ljava/lang/String;"), &[])?.l()?;
        env.cast_local::<JString>(s)?.try_to_string(env)
    })
    .unwrap_or_else(|| "it does not answer".into())
}

fn refused() -> io::Error {
    let why = said();
    let full = why.contains("ENOSPC") || why.contains("space");
    io::Error::new(if full { io::ErrorKind::StorageFull } else { io::ErrorKind::Other }, why)
}

/// Takes a new package, byte by byte.
pub struct Out {
    pub session: i32,
}

pub fn open(size: u64) -> Result<Out> {
    let sig = jni_sig!("(Landroid/content/Context;J)I");
    let n = java(|env, class, me| {
        env.call_static_method(class, jni_str!("open"), sig, &[JValue::Object(me), (size as i64).into()])?.i()
    });
    let n = n.unwrap_or(-1);
    if n < 0 {
        let e = refused();
        return Err(if e.kind() == io::ErrorKind::StorageFull { Fault::Room(size) } else { Fault::Disk(e) });
    }
    Ok(Out { session: n })
}

impl io::Write for Out {
    fn write(&mut self, b: &[u8]) -> io::Result<usize> {
        let done = java(|env, class, _| {
            let bytes: JByteArray = env.byte_array_from_slice(b)?;
            env.call_static_method(class, jni_str!("write"), jni_sig!("([B)Z"), &[JValue::Object(&bytes)])?.z()
        });
        if done == Some(true) { Ok(b.len()) } else { Err(refused()) }
    }
    fn flush(&mut self) -> io::Result<()> {
        Ok(())
    }
}

impl Out {
    /// All is written.
    pub fn close(self) -> io::Result<()> {
        let done = java(|env, class, _| env.call_static_method(class, jni_str!("close"), jni_sig!("()Z"), &[])?.z());
        if done == Some(true) { Ok(()) } else { Err(refused()) }
    }
}
