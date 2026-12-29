// SPDX-License-Identifier: Apache-2.0
//! Builds the Android package with the SDK's own tools, without Gradle.

use crate::{
    ID, Result,
    assets::shipped,
    icon::{Picture, Style},
    ink, phone, splash,
    util::{self, cargo, files, read, root, run, write},
};
use std::{
    env, fs,
    path::{Path, PathBuf},
    process::Command,
};
use zip::{CompressionMethod, ZipArchive, ZipWriter, write::SimpleFileOptions};

fn stored() -> SimpleFileOptions {
    SimpleFileOptions::default().compression_method(CompressionMethod::Stored)
}

/// Android 9. Older phones rarely have a usable Vulkan driver.
const MIN_SDK: u32 = 28;
const TARGET_SDK: u32 = 35;
const TARGET: &str = "aarch64-linux-android";

struct Kit {
    tools: PathBuf,
    jar: PathBuf,
    clang: PathBuf,
    ar: PathBuf,
}

/// The newest folder in a folder, by version number.
fn newest(dir: &Path) -> Result<PathBuf> {
    let key = |p: &PathBuf| -> Vec<u32> {
        let n = p.file_name().unwrap_or_default().to_string_lossy().into_owned();
        n.split(|c: char| !c.is_ascii_digit()).filter_map(|n| n.parse().ok()).collect()
    };
    let read = fs::read_dir(dir).map_err(|e| format!("{}: {e}", dir.display()))?;
    read.flatten().map(|e| e.path()).max_by_key(key).ok_or(format!("{} is empty", dir.display()).into())
}

impl Kit {
    fn find() -> Result<Self> {
        let var = |k: &str| env::var_os(k).filter(|v| !v.is_empty()).map(PathBuf::from);
        let sdk = var("ANDROID_HOME").or_else(|| var("ANDROID_SDK_ROOT")).ok_or("set ANDROID_HOME to the Android SDK")?;
        let ndk = var("ANDROID_NDK_HOME").map_or_else(|| newest(&sdk.join("ndk")), Ok)?;
        let bin = newest(&ndk.join("toolchains/llvm/prebuilt"))?.join("bin");
        let cmd = if cfg!(windows) { ".cmd" } else { "" };
        let jar = sdk.join(format!("platforms/android-{TARGET_SDK}/android.jar"));
        if !jar.exists() {
            return Err(format!("install \"platforms;android-{TARGET_SDK}\" with sdkmanager").into());
        }
        Ok(Self {
            tools: newest(&sdk.join("build-tools"))?,
            jar,
            clang: bin.join(format!("{TARGET}{MIN_SDK}-clang{cmd}")),
            ar: bin.join(if cfg!(windows) { "llvm-ar.exe" } else { "llvm-ar" }),
        })
    }
    fn tool(&self, name: &str) -> Command {
        let script = matches!(name, "apksigner" | "d8") && cfg!(windows);
        Command::new(self.tools.join(if script { format!("{name}.bat") } else { name.to_string() }))
    }
}

