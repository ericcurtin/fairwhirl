// SPDX-License-Identifier: Apache-2.0
//! Lists the crates that are linked into the game, and their licence texts.

use crate::{
    Result,
    util::{self, cargo, metadata, root},
};
use serde_json::Value;
use std::{
    collections::{BTreeMap, BTreeSet},
    fmt::Write as _,
    fs,
    path::Path,
};

const TARGETS: &[&str] = &[
    "x86_64-unknown-linux-gnu",
    "aarch64-unknown-linux-gnu",
    "x86_64-pc-windows-msvc",
    "aarch64-pc-windows-msvc",
    "aarch64-apple-darwin",
    "aarch64-linux-android",
    "aarch64-apple-ios",
];
const START: &str = "<!-- crates: written by `cargo xtask notices` -->";

const MIT: &str = "
Permission is hereby granted, free of charge, to any person obtaining a copy
of this software and associated documentation files (the \"Software\"), to deal
in the Software without restriction, including without limitation the rights
to use, copy, modify, merge, publish, distribute, sublicense, and/or sell
copies of the Software, and to permit persons to whom the Software is
furnished to do so, subject to the following conditions:

The above copyright notice and this permission notice shall be included in all
copies or substantial portions of the Software.

THE SOFTWARE IS PROVIDED \"AS IS\", WITHOUT WARRANTY OF ANY KIND, EXPRESS OR
IMPLIED, INCLUDING BUT NOT LIMITED TO THE WARRANTIES OF MERCHANTABILITY,
FITNESS FOR A PARTICULAR PURPOSE AND NONINFRINGEMENT. IN NO EVENT SHALL THE
AUTHORS OR COPYRIGHT HOLDERS BE LIABLE FOR ANY CLAIM, DAMAGES OR OTHER
LIABILITY, WHETHER IN AN ACTION OF CONTRACT, TORT OR OTHERWISE, ARISING FROM,
OUT OF OR IN CONNECTION WITH THE SOFTWARE OR THE USE OR OTHER DEALINGS IN THE
SOFTWARE.
";

struct Crate {
    name: String,
    version: String,
    licence: String,
    authors: String,
    home: String,
    dir: String,
}

/// Crates that end up in the program, not those only used to build or test it.
fn linked(target: &str) -> Result<Vec<Crate>> {
    let tree = ["tree", "--locked", "-p", "fairwhirl", "-e", "normal,no-proc-macro", "--prefix", "none", "--format", "{p}"];
    let out = cargo().args(tree).args(["--target", target]).output()?;
    if !out.status.success() {
        return Err(String::from_utf8_lossy(&out.stderr).into_owned().into());
    }
    // Lines such as `glam v0.33.2`, repeated ones with a mark after them.
    let names: BTreeSet<String> =
        String::from_utf8(out.stdout)?.lines().map(|l| l.split(' ').take(2).collect::<Vec<_>>().join(" ")).collect();
    let m = metadata(&[])?;
    let list = |v: &Value| v.as_array().cloned().unwrap_or_default();
    let text = |v: &Value| v.as_str().unwrap_or_default().to_string();
    let mut out: Vec<Crate> = list(&m["packages"])
        .iter()
        .filter(|p| !p["source"].is_null() && names.contains(&format!("{} v{}", text(&p["name"]), text(&p["version"]))))
        .map(|p| Crate {
            name: text(&p["name"]),
            version: text(&p["version"]),
            licence: text(&p["license"]).replace('/', " OR "),
            authors: list(&p["authors"]).iter().map(text).collect::<Vec<_>>().join(", "),
            home: [&p["repository"], &p["homepage"]].iter().map(|v| text(v)).find(|v| !v.is_empty()).unwrap_or_default(),
            dir: Path::new(&text(&p["manifest_path"])).parent().map(|d| d.to_string_lossy().into_owned()).unwrap_or_default(),
        })
        .collect();
    out.sort_by(|a, b| (&a.name, &a.version).cmp(&(&b.name, &b.version)));
    Ok(out)
}

/// `cargo xtask notices [--check]`: rewrites the crate table in THIRD_PARTY.md.
pub fn run(check: bool) -> Result {
    let mut rows = BTreeMap::new();
    for t in TARGETS {
        for c in linked(t)? {
            rows.insert((c.name.clone(), c.version.clone()), c);
        }
    }
    let file = root().join("THIRD_PARTY.md");
    let old = fs::read_to_string(&file)?.replace("\r\n", "\n");
    let mut t = old.split(START).next().unwrap_or_default().trim_end().to_string();
    write!(t, "\n\n{START}\n\n## All linked crates\n\n| Crate | Version | Licence | Source |\n| --- | --- | --- | --- |\n")?;
    for c in rows.values() {
        writeln!(t, "| {} | {} | {} | {} |", c.name, c.version, c.licence, c.home)?;
    }
    if check {
        return if t == old { Ok(()) } else { Err("THIRD_PARTY.md is out of date, run `cargo xtask notices`".into()) };
    }
    util::write(&file, t)?;
    println!("THIRD_PARTY.md: {} crates", rows.len());
    Ok(())
}

/// Copyright comments in a crate's shaders, some of which come from other projects.
fn shader_notices(dir: &Path) -> Result<Vec<String>> {
    let mut out = Vec::new();
    for f in util::files(dir)?.iter().filter(|f| f.ends_with(".wesl") || f.ends_with(".wgsl")) {
        let text = fs::read_to_string(dir.join(f))?;
        let comment = |l: &str| ["//", "/*", "*"].iter().any(|s| l.starts_with(s));
        for part in text.lines().map(str::trim).collect::<Vec<_>>().chunk_by(|a, b| comment(a) == comment(b)) {
            let bare = part.iter().map(|l| l.trim_start_matches(['/', '*', ' ']).trim_end_matches("*/").trim_end());
            let bare = bare.collect::<Vec<_>>().join("\n");
            if comment(part[0]) && bare.contains("Copyright (") {
                out.push(bare.trim().to_string());
            }
        }
    }
    Ok(out)
}

/// Full licence texts for one target. The same text is printed once.
pub fn texts(target: &str) -> Result<String> {
    let mut by_text: BTreeMap<String, Vec<String>> = BTreeMap::new();
    let mut bare = Vec::new();
    for c in linked(target)? {
        let label = format!("{} {}", c.name, c.version);
        let mut found = false;
        for e in fs::read_dir(&c.dir)?.flatten().filter(|e| e.path().is_file()) {
            let n = e.file_name().to_string_lossy().to_uppercase();
            if ["LICENSE", "LICENCE", "COPYING", "COPYRIGHT", "NOTICE", "UNLICENSE"].iter().any(|s| n.starts_with(s))
                && let Ok(t) = fs::read_to_string(e.path())
            {
                let t = t.replace("\r\n", "\n").lines().map(str::trim_end).collect::<Vec<_>>().join("\n");
                let who = by_text.entry(t.trim_matches('\n').to_string()).or_default();
                if !who.contains(&label) {
                    who.push(label.clone());
                }
                found = true;
            }
        }
        for n in shader_notices(Path::new(&c.dir))? {
            let who = by_text.entry(n).or_default();
            let label = format!("{label} (shaders)");
            if !who.contains(&label) {
                who.push(label);
            }
        }
        if !found {
            bare.push(format!("  {label}: {}. {} {}", c.licence, c.authors, c.home));
        }
    }
    let mut texts: Vec<_> = by_text.into_iter().map(|(t, who)| (who, t)).collect();
    texts.sort();
    let line = "=".repeat(78);
    let mut out = format!("Licences of the Rust crates in this build ({target}).\n\n");
    let bare = bare.join("\n");
    write!(out, "These came without a licence file. For Apache-2.0 see LICENSE, for MIT the text below them.\n{bare}\n{MIT}")?;
    for (who, t) in texts {
        write!(out, "\n{line}\n{}\n{line}\n\n{t}\n", who.join(", "))?;
    }
    Ok(out)
}
