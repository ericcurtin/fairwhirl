// SPDX-License-Identifier: Apache-2.0
//! Turns the shaders a phone needs into SPIR-V while packing. Composing them takes a phone most
//! of its first start. Needs no graphics card, only the list of what the game asks for.

use crate::{Result, short, util, util::write};
use bevy_shader::finished::{Forge, Pack, Stage, Wish};
use naga::{ShaderStage, back::spv, front::wgsl, proc, valid};
use std::{
    collections::BTreeSet,
    fs,
    path::{Path, PathBuf},
};

/// Every shader the engine has and every stage of a pipeline, one a line.
const LIST: &str = "crates/game/shaders.txt";
/// The name in the bundle.
const FILE: &str = "shaders.bin";

/// Where the crates keep `embedded://CRATE/PATH`, with the short texts of the lowest quality.
fn sources(paths: &[&str]) -> Result<Vec<(String, String)>> {
    let m = util::metadata(&[])?;
    let packages = m["packages"].as_array().ok_or("cargo metadata has no packages")?;
    let find = |path: &&str| {
        let (name, file) = path.strip_prefix("embedded://")?.split_once('/')?;
        let toml = packages.iter().find(|p| p["name"] == name)?["manifest_path"].as_str()?;
        let text = fs::read_to_string(PathBuf::from(toml).with_file_name("src").join(file)).ok()?;
        Some((path.to_string(), short::wanted(path, &text, true).unwrap_or(text)))
    };
    paths.iter().map(|p| find(p).ok_or_else(|| format!("{p} is on the list but not there").into())).collect()
}

fn spirv(source: &str, wish: &Wish) -> Result<(String, Vec<u32>)> {
    let module = wgsl::parse_str(source).map_err(|e| e.emit_to_string(source))?;
    let info = valid::Validator::new(valid::ValidationFlags::all(), valid::Capabilities::all()).validate(&module)?;
    let shader_stage = match wish.stage {
        Stage::Vertex => ShaderStage::Vertex,
        Stage::Fragment => ShaderStage::Fragment,
        Stage::Compute => ShaderStage::Compute,
    };
    let mut fits = module.entry_points.iter().filter(|e| e.stage == shader_stage);
    let entry = fits.find(|e| wish.entry.as_ref().is_none_or(|w| *w == e.name)).ok_or("no such function")?.name.clone();

    // All as wgpu does it for a source that is trusted. The oldest version of Vulkan has no subgroups.
    let mut group = (u32::MAX, 0);
    let mut binding_map = spv::BindingMap::new();
    for &[g, binding, length] in &wish.bindings {
        group = if group.0 == g { (g, group.1 + 1) } else { (g, 0) };
        let to = spv::BindingInfo { descriptor_set: g, binding: group.1, binding_array_size: (length > 0).then_some(length) };
        binding_map.insert(naga::ResourceBinding { group: g, binding }, to);
    }
    let free = proc::BoundsCheckPolicy::Unchecked;
    let options = spv::Options {
        lang_version: if wish.flags.contains("SUBGROUP_SUPPORT") { (1, 3) } else { (1, 0) },
        flags: spv::WriterFlags::FORCE_POINT_SIZE,
        fake_missing_bindings: false,
        binding_map,
        bounds_check_policies: proc::BoundsCheckPolicies { index: free, buffer: free, image_load: free, binding_array: free },
        zero_initialize_workgroup_memory: if wish.zero {
            spv::ZeroInitializeWorkgroupMemoryMode::Polyfill
        } else {
            spv::ZeroInitializeWorkgroupMemoryMode::None
        },
        force_loop_bounding: false,
        ray_query_initialization_tracking: false,
        use_storage_input_output_16: false,
        mesh_shader_primitive_indices_clamp: false,
        emit_int_div_checks: false,
        ..Default::default()
    };
    let only = Some((shader_stage, entry.as_str()));
    let (module, info) = naga::back::pipeline_constants::process_overrides(&module, &info, only, &Default::default())?;
    let own = spv::PipelineOptions { shader_stage, entry_point: entry.clone() };
    Ok((entry.clone(), spv::write_vec(&module, &info, &options, Some(&own))?))
}

/// Finishes what is on the list. What does not fit the sources any more is left out: the game
/// then makes it itself.
pub fn finish() -> Result<Pack> {
    let list = fs::read_to_string(LIST)?;
    let lines = || list.lines().filter(|l| !l.starts_with('#'));
    let paths: Vec<_> = lines().filter_map(|l| l.strip_prefix("shader ")).collect();
    let mut forge = Forge::new(sources(&paths)?);
    let (mut pack, mut old) = (Pack::default(), 0);
    for line in lines().filter(|l| !l.starts_with("shader ")) {
        let wish: Wish = line.parse()?;
        let mut finish = || -> Result<_> {
            let f = forge.compose(&wish)?;
            Ok((f.key, spirv(&f.source, &wish)?))
        };
        match finish() {
            Ok((key, (entry, words))) => pack.add(key, &entry, &words),
            Err(e) => {
                old += 1;
                let what: String =
                    e.to_string().lines().take(3).map(|l| l.chars().take(200).collect::<String>() + "\n").collect();
                eprintln!("{} {:?} is not finished: {what}", wish.shader, wish.stage);
            }
        }
    }
    println!("{} stages finished, {:.1} MB, {old} do not fit", pack.len(), pack.bytes().len() as f64 / 1e6);
    Ok(pack)
}

/// Puts them into a bundle. Gives the name of the file.
pub fn put(bundle: &Path) -> Result<String> {
    write(&bundle.join(FILE), finish()?.bytes())?;
    Ok(FILE.into())
}

pub fn run(args: &[String]) -> Result {
    let out = util::option(args, "--out");
    let lists = &args[if out.is_some() { 2.min(args.len()) } else { 0 }..];
    if !lists.is_empty() {
        let mut all = BTreeSet::new();
        for f in lists {
            all.extend(fs::read_to_string(f)?.lines().map(String::from));
        }
        let head = "# What the lowest quality asks of the graphics card. Written by `cargo xtask shaders`.\n";
        write(LIST.as_ref(), format!("{head}{}\n", Vec::from_iter(all).join("\n")))?;
    }
    match out {
        Some(bundle) => put(bundle.as_ref()).map(drop),
        None => finish().map(drop),
    }
}
