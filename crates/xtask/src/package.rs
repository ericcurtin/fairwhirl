// SPDX-License-Identifier: Apache-2.0
//! `cargo xtask package TARGET`: builds the game and lays out what players get.

use crate::{
    ID, Result, android, assets, icon,
    icon::{Picture, Style},
    notices, phone,
    util::{self, cargo, files, option, read, root, run, write},
};
use flate2::{Compression, GzBuilder};
use std::{
    fs,
    path::{Path, PathBuf},
    process::Command,
};
use zip::{CompressionMethod, ZipWriter, write::SimpleFileOptions};

#[derive(Clone, Copy, PartialEq)]
enum Os {
    Linux,
    Windows,
    Mac,
    Android,
    Ios,
    Simulator,
}

/// Short name, Rust target, name in the file.
const TARGETS: &[(&str, &str, Os, &str)] = &[
    ("linux-x86_64", "x86_64-unknown-linux-gnu", Os::Linux, "linux-x86_64"),
    ("linux-arm64", "aarch64-unknown-linux-gnu", Os::Linux, "linux-arm64"),
    ("windows-x86_64", "x86_64-pc-windows-msvc", Os::Windows, "windows-x86_64"),
    ("windows-arm64", "aarch64-pc-windows-msvc", Os::Windows, "windows-arm64"),
    ("windows-gnu", "x86_64-pc-windows-gnu", Os::Windows, "windows-x86_64"),
    ("macos", "aarch64-apple-darwin", Os::Mac, "macos-arm64"),
    ("android", "aarch64-linux-android", Os::Android, "android-arm64"),
    ("ios", "aarch64-apple-ios", Os::Ios, "ios-arm64-unsigned"),
    ("ios-sim", "aarch64-apple-ios-sim", Os::Simulator, "ios-simulator-arm64"),
];

pub fn names() -> String {
    TARGETS.iter().map(|t| t.0).collect::<Vec<_>>().join(", ")
}

const README: &str = "Fairwhirl VERSION

Arcade golf with real ball physics.

START

Keep this folder together: the game reads the assets folder beside it.

NEED

A graphics card with Vulkan, DirectX 12 or Metal, and current drivers.

SAVES

HOME
Set FAIRWHIRL_DATA to use another folder.

LICENCE

Apache License 2.0, see LICENSE. Parts by others are listed in NOTICE,
THIRD_PARTY.md and LICENCES.txt.
Source code: https://github.com/ericcurtin/fairwhirl

Fairwhirl is an independent project. It is not affiliated with Garmin or GSPro.
";

fn readme(os: Os, version: &str) -> String {
    let (start, home) = match os {
        Os::Windows => (
            "Double-click fairwhirl.exe. Windows may warn that the publisher is unknown,\nbecause the program is not signed: choose More info, then Run anyway.",
            "Your progress is in %APPDATA%\\Fairwhirl.",
        ),
        Os::Mac => (
            "Open Fairwhirl.app. The app is not notarised, so the first time macOS blocks\nit: open System Settings > Privacy & Security and choose Open Anyway.",
            "Your progress is in ~/Library/Application Support/Fairwhirl.",
        ),
        _ => ("Run ./fairwhirl", "Your progress is in ~/.local/share/fairwhirl."),
    };
    let t = README.replace("VERSION", version).replace("START\n", &format!("START\n\n{start}\n")).replace("HOME", home);
    if os == Os::Mac { t.replace("Keep this folder together: the game reads the assets folder beside it.\n\n", "") } else { t }
}

/// Texts that go with every package.
fn texts(target: &str) -> Result<Vec<(String, Vec<u8>)>> {
    let mut v = Vec::new();
    for f in ["LICENSE", "NOTICE", "THIRD_PARTY.md", "assets.toml"] {
        v.push((f.to_string(), read(&root().join(f))?));
    }
    v.push(("OFL.txt".into(), read(&root().join("packaging/OFL.txt"))?));
    v.push(("LICENCES.txt".into(), notices::texts(target)?.into_bytes()));
    Ok(v)
}

