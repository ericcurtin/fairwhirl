<!-- SPDX-License-Identifier: Apache-2.0 -->
Arcade golf in 3D with real ball physics. No accounts, no ads, no purchases. This is an early version: one 18-hole course, three golfers, and play with a launch monitor.

| System | Download |
| --- | --- |
| Windows 10 and 11 | [Setup](https://github.com/ericcurtin/fairwhirl/releases/download/vVERSION/fairwhirl-windows-x86_64-setup.exe) · [for ARM processors](https://github.com/ericcurtin/fairwhirl/releases/download/vVERSION/fairwhirl-windows-arm64-setup.exe) |
| Mac with M1 or later | [Disk image](https://github.com/ericcurtin/fairwhirl/releases/download/vVERSION/fairwhirl-macos-arm64.dmg) |
| Linux | [AppImage](https://github.com/ericcurtin/fairwhirl/releases/download/vVERSION/fairwhirl-linux-x86_64.AppImage) · [for ARM processors](https://github.com/ericcurtin/fairwhirl/releases/download/vVERSION/fairwhirl-linux-arm64.AppImage) |
| Android 9 and later | [APK](https://github.com/ericcurtin/fairwhirl/releases/download/vVERSION/fairwhirl-android.apk) |
| iPhone and iPad | [Unsigned app](https://github.com/ericcurtin/fairwhirl/releases/download/vVERSION/fairwhirl-ios-unsigned.ipa), cannot be installed directly |

**[How to install, update and remove it](https://github.com/ericcurtin/fairwhirl/blob/vVERSION/docs/install.md).** The files are not signed with a paid certificate, so most systems warn you the first time. Your players and records stay when you update. On Android, version 0.1.0 has to be removed first, which deletes its players.

**Known faults**

- **Android:** far too slow still. The only phone tried, a Redmi 13, reached 6 to 10 frames a second with 0.1.1, and the world stayed black after the start. The cause of the black world is found and repaired, but the repair has only been tried on a computer so far.
- **Golfers:** an arm can go through the body or the clothes in some moves.
- **Launch monitor:** the game still counts the club you chose on the screen, so choose the one you hit.
- **Windows laptops with two graphics chips:** the picture could run at half speed. The game now notices this and goes round it, but that has not been tried on such a laptop yet. If it still looks jerky, switch off "Wait for the screen" in the settings.

**Not tried by anybody yet:** playing on a Mac, on an iPhone or iPad, on Linux or Windows with an ARM processor, and with a game controller. The Approach R10 has worked with real balls on a Windows laptop; how exact it is was not checked. The other launch monitors were tested with recorded or made-up data only.

What changed: see the [list of commits](https://github.com/ericcurtin/fairwhirl/commits/vVERSION).
