# Changed copies of other people's crates

Both are version 0.20.1 from https://github.com/bevyengine/bevy (MIT OR Apache-2.0, licence texts inside). Every file has a licence line on top. They go when Bevy does these things itself.

`bevy_shader`, with one file changed, `src/shader_cache.rs`:

- shader variants are composed on several threads instead of one after another, which was most of the time it took to start;
- composed variants are kept in a folder for the next start (`keep_composed_in`).

`bevy_render`, not changed yet.

Tests: `cargo test --manifest-path vendor/bevy_shader/Cargo.toml`.