fn manifest(version: &str) -> String {
    // What the game asks for comes a moment later: a phone that is held upright would turn its picture and back.
    let held = if util::upright() { "unspecified" } else { "sensorLandscape" };
    format!(
        r#"<?xml version="1.0" encoding="utf-8"?>
<manifest xmlns:android="http://schemas.android.com/apk/res/android" package="{ID}"
    android:versionCode="{}" android:versionName="{version}">
  <uses-sdk android:minSdkVersion="{MIN_SDK}" android:targetSdkVersion="{TARGET_SDK}" />
  <!-- For launch monitors on the local network, and to fetch newer versions. Nothing else is sent. -->
  <uses-permission android:name="android.permission.INTERNET" />
  <uses-permission android:name="android.permission.ACCESS_NETWORK_STATE" />
  <!-- The game installs newer versions of itself, from Android 12 on without a question. -->
  <uses-permission android:name="android.permission.REQUEST_INSTALL_PACKAGES" />
  <uses-permission android:name="android.permission.UPDATE_PACKAGES_WITHOUT_USER_ACTION" />
  <uses-feature android:name="android.hardware.vulkan.version" android:version="0x400003" android:required="true" />
  <uses-feature android:name="android.hardware.touchscreen" android:required="false" />
  <uses-feature android:name="android.hardware.gamepad" android:required="false" />
  <application android:label="Fairwhirl" android:icon="@mipmap/icon" android:theme="@style/Game"
      android:extractNativeLibs="false" android:appCategory="game" android:allowBackup="true">
    <!-- Lets the tools of a developer see where the time goes. -->
    <profileable android:shell="true" />
    <activity android:name="android.app.NativeActivity" android:exported="true" android:launchMode="singleTask"
        android:screenOrientation="{held}" android:resizeableActivity="false"
        android:configChanges="orientation|screenSize|smallestScreenSize|screenLayout|density|keyboard|keyboardHidden|navigation|uiMode|fontScale|layoutDirection|locale|mcc|mnc|touchscreen|colorMode|fontWeightAdjustment">
      <meta-data android:name="android.app.lib_name" android:value="fairwhirl" />
      <!-- Keeps the picture of the system until the game has drawn its own, see splash.rs. -->
      <meta-data android:name="android.app.func_name" android:value="fairwhirl_begin" />
      <intent-filter>
        <action android:name="android.intent.action.MAIN" />
        <category android:name="android.intent.category.LAUNCHER" />
      </intent-filter>
    </activity>
    <receiver android:name=".Update" android:exported="false" />
  </application>
</manifest>
"#,
        code(version)
    )
}

/// 1.2.3 becomes 10020003. Phones only take a higher number than the one they have.
fn code(version: &str) -> u32 {
    let n = |i| version.split(['.', '-']).nth(i).and_then(|p| p.parse::<u32>().ok()).unwrap_or(0);
    (n(0) * 1000 + n(1)) * 10_000 + n(2).max(1)
}

/// What the system shows from the first touch on until the game draws: the blue of the loading
/// picture with the mark in the middle. `more` is only known to newer versions.
fn style(more: &str) -> String {
    format!(
        r##"<?xml version="1.0" encoding="utf-8"?>
<resources>
  <style name="Game" parent="@android:style/Theme.DeviceDefault.NoActionBar.Fullscreen">
    <item name="android:windowBackground">@drawable/start</item>
    <item name="android:windowLayoutInDisplayCutoutMode">shortEdges</item>
    <item name="android:navigationBarColor">@android:color/transparent</item>
{more}  </style>
</resources>
"##
    )
}

/// From Android 12 on the system draws it in its own way, on a square of 288 points.
const SPLASH: &str = r##"    <item name="android:windowSplashScreenBackground">@color/blue</item>
    <item name="android:windowSplashScreenAnimatedIcon">@drawable/mark</item>
    <item name="android:windowSplashScreenIconBackgroundColor">@android:color/transparent</item>
"##;
const SQUARE: f32 = 288.0;

fn colours() -> String {
    let blue = splash::BLUE;
    format!(
        r##"<?xml version="1.0" encoding="utf-8"?>
<resources>
  <color name="back">#0B5C80</color>
  <color name="blue">#{blue:06X}</color>
</resources>
"##
    )
}

fn start() -> String {
    format!(
        r#"<?xml version="1.0" encoding="utf-8"?>
<layer-list xmlns:android="http://schemas.android.com/apk/res/android">
  <item android:drawable="@color/blue" />
  <item android:drawable="@drawable/mark" android:width="{SQUARE}dp" android:height="{SQUARE}dp" android:gravity="center" />
</layer-list>
"#
    )
}

/// The mark as the loading picture has it, with clear space around.
fn mark(dots: f32) -> Result<Vec<u8>> {
    let (size, own) = ((SQUARE * dots) as usize, (splash::MARK * dots) as usize);
    let (c, from) = (ink::emblem(own), (size - own) / 2);
    let mut px = vec![0; size * size * 4];
    for (y, row) in c.bytes().chunks_exact(own * 4).enumerate() {
        px[((from + y) * size + from) * 4..][..own * 4].copy_from_slice(row);
    }
    Picture { size, px }.png()
}