/// Builds the program and returns its path.
fn build(target: &str, os: Os, profile: &str, version: &str) -> Result<PathBuf> {
    let dir = util::target_dir()?;
    let mut c = cargo();
    c.args(["rustc", "--locked", "-p", "fairwhirl", "--bin", "fairwhirl", "--target", target, "--profile", profile]);
    if os == Os::Windows {
        let res = dir.join("fairwhirl.res");
        write(&res, icon::res(version)?)?;
        let arg = if target.ends_with("-gnu") {
            let (o, windres) = (dir.join("fairwhirl.res.o"), "x86_64-w64-mingw32-windres");
            run(Command::new(windres).args(["-J", "res", "-O", "coff"]).arg(&res).arg(&o))?;
            o
        } else {
            // No Visual C++ runtime to install.
            let var = format!("CARGO_TARGET_{}_RUSTFLAGS", target.to_uppercase().replace('-', "_"));
            c.env(var, "-C target-feature=+crt-static");
            res
        };
        c.arg("--").arg("-C").arg(format!("link-arg={}", arg.display()));
    }
    if matches!(os, Os::Ios | Os::Simulator) {
        c.env("IPHONEOS_DEPLOYMENT_TARGET", IOS_MIN);
    }
    if os == Os::Mac {
        c.env("MACOSX_DEPLOYMENT_TARGET", MAC_MIN);
    }
    run(&mut c)?;
    let exe = if os == Os::Windows { "fairwhirl.exe" } else { "fairwhirl" };
    Ok(dir.join(target).join(if profile == "dev" { "debug" } else { profile }).join(exe))
}

const MAC_MIN: &str = "13.0";
const IOS_MIN: &str = "16.0";

const BLUETOOTH: &str = "Fairwhirl connects to your golf launch monitor over Bluetooth to read your shots.";
const NETWORK: &str = "Fairwhirl listens for shots from golf launch monitors on your network.";

fn plist(os: Os, version: &str) -> String {
    let text = |k: &str, v: &str| format!("  <key>{k}</key>\n  <string>{v}</string>\n");
    let raw = |k: &str, v: &str| format!("  <key>{k}</key>\n  {v}\n");
    let mut t = String::from(
        "<?xml version=\"1.0\" encoding=\"UTF-8\"?>\n<!DOCTYPE plist PUBLIC \"-//Apple//DTD PLIST 1.0//EN\" \"http://www.apple.com/DTDs/PropertyList-1.0.dtd\">\n<plist version=\"1.0\">\n<dict>\n",
    );
    for (k, v) in [
        ("CFBundleIdentifier", ID),
        ("CFBundleName", "Fairwhirl"),
        ("CFBundleDisplayName", "Fairwhirl"),
        ("CFBundleExecutable", "fairwhirl"),
        ("CFBundlePackageType", "APPL"),
        ("CFBundleInfoDictionaryVersion", "6.0"),
        ("CFBundleDevelopmentRegion", "en"),
        ("CFBundleVersion", version),
        ("CFBundleShortVersionString", version),
        ("NSBluetoothAlwaysUsageDescription", BLUETOOTH),
        ("NSLocalNetworkUsageDescription", NETWORK),
        ("NSHumanReadableCopyright", "Copyright 2026 Eric Curtin. Apache-2.0"),
    ] {
        t += &text(k, v);
    }
    t += &raw("ITSAppUsesNonExemptEncryption", "<false/>");
    if os == Os::Mac {
        t += &text("CFBundleIconFile", "Fairwhirl");
        t += &text("LSMinimumSystemVersion", MAC_MIN);
        t += &text("LSApplicationCategoryType", "public.app-category.sports-games");
        t += &raw("NSHighResolutionCapable", "<true/>");
        t += &raw("NSSupportsAutomaticGraphicsSwitching", "<true/>");
    } else {
        let platform = if os == Os::Ios { "iPhoneOS" } else { "iPhoneSimulator" };
        let wide = "<string>UIInterfaceOrientationLandscapeLeft</string><string>UIInterfaceOrientationLandscapeRight</string>";
        let icon = |f: &str| {
            format!("<dict><key>CFBundlePrimaryIcon</key><dict><key>CFBundleIconFiles</key><array>{f}</array></dict></dict>")
        };
        t += &text("MinimumOSVersion", IOS_MIN);
        t += &raw("CFBundleSupportedPlatforms", &format!("<array><string>{platform}</string></array>"));
        t += &raw("LSRequiresIPhoneOS", "<true/>");
        t += &raw("UIDeviceFamily", "<array><integer>1</integer><integer>2</integer></array>");
        t += &raw("UIRequiredDeviceCapabilities", "<array><string>arm64</string><string>metal</string></array>");
        t += &raw("UISupportedInterfaceOrientations", &format!("<array>{wide}</array>"));
        t += &raw("UIRequiresFullScreen", "<true/>");
        t += &raw("UIStatusBarHidden", "<true/>");
        t += &raw("UILaunchScreen", "<dict/>");
        t += &raw("CFBundleIcons", &icon("<string>Icon60x60</string>"));
        t += &raw(
            "CFBundleIcons~ipad",
            &icon("<string>Icon60x60</string><string>Icon76x76</string><string>Icon83.5x83.5</string>"),
        );
    }
    t + "</dict>\n</plist>\n"
}

