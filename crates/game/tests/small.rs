// SPDX-License-Identifier: Apache-2.0
//! The whole scene on graphics cards that allow little: nothing refused, and no endless loading.

use std::{
    fs::File,
    path::Path,
    process::Command,
    time::{Duration, Instant},
};

const PLAY: &str = "play hole=1 golfer=saige seed=7; until aim; still tee; swing 0.9; wait 3; still flight; quit";

/// False where there is no graphics card at all.
fn draws(limits: &str, tier: &str, out: &Path) -> bool {
    let log = out.join("log.txt");
    let to = File::create(&log).unwrap();
    let mut game = Command::new(env!("CARGO_BIN_EXE_fairwhirl"))
        .args([
            "--headless",
            "--size",
            "480x300",
            "--fps",
            "15",
            "--limits",
            limits,
            "--quality",
            tier,
            "--script",
            PLAY,
            "--out",
        ])
        .arg(out)
        .stdout(to.try_clone().unwrap())
        .stderr(to)
        .spawn()
        .unwrap();
    let begin = Instant::now();
    let end = loop {
        match game.try_wait().unwrap() {
            Some(end) => break end,
            None if begin.elapsed() > Duration::from_secs(1800) => {
                game.kill().ok();
                panic!("{limits} {tier}: still loading after half an hour");
            }
            None => std::thread::sleep(Duration::from_millis(200)),
        }
    };
    let log = String::from_utf8_lossy(&std::fs::read(log).unwrap()).into_owned();
    if log.contains("Unable to find a GPU") {
        return false;
    }
    let bad: Vec<_> = log.lines().skip_while(|l| !l.contains("Caught rendering error")).take(40).collect();
    assert!(end.success() && bad.is_empty(), "{limits} {tier}: {end}\n{}", bad.join("\n"));
    for still in ["tee.png", "flight.png"] {
        std::fs::remove_file(out.join(still)).unwrap_or_else(|e| panic!("{limits} {tier}: no {still}, {e}"));
    }
    true
}

#[test]
fn small_graphics_cards_draw_the_scene() {
    if !std::env::var_os("FAIRWHIRL_ASSETS").is_some_and(|a| Path::new(&a).is_dir()) {
        return eprintln!("skipped: needs FAIRWHIRL_ASSETS");
    }
    let out = std::env::temp_dir().join(format!("fairwhirl-small-{}", std::process::id()));
    std::fs::create_dir_all(&out).unwrap();
    // The least the game needs, and just too little for the usual way.
    for (limits, tier) in
        [("least", "lowest"), ("least", "ultra"), ("storage=8", "low"), ("storage=10", "lowest"), ("storage=10", "high")]
    {
        if !draws(limits, tier, &out) {
            assert!(std::env::var_os("FAIRWHIRL_DRAWS").is_none(), "no graphics, and here there have to be some");
            return eprintln!("skipped: no graphics here");
        }
    }
    std::fs::remove_dir_all(&out).ok();
}