const ICON: &str = r#"<?xml version="1.0" encoding="utf-8"?>
<adaptive-icon xmlns:android="http://schemas.android.com/apk/res/android">
  <background android:drawable="@color/back" />
  <foreground android:drawable="@mipmap/emblem" />
</adaptive-icon>
"#;

fn library(kit: &Kit, profile: &str) -> Result<PathBuf> {
    let up = TARGET.to_uppercase().replace('-', "_");
    let mut c = cargo();
    c.env(format!("CARGO_TARGET_{up}_LINKER"), &kit.clang);
    c.env(format!("CC_{}", TARGET.replace('-', "_")), &kit.clang).env(format!("AR_{}", TARGET.replace('-', "_")), &kit.ar);
    c.args(["build", "--locked", "-p", "fairwhirl", "--example", "fairwhirl", "--features", "android"]);
    if util::upright() {
        c.args(["--features", "upright"]);
    }
    run(c.args(["--target", TARGET, "--profile", profile]))?;
    let dir = util::target_dir()?.join(TARGET).join(if profile == "dev" { "debug" } else { profile });
    Ok(dir.join("examples/libfairwhirl.so"))
}

/// The little that has to be Java, as code for Android.
fn dex(kit: &Kit, work: &Path) -> Result<Vec<u8>> {
    let classes = work.join("classes");
    if classes.exists() {
        fs::remove_dir_all(&classes)?;
    }
    fs::create_dir_all(&classes)?;
    let mut c = Command::new("javac");
    c.args(["-Xlint:-options", "-encoding", "UTF-8", "--release", "8", "-classpath"]).arg(&kit.jar).arg("-d").arg(&classes);
    run(c.arg(root().join("packaging/android/Update.java")))?;
    let mut d = kit.tool("d8");
    d.args(["--release", "--min-api"]).arg(MIN_SDK.to_string()).arg("--lib").arg(&kit.jar).arg("--output").arg(work);
    for f in files(&classes)? {
        d.arg(classes.join(f));
    }
    run(&mut d)?;
    read(&work.join("classes.dex"))
}

/// A key of your own, or one made for tests.
fn key(work: &Path) -> Result<Vec<String>> {
    let var = |k: &str| env::var(k).ok().filter(|v| !v.is_empty());
    let own = var("FAIRWHIRL_KEYSTORE");
    let (store, pass) = match own {
        Some(s) => (PathBuf::from(s), var("FAIRWHIRL_KEYSTORE_PASS").ok_or("set FAIRWHIRL_KEYSTORE_PASS")?),
        None => (work.join("debug.keystore"), "android".to_string()),
    };
    if !store.exists() {
        let mut c = Command::new("keytool");
        c.args(["-genkeypair", "-keyalg", "RSA", "-keysize", "2048", "-validity", "10000", "-alias", "androiddebugkey"]);
        c.args(["-dname", "CN=Android Debug,O=Android,C=US", "-storepass", &pass, "-keypass", &pass, "-keystore"]);
        run(c.arg(&store))?;
    }
    Ok(vec!["--ks".into(), store.to_string_lossy().into_owned(), "--ks-pass".into(), format!("pass:{pass}")])
}

