// SPDX-License-Identifier: MIT OR Apache-2.0
//! What the driver made of the pipelines, kept in a file for the next start.

use crate::renderer::RenderDevice;
use bevy_log::{info, warn};
use core::sync::atomic::{AtomicUsize, Ordering};
use std::{
    fs,
    path::{Path, PathBuf},
};

pub(crate) struct Kept {
    pub(crate) cache: wgpu::PipelineCache,
    file: PathBuf,
    /// Pipelines made since the file was written.
    fresh: AtomicUsize,
}

/// FNV-1a, against files that were only written in part.
fn sum(data: &[u8]) -> [u8; 8] {
    let step = |h: u64, b: &u8| (h ^ u64::from(*b)).wrapping_mul(0x0100_0000_01b3);
    data.iter().fold(0xcbf2_9ce4_8422_2325, step).to_le_bytes()
}

/// Lies beside the file while it is being tried. Still there at the next start: the driver
/// may have died of it.
fn trial(file: &Path) -> PathBuf {
    file.with_extension("trial")
}

fn read(file: &Path) -> Option<Vec<u8>> {
    if fs::remove_file(trial(file)).is_ok() {
        warn!("the last start did not get past its shaders, they are made anew");
        let _ = fs::remove_file(file);
    }
    let mut data = fs::read(file).ok()?;
    let end = data.split_off(data.len().checked_sub(8)?);
    if end != sum(&data) {
        return None;
    }
    fs::write(trial(file), "").ok()?;
    Some(data)
}

impl Kept {
    pub(crate) fn new(device: &RenderDevice) -> Option<Self> {
        if !device.features().contains(wgpu::Features::PIPELINE_CACHE) {
            return None;
        }
        let card = device.wgpu_device().adapter_info();
        // Another card or driver has another file. The header is checked, too.
        let own = sum(alloc::format!("{card:?}").as_bytes());
        let name = alloc::format!("{:016x}.pipelines", u64::from_le_bytes(own));
        let file = bevy_shader::kept_in()?.join(name);
        let data = read(&file);
        info!(
            "kept pipelines: {} bytes",
            data.as_ref().map_or(0, Vec::len)
        );
        // SAFETY: only what `keep` wrote on this device gets past the sum.
        let cache = unsafe {
            device
                .wgpu_device()
                .create_pipeline_cache(&wgpu::PipelineCacheDescriptor {
                    label: None,
                    data: data.as_deref(),
                    fallback: true,
                })
        };
        Some(Self {
            cache,
            file,
            fresh: AtomicUsize::new(0),
        })
    }

    pub(crate) fn made(&self) {
        self.fresh.fetch_add(1, Ordering::Relaxed);
    }

    /// Writes the file if there is anything new, on a thread of its own.
    pub(crate) fn keep(&self) {
        let _ = fs::remove_file(trial(&self.file));
        if self.fresh.swap(0, Ordering::Relaxed) == 0 {
            return;
        }
        let (cache, file) = (self.cache.clone(), self.file.clone());
        let write = move || {
            let Some(mut data) = cache.get_data() else {
                return;
            };
            data.extend(sum(&data));
            let part = file.with_extension("part");
            if fs::write(&part, &data).is_ok() {
                let _ = fs::rename(&part, &file);
            }
        };
        let _ = std::thread::Builder::new()
            .name("pipelines".into())
            .spawn(write);
    }
}
