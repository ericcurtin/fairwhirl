// SPDX-License-Identifier: Apache-2.0
//! `cargo xtask capture DEMO OUT`: films a demo script. Needs ffmpeg and a GPU.

use crate::{
    Result,
    util::{cargo, option, run, target_dir},
};
use std::{fs, path::Path, process::Command};

pub fn run_demo(args: &[String]) -> Result {
    let [demo, film, rest @ ..] = args else {
        return Err(
            "usage: cargo xtask capture DEMO OUT.mp4 [--size 1920x1200] [--fps 60] [--quality high] [--profile release]".into()
        );
    };
    if !Path::new(demo).is_file() {
        return Err(format!("no demo file {demo}").into());
    }
    let out = Path::new(film).parent().filter(|p| !p.as_os_str().is_empty()).unwrap_or(Path::new("."));
    fs::create_dir_all(out)?;
    let profile = option(rest, "--profile").unwrap_or("release");
    run(cargo().args(["build", "-p", "fairwhirl", "--profile", profile]))?;
    let exe = target_dir()?
        .join(if profile == "dev" { "debug" } else { profile })
        .join(format!("fairwhirl{}", std::env::consts::EXE_SUFFIX));
    let mut c = Command::new(exe);
    c.args(["--demo", demo, "--headless", "--film", film, "--out"]).arg(out);
    c.args(["--size", option(rest, "--size").unwrap_or("1920x1200"), "--fps", option(rest, "--fps").unwrap_or("60")]);
    if let Some(q) = option(rest, "--quality") {
        c.args(["--quality", q]);
    }
    run(&mut c)?;
    match fs::metadata(film) {
        Ok(m) if m.len() > 0 => println!("{film}: {:.1} MB", m.len() as f64 / 1e6),
        _ => return Err("no film was made. Does the demo say `film on`?".into()),
    }
    Ok(())
}
