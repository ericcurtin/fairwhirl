# Changed copies of other people's crates

All are version 0.20.1 from https://github.com/bevyengine/bevy (MIT OR Apache-2.0, licence texts inside). Every file has a licence line on top. They go when Bevy does these things itself.

`bevy_shader`, changed in `src/shader_cache.rs`, new `src/finished.rs` and `src/cost.rs`:

- shader variants are composed on several threads instead of one after another, which was most of the time it took to start;
- composed variants are kept in a folder for the next start (`keep_composed_in`);
- stages that were turned into SPIR-V while packing are taken from there (`finished`, see `crates/game/shaders.txt` and `cargo xtask shaders`). Their key covers every source and setting that goes into a stage, so a wrong one is never used, only a missing one made as before;
- counts what preparing shaders costs (`cost`);
- `take_modules` hands out the parsed shaders once nothing waits for them, 120 MB of the phone after a change of the quality.

`bevy_render`, changed in `src/render_resource/pipeline_cache.rs` and `src/slab_allocator.rs`, new `src/render_resource/kept.rs`:

- what the driver makes of the shaders is kept in a file for the next start, one for each graphics card and driver, with a checksum, and thrown away when a start with it did not get through;
- finished stages go to Vulkan as they are;
- `PipelineCache::drop_modules` lets the parsed shaders go. Our wgpu does not hold them in its pipelines either;
- `src/slab_allocator.rs`: the list of what is in a buffer for shapes takes 0.12 MB and not 4;
- new `src/texture/slices.rs`, used in `src/texture/gpu_image.rs`: with a limit of bytes per frame a picture over 1 MB goes to the graphics card in slices;
- `PrepareNextFrameAssets::waiting` in `src/render_asset.rs` tells how many wait;
- `WgpuSettings::fit` lets the game take less than the graphics card offers, once it is known;
- `Slim` in `src/view/mod.rs`: a camera that draws straight to its output gets no pictures of its own, and samples that nobody keeps stay inside the graphics card;
- `SurfaceData::surface` in `src/view/window/mod.rs` gives the surface of the window to the game.

`bevy_text`, changed in `src/font_atlas.rs`:

- the empty picture for letters of a new size is made at once and not byte by byte, which took three quarters of the time of a new page's letters;
- small letters, and the first of the middle ones, get a picture of 256 by 256 dots and not 512;
- its replacement font is left out, also with the feature `default_font`, and the tests that need it do not build. The game brings its own.

Tests: `cargo test --manifest-path vendor/bevy_shader/Cargo.toml`.
