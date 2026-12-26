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

- **Android:** this version has not been run on a phone. Version 0.1.7 was tried on a Redmi 13, the only phone we have: about 30 frames a second on average on hole 1 with the plainest picture, but uneven. About a third of the frames stay on the screen too long, which you can see as a slight stutter. There the screen was black for about 4 seconds after the start and the title took 15 to 20 seconds. The start picture now comes at once; a test build with the same start picture showed that on this phone, this version has not been tried.
- **Golfers:** Crappy Gilmoor stands at the ball like a golfer now, but he still sinks in his swing, and the front of his jersey stands off stiffly there. In some moves of all golfers an arm goes through the body or a wrist bends too far. The caddie and the bag now stand whole in the picture at the ball; for half a second the edge still cuts him as he walks out. We are working on this now.
- **Launch monitor:** the club is a guess from the measured numbers, and neighbouring clubs are often hard to tell apart. Correct it after the shot if it matters to you.
- **Windows laptops with two graphics chips:** the picture could run at half speed. The game now notices this and goes round it, but that has not been tried on such a laptop yet. If it still looks jerky, switch off "Wait for the screen" in the settings.

**Not tried by anybody yet:** playing on a Mac, on an iPhone or iPad, on Linux or Windows with an ARM processor, and with a game controller. The Approach R10 has worked with real balls on a Windows laptop; how exact it is was not checked. The other launch monitors were tested with recorded or made-up data only.

What changed: see the [list of commits](https://github.com/ericcurtin/fairwhirl/commits/vVERSION).