/// `extra` are the text files that go with every package.
pub fn package(profile: &str, assets: Option<&Path>, extra: &[(String, Vec<u8>)], version: &str, out: &Path) -> Result<PathBuf> {
    let kit = Kit::find()?;
    let lib = library(&kit, profile)?;
    let work = out.join("android");
    fs::create_dir_all(&work)?;
    let res = work.join("res");
    if res.exists() {
        fs::remove_dir_all(&res)?;
    }
    write(&work.join("AndroidManifest.xml"), manifest(version))?;
    write(&res.join("values/style.xml"), style(""))?;
    write(&res.join("values-v31/style.xml"), style(SPLASH))?;
    write(&res.join("values/colours.xml"), colours())?;
    write(&res.join("drawable/start.xml"), start())?;
    for (dpi, dots) in [("xhdpi", 2.0), ("xxhdpi", 3.0), ("xxxhdpi", 4.0)] {
        write(&res.join(format!("drawable-{dpi}/mark.png")), mark(dots)?)?;
    }
    write(&res.join("mipmap-anydpi-v26/icon.xml"), ICON)?;
    for (dpi, size) in [("mdpi", 108), ("xhdpi", 216), ("xxhdpi", 324), ("xxxhdpi", 432)] {
        write(&res.join(format!("mipmap-{dpi}/emblem.png")), Picture::draw(size, Style::Emblem).png()?)?;
    }
    let (flat, base) = (work.join("res.zip"), work.join("base.apk"));
    run(kit.tool("aapt2").arg("compile").arg("--dir").arg(&res).arg("-o").arg(&flat))?;
    let mut link = kit.tool("aapt2");
    link.args(["link", "-o"]).arg(&base).arg("-I").arg(&kit.jar).arg("--manifest").arg(work.join("AndroidManifest.xml"));
    run(link.arg(&flat))?;

    // Add the library and the assets, then line everything up.
    let loose = work.join("loose.apk");
    let mut zip = ZipWriter::new(std::io::BufWriter::new(fs::File::create(&loose)?));
    let mut from = ZipArchive::new(fs::File::open(&base)?)?;
    for i in 0..from.len() {
        zip.raw_copy_file(from.by_index_raw(i)?)?;
    }
    let mut put = |name: &str, bytes: &[u8]| -> Result {
        // The program stays as it is: the system reads it where it lies, and an update can say what
        // has changed in it.
        let how = if name.ends_with(".so") { stored() } else { util::zipped(name, bytes) };
        zip.start_file(name, how)?;
        Ok(std::io::Write::write_all(&mut zip, bytes)?)
    };
    put("classes.dex", &dex(&kit, &work)?)?;
    put("lib/arm64-v8a/libfairwhirl.so", &read(&lib)?)?;
    if let Some(dir) = assets {
        let small = work.join("assets");
        let files = phone::make(dir, &small, &shipped(dir)?)?;
        for f in files {
            put(&format!("assets/{f}"), &read(&small.join(&f))?)?;
        }
    }
    for (name, bytes) in extra {
        put(&format!("assets/about/{name}"), bytes)?;
    }
    zip.finish()?;

    let apk = out.join("fairwhirl-android.apk");
    let lined = work.join("lined.apk");
    // Pictures are blocks of 16 bytes. All in step, they make a smaller update.
    // Another way to deflate wins a little more, but takes a quarter of an hour.
    let zopfli = env::var_os("FAIRWHIRL_SMALLEST").filter(|v| !v.is_empty()).map(|_| "-z");
    run(kit.tool("zipalign").args(zopfli).args(["-f", "-P", "16", "16"]).arg(&loose).arg(&lined))?;
    run(kit
        .tool("apksigner")
        .args(["sign", "--v4-signing-enabled", "false", "--alignment-preserved", "true"])
        .args(key(&work)?)
        .arg("--out")
        .arg(&apk)
        .arg(&lined))?;
    run(kit.tool("zipalign").args(["-c", "-P", "16", "16"]).arg(&apk))?;
    for f in [&flat, &base, &loose, &lined] {
        fs::remove_file(f)?;
    }
    Ok(apk)
}

#[cfg(test)]
mod tests {
    #[test]
    fn version_code_grows() {
        assert_eq!(super::code("1.2.3"), 10_020_003);
        assert!(super::code("0.1.1") > 100, "0.1.0 had the number 100");
        assert!(super::code("0.2.0") > super::code("0.1.9999"));
        assert!(super::code("1.0.0") > super::code("0.99.99"));
    }
}
