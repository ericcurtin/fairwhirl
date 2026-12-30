// SPDX-License-Identifier: Apache-2.0
//! `cargo xtask package TARGET`: builds the game and lays out what players get.

use crate::{
    ID, Result, android, assets, icon,
    icon::{Picture, Style},
    notices, phone,
    util::{self, cargo, files, option, read, root, run, write},
};
use std::{
    fs,
    path::{Path, PathBuf},
    process::Command,
};
use zip::ZipWriter;

#[derive(Clone, Copy, PartialEq)]
enum Os {
    Linux,
    Windows,
    Mac,
    Android,
    Ios,
    Simulator,
}

/// Short name, Rust target, the file without its ending.
const TARGETS: &[(&str, &str, Os, &str)] = &[
    ("linux-x86_64", "x86_64-unknown-linux-gnu", Os::Linux, "fairwhirl-linux-x86_64"),
    ("linux-arm64", "aarch64-unknown-linux-gnu", Os::Linux, "fairwhirl-linux-arm64"),
    ("windows-x86_64", "x86_64-pc-windows-msvc", Os::Windows, "fairwhirl-windows-x86_64-setup"),
    ("windows-arm64", "aarch64-pc-windows-msvc", Os::Windows, "fairwhirl-windows-arm64-setup"),
    ("windows-gnu", "x86_64-pc-windows-gnu", Os::Windows, "fairwhirl-windows-x86_64-setup"),
    ("macos", "aarch64-apple-darwin", Os::Mac, "fairwhirl-macos-arm64"),
    ("android", "aarch64-linux-android", Os::Android, "fairwhirl-android"),
    ("ios", "aarch64-apple-ios", Os::Ios, "fairwhirl-ios-unsigned"),
    ("ios-sim", "aarch64-apple-ios-sim", Os::Simulator, "fairwhirl-ios-simulator"),
];

pub fn names() -> String {
    TARGETS.iter().map(|t| t.0).collect::<Vec<_>>().join(", ")
}

/// Texts that go with every package.
fn texts(target: &str) -> Result<Vec<(String, Vec<u8>)>> {
    let mut v = Vec::new();
    for f in ["LICENSE", "NOTICE", "THIRD_PARTY.md", "assets.toml"] {
        v.push((f.to_string(), read(&root().join(f))?));
    }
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
        let tall = if util::upright() { "<string>UIInterfaceOrientationPortrait</string>" } else { "" };
        t += &raw("UISupportedInterfaceOrientations", &format!("<array>{tall}{wide}</array>"));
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
        let bytes = read(&dir.join(&f))?;
        z.start_file(&*name, util::zipped(&f, &bytes).unix_permissions(mode(&name)))?;
        std::io::Write::write_all(&mut z, &bytes)?;
    }
    z.finish()?;
    Ok(())
}

/// One program that is updated by running a newer one, made by Inno Setup.
fn setup(dir: &Path, target: &str, version: &str, out: &Path) -> Result {
    let icon = out.with_extension("ico");
    write(&icon, icon::ico()?)?;
    let iscc = std::env::var_os("ISCC").unwrap_or_else(|| r"C:\Program Files (x86)\Inno Setup 6\ISCC.exe".into());
    let arch = if target.starts_with("aarch64") { "arm64" } else { "x64compatible" };
    let mut c = Command::new(iscc);
    c.arg("/Qp").arg(format!("/DVersion={version}")).arg(format!("/DArch={arch}"));
    c.arg(format!("/DFrom={}", dir.display())).arg(format!("/DIcon={}", icon.display()));
    c.arg(format!("/O{}", out.parent().ok_or("no folder")?.display()));
    c.arg(format!("/F{}", out.file_stem().ok_or("no name")?.to_string_lossy()));
    run(c.arg(root().join("packaging/windows.iss")))?;
    Ok(fs::remove_file(icon)?)
}

const DESKTOP: &str = "[Desktop Entry]
Type=Application
Name=Fairwhirl
Comment=Arcade golf with real ball physics
Exec=fairwhirl
Icon=fairwhirl
Categories=Game;SportsGame;
Terminal=false
";

/// One file that starts by itself, made by appimagetool.
fn app_image(dir: &Path, target: &str, out: &Path) -> Result {
    write(&dir.join("fairwhirl.desktop"), DESKTOP)?;
    write(&dir.join("fairwhirl.png"), Picture::draw(256, Style::Tile).png()?)?;
    #[cfg(unix)]
    std::os::unix::fs::symlink("usr/bin/fairwhirl", dir.join("AppRun"))?;
    let mut c = Command::new(std::env::var_os("APPIMAGETOOL").unwrap_or_else(|| "appimagetool".into()));
    c.env("ARCH", target.split('-').next().unwrap_or(target)).env("APPIMAGE_EXTRACT_AND_RUN", "1");
    if let Some(r) = std::env::var_os("APPIMAGE_RUNTIME") {
        c.arg("--runtime-file").arg(r);
    }
    // As small as the format can be. The program inside only knows how to unpack zstd.
    for o in ["-b", "1M", "-Xcompression-level", "22"] {
        c.arg("--mksquashfs-opt").arg(o);
    }
    run(c.arg("--no-appstream").arg(dir).arg(out))
}

/// A window with the app beside the folder it belongs in.
fn disk_image(dir: &Path, out: &Path) -> Result {
    #[cfg(unix)]
    std::os::unix::fs::symlink("/Applications", dir.join("Applications"))?;
    let make = || {
        let mut c = Command::new("hdiutil");
        c.args(["create", "-volname", "Fairwhirl", "-format", "ULMO", "-ov", "-srcfolder"]);
        run(c.arg(dir).arg(out))
    };
    // The disk is busy now and then.
    make().or_else(|_| make()).or_else(|_| make())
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
    let version = &*util::version();
    fs::create_dir_all(&out)?;
    let texts = texts(target)?;
    let done = if os == Os::Android {
        android::package(profile, assets.as_deref(), &texts, version, &out)?
    } else {
        let exe = build(target, os, profile, version)?;
        let dir = out.join(label);
        if dir.exists() {
            fs::remove_dir_all(&dir)?;
        }
        let write_texts = |to: &Path| texts.iter().try_for_each(|(n, b)| write(&to.join(n), b));
        match os {
            Os::Linux | Os::Windows => {
                let (bin, about) = if os == Os::Linux { ("usr/bin", "usr/share/doc/fairwhirl") } else { ("", "") };
                let bin = dir.join(bin);
                place_program(&exe, &bin.join(exe.file_name().ok_or("no program")?))?;
                write_texts(&dir.join(about))?;
                if let Some(a) = &assets {
                    copy_assets(a, &bin.join("assets"))?;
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
        let end = match os {
            Os::Linux => "AppImage",
            Os::Windows => "exe",
            Os::Mac => "dmg",
            Os::Ios => "ipa",
            _ => "zip",
        };
        let file = out.join(format!("{label}.{end}"));
        match os {
            Os::Linux => app_image(&dir, target, &file)?,
            Os::Windows => setup(&dir, target, version, &file)?,
            Os::Mac => disk_image(&dir, &file)?,
            Os::Ios => zip(&dir.join("Payload"), "Payload", &file)?,
            _ => zip(&dir.join("Fairwhirl.app"), "Fairwhirl.app", &file)?,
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
    fn phones_may_be_held_upright() {
        assert!(util::upright(), "the default features of the game say so");
        assert!(plist(Os::Ios, "1.0.0").contains("UIInterfaceOrientationPortrait"));
    }
}