fn copy_assets(from: &Path, to: &Path) -> Result {
    assets::shipped(from)?.iter().try_for_each(|f| write(&to.join(f), read(&from.join(f))?))
}

fn place_program(exe: &Path, to: &Path) -> Result {
    write(to, read(exe)?)?;
    #[cfg(unix)]
    fs::set_permissions(to, std::os::unix::fs::PermissionsExt::from_mode(0o755))?;
    Ok(())
}

/// Mode for a file in an archive.
fn mode(name: &str) -> u32 {
    let last = name.rsplit('/').next().unwrap_or(name);
    if last == "fairwhirl" || last == "fairwhirl.exe" { 0o755 } else { 0o644 }
}

/// Packs a folder; names inside start with `top`.
fn zip(dir: &Path, top: &str, out: &Path) -> Result {
    let mut z = ZipWriter::new(std::io::BufWriter::new(fs::File::create(out)?));
    for f in files(dir)? {
        let name = format!("{top}/{f}");
        let done = [".jpg", ".png", ".ogg"].iter().any(|e| f.ends_with(e));
        let how = if done { CompressionMethod::Stored } else { CompressionMethod::Deflated };
        z.start_file(&*name, SimpleFileOptions::default().compression_method(how).unix_permissions(mode(&name)))?;
        std::io::Write::write_all(&mut z, &read(&dir.join(&f))?)?;
    }
    z.finish()?;
    Ok(())
}

fn tar_gz(dir: &Path, top: &str, out: &Path) -> Result {
    let gz = GzBuilder::new().mtime(0).write(std::io::BufWriter::new(fs::File::create(out)?), Compression::default());
    let mut t = tar::Builder::new(gz);
    for f in files(dir)? {
        let (name, bytes) = (format!("{top}/{f}"), read(&dir.join(&f))?);
        let mut h = tar::Header::new_gnu();
        h.set_size(bytes.len() as u64);
        h.set_mode(mode(&name));
        h.set_mtime(0);
        t.append_data(&mut h, &name, &bytes[..])?;
    }
    std::io::Write::flush(&mut t.into_inner()?.finish()?)?;
    Ok(())
}

/// Signs for this computer only, so that macOS and the simulator will load it.
fn sign(app: &Path) -> Result {
    if cfg!(target_os = "macos") { run(Command::new("codesign").args(["--force", "--sign", "-"]).arg(app)) } else { Ok(()) }
}

