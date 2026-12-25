# Changed copies of other people's crates

`bevy_shader` is version 0.20.1 from https://github.com/bevyengine/bevy (MIT OR Apache-2.0, licence texts inside), with one file changed, `src/shader_cache.rs`:

- shader variants are composed on several threads instead of one after another, which was most of the time it took to start;
- composed variants are kept in a folder for the next start (`keep_composed_in`).

It goes when Bevy does this itself. Its tests: `cargo test --manifest-path vendor/bevy_shader/Cargo.toml`.
