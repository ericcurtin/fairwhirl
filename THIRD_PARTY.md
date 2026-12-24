# Third-party material

## Rust crates

Listed in `Cargo.lock`. `cargo deny check licenses` enforces the allowed licences in `deny.toml`. No GPL, LGPL or AGPL code is linked.

Launch monitor support:

- tenover 0.7.0, flightrelay 0.7.0, ironsight 0.10.1, allsquare 0.6.0, threeputt 0.3.0: Copyright 2026 Eric Thill, MIT OR Apache-2.0. Launch monitor protocols. Our tests also use frames and messages that ship with ironsight and threeputt for testing; none are copied into this repository.
- btleplug (MIT, Apache-2.0, BSD-3-Clause) and jni-utils (BSD-3-Clause): Bluetooth on Windows and macOS.
- zbus (MIT): Bluetooth on Linux.
- GSPro Open Connect v1: our own code, written from the public description at https://gsprogolf.com/GSProConnectV1.html.

## Assets

Assets are not in this repository. Each one is listed with its source, author, licence and sha256 in `assets.toml`. Only CC0 or self-made files are used.
