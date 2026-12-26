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

- **Android:** tried on one phone only, a Redmi 13. Version 0.1.7 reaches about 30 frames a second on average there on hole 1, with the plainest picture, which the game chooses by itself, but the frames come unevenly: about a third of them stay on the screen too long, and the slowest take 45 to 78 thousandths of a second instead of 33. You can see that as a slight stutter. After the start the screen is black for about 4 seconds, the loading picture follows, and the title takes 15 to 20 seconds. Other holes were measured with test versions only.
- **Golfers:** Crappy Gilmoor crouches at the ball with his hands almost in his lap, which looks wrong. In some moves of all golfers an arm goes through the body or a wrist bends too far. The caddie and the bag are often cut off by the edge of the picture. We are working on this now.
- **Launch monitor:** the club is a guess from the measured numbers, and neighbouring clubs are often hard to tell apart. Correct it after the shot if it matters to you.
- **Windows laptops with two graphics chips:** the picture could run at half speed. The game now notices this and goes round it, but that has not been tried on such a laptop yet. If it still looks jerky, switch off "Wait for the screen" in the settings.

**Not tried by anybody yet:** playing on a Mac, on an iPhone or iPad, on Linux or Windows with an ARM processor, and with a game controller. The Approach R10 has worked with real balls on a Windows laptop; how exact it is was not checked. The other launch monitors were tested with recorded or made-up data only.

What changed: see the [list of commits](https://github.com/ericcurtin/fairwhirl/commits/vVERSION).
