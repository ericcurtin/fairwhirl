<!-- SPDX-License-Identifier: Apache-2.0 -->
Fairwhirl is an arcade 3D golf game with real ball physics. No accounts, no ads, no purchases.

**This is an early test version.** One complete 18-hole course, three golfers, named players with their own records, and launch monitor play.

What nobody has tried yet:

- **Launch monitors:** no real device has been connected, the Garmin Approach R10 included. The drivers were tested with made-up and recorded data only.
- **Windows and macOS:** the program was only started for its help text. Graphics, sound and Bluetooth are untested there.
- **Linux on ARM:** the same.
- **Android and iPhone:** the apps build, but have never run on a phone.
- **Touch and controllers:** not tried on real hardware.
- **Sound:** nobody has judged it by ear.

It was played and filmed on Linux x86_64 with an integrated AMD graphics chip.

| System | File |
| --- | --- |
| Windows 10 and 11 | `windows-x86_64.zip`, or `windows-arm64.zip` for ARM |
| macOS on Apple silicon | `macos-arm64.zip` |
| Linux | `linux-x86_64.tar.gz` or `linux-arm64.tar.gz` |
| Android 9 and later, arm64 | `android-arm64.apk` |
| iPhone and iPad | `ios-arm64-unsigned.ipa`, to be signed with your own Apple account |
| iOS simulator | `ios-simulator-arm64.zip` |

Unpack the file and read `README.txt`. The programs are not signed, so Windows and macOS warn the first time.

`SHA256SUMS.txt` lists the checksums. See the README in the repository for what works and what is untested.