pub fn package(args: &[String]) -> Result {
    let want = args.first().filter(|a| !a.starts_with("--")).ok_or(format!("name a target: {}", names()))?;
    let &(_, target, os, label) =
        TARGETS.iter().find(|t| t.0 == want || t.1 == want).ok_or(format!("no target {want}. Known: {}", names()))?;
    let profile = option(args, "--profile").unwrap_or("dist");
    let out = option(args, "--out").map_or_else(|| root().join("out"), PathBuf::from);
    let assets = option(args, "--assets").map_or_else(|| root().join("assets"), PathBuf::from);
    let assets = (!args.iter().any(|a| a == "--no-assets")).then_some(assets);
    if let Some(d) = assets.as_ref().filter(|d| !d.join("sky/sky.json").exists()) {
        return Err(format!("no assets in {}. Run `cargo xtask assets`, or add --no-assets.", d.display()).into());
    }
    let version = env!("CARGO_PKG_VERSION");
    fs::create_dir_all(&out)?;
    let texts = texts(target)?;
    let done = if os == Os::Android {
        android::package(profile, assets.as_deref(), &texts, version, &out)?
    } else {
        let exe = build(target, os, profile, version)?;
        let name = format!("fairwhirl-{version}-{label}");
        let dir = out.join(&name);
        if dir.exists() {
            fs::remove_dir_all(&dir)?;
        }
        let write_texts = |to: &Path| texts.iter().try_for_each(|(n, b)| write(&to.join(n), b));
        match os {
            Os::Linux | Os::Windows => {
                place_program(&exe, &dir.join(exe.file_name().ok_or("no program")?))?;
                write_texts(&dir)?;
                let mut text = readme(os, version);
                if os == Os::Windows {
                    text = text.replace('\n', "\r\n");
                }
                write(&dir.join("README.txt"), text)?;
                if let Some(a) = &assets {
                    copy_assets(a, &dir.join("assets"))?;
                }
            }
            Os::Mac => {
                let app = dir.join("Fairwhirl.app");
                let inner = app.join("Contents");
                place_program(&exe, &inner.join("MacOS/fairwhirl"))?;
                write(&inner.join("Info.plist"), plist(os, version))?;
                write(&inner.join("PkgInfo"), "APPL????")?;
                write(&inner.join("Resources/Fairwhirl.icns"), icon::icns()?)?;
                write_texts(&inner.join("Resources"))?;
                write_texts(&dir)?;
                write(&dir.join("README.txt"), readme(os, version))?;
                if let Some(a) = &assets {
                    copy_assets(a, &inner.join("Resources/assets"))?;
                }
                sign(&app)?;
            }
            _ => {
                // Phones install a zip whose top folder is Payload.
                let app = if os == Os::Ios { dir.join("Payload/Fairwhirl.app") } else { dir.join("Fairwhirl.app") };
                place_program(&exe, &app.join("fairwhirl"))?;
                write(&app.join("Info.plist"), plist(os, version))?;
                for (n, s) in [("60x60@2x", 120), ("60x60@3x", 180), ("76x76@2x~ipad", 152), ("83.5x83.5@2x~ipad", 167)] {
                    write(&app.join(format!("Icon{n}.png")), Picture::draw(s, Style::Full).png()?)?;
                }
                write_texts(&app.join("about"))?;
                if let Some(a) = &assets {
                    phone::make(a, &app.join("assets"), &assets::shipped(a)?)?;
                }
                if os == Os::Simulator {
                    sign(&app)?;
                }
            }
        }
        let file = match os {
            Os::Linux => out.join(format!("{name}.tar.gz")),
            Os::Ios => out.join(format!("{name}.ipa")),
            _ => out.join(format!("{name}.zip")),
        };
        match os {
            Os::Linux => tar_gz(&dir, &name, &file)?,
            Os::Ios => zip(&dir.join("Payload"), "Payload", &file)?,
            Os::Simulator => zip(&dir.join("Fairwhirl.app"), "Fairwhirl.app", &file)?,
            _ => zip(&dir, &name, &file)?,
        }
        file
    };
    println!("{} ({:.1} MB)", done.display(), fs::metadata(&done)?.len() as f64 / 1e6);
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn plists_close_every_tag() {
        for os in [Os::Mac, Os::Ios, Os::Simulator] {
            let p = plist(os, "1.0.0");
            for tag in ["dict", "array", "key", "string"] {
                assert_eq!(p.matches(&format!("<{tag}>")).count(), p.matches(&format!("</{tag}>")).count(), "{tag}");
            }
            assert!(p.contains("NSBluetoothAlwaysUsageDescription"));
        }
    }

    #[test]
    fn readme_is_filled_in() {
        for os in [Os::Linux, Os::Windows, Os::Mac] {
            let t = readme(os, "9.8.7");
            assert!(t.contains("Fairwhirl 9.8.7") && !t.contains("\nHOME\n") && !t.contains("VERSION"), "{t}");
        }
    }
}
