// SPDX-License-Identifier: Apache-2.0
//! Development tasks. Run `cargo xtask` for the list.

mod check;
mod map;

use std::process::ExitCode;

const HELP: &str = "cargo xtask <task>

  check    Fail if git tracks a binary, image, font, audio, model or archive,
           or a crate has no licence line
  map [dir] [hole]
           Draw a plan of each hole as a PPM picture
";

pub type Result<T = ()> = std::result::Result<T, Box<dyn std::error::Error>>;

fn main() -> ExitCode {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let run = match args.first().map(String::as_str) {
        Some("check") => check::run(),
        Some("map") => map::run(args.get(1).map_or("out/maps", String::as_str), args.get(2).and_then(|n| n.parse().ok())),
        None | Some("help" | "--help") => {
            print!("{HELP}");
            Ok(())
        }
        Some(t) => Err(format!("no task called {t}\n\n{HELP}").into()),
    };
    match run {
        Ok(()) => ExitCode::SUCCESS,
        Err(e) => {
            eprintln!("error: {e}");
            ExitCode::FAILURE
        }
    }
}
