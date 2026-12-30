<!-- SPDX-License-Identifier: Apache-2.0 -->
# Install Fairwhirl

Each link always gets the newest version. The files have 180 to 300 MB. How to play is in [the manual](manual.md).

| You have | Download |
| --- | --- |
| A Windows PC (most of them) | [fairwhirl-windows-x86_64-setup.exe](https://github.com/ericcurtin/fairwhirl/releases/latest/download/fairwhirl-windows-x86_64-setup.exe) |
| A Windows PC with an ARM processor | [fairwhirl-windows-arm64-setup.exe](https://github.com/ericcurtin/fairwhirl/releases/latest/download/fairwhirl-windows-arm64-setup.exe) |
| A Mac with an M1 chip or later | [fairwhirl-macos-arm64.dmg](https://github.com/ericcurtin/fairwhirl/releases/latest/download/fairwhirl-macos-arm64.dmg) |
| Linux on an Intel or AMD processor | [fairwhirl-linux-x86_64.AppImage](https://github.com/ericcurtin/fairwhirl/releases/latest/download/fairwhirl-linux-x86_64.AppImage) |
| Linux on an ARM processor | [fairwhirl-linux-arm64.AppImage](https://github.com/ericcurtin/fairwhirl/releases/latest/download/fairwhirl-linux-arm64.AppImage) |
| An Android phone or tablet | [fairwhirl-android.apk](https://github.com/ericcurtin/fairwhirl/releases/latest/download/fairwhirl-android.apk) |
| An iPhone or iPad | [fairwhirl-ios-unsigned.ipa](https://github.com/ericcurtin/fairwhirl/releases/latest/download/fairwhirl-ios-unsigned.ipa), read [this](#iphone-and-ipad) first |

The game is not signed with a paid certificate, so most systems warn you the first time. The steps below say what you will see. Only go past a warning for a file from [this project's releases](https://github.com/ericcurtin/fairwhirl/releases).

**Your players and records are safe.** They are kept apart from the game. Updating or removing it does not touch them, except on phones, where removing an app removes its data.

## Updates

On Windows, Linux, Mac and Android the game updates itself. While you are in the menus it looks for a newer version, fetches only what is new (usually 15 to 30 MB) and says **New version ready**. The next start changes over. Nothing happens during a round. If the new version does not get as far as the title, the old one comes back by itself.

- **Settings > Comfort > Updates:** **Automatic**, **Ask me** or **Off**. The button below looks at once.
- **What is sent:** nothing but the request for the file. There is no account, no number for you or your computer, and nobody counts. As with every download, GitHub sees your internet address.
- **What is checked:** each version has a list signed with our own key, and every byte is compared with it before it is used. An older version is never taken.
- **Your version has no such setting?** Then it is too old for this. Install the newest one once by hand.
- **On Android** the new version comes when you leave the game with no round open. The first time you have to allow it: choose **Settings > Comfort > Install it now** in the game, then **Settings** in the question of the phone, switch on **Allow from this source** and go back. The game closes, open it again. From Android 12 on it should not ask again; older phones and some makers ask every time. **Only on Wi-Fi** is on at first. An older version cannot come back by itself there, because Android does not allow it.
- **On a Mac** the app has to be in **Applications** (or another folder of yours), not in the opened disk image or the Downloads folder. If a new version fails twice before the title, the old one comes back at the next start.
- **On iPhone and iPad** the game only says that there is a new version, because Apple does not let an app replace itself. Install it as described [below](#iphone-and-ipad).

## Windows

Windows 10 or 11. Which file? Open **Settings > System > About** and read **System type**. If it says "ARM-based processor", take the ARM file. Otherwise take the first one.

1. Open the downloaded file. If the browser says it is not commonly downloaded, choose **Keep**.
2. A blue window may say **Windows protected your PC**. Choose **More info**, then **Run anyway**.
3. Choose **Install**, then **Finish**. The game starts, and is in the Start menu from now on.

You do not need administrator rights.

- **Update:** by itself, see [above](#updates). Or download and open the newest file, it replaces the old version.
- **Remove:** **Settings > Apps > Installed apps > Fairwhirl > Uninstall**.
- **Players and records:** `%APPDATA%\Fairwhirl`. Delete that folder too if you want nothing left.
- **You had the .zip of version 0.1.0:** install as above, your players are still there. Then delete the unpacked folder.

*Tried:* installing, updating and removing on Windows runs by itself for every version, for both processors. The clicks and warnings above have not been checked by hand yet. An earlier version was played on Windows 11 with an Intel or AMD processor. Nobody has played it on ARM.

## Mac

A Mac with Apple silicon (M1 or later) and macOS 13 or later. Look at **Apple menu > About This Mac**: it must say "Chip Apple M...". Macs with an Intel processor are not supported.

1. Open the downloaded file and drag **Fairwhirl** onto **Applications**.
2. Open Fairwhirl from Applications. macOS says it could not verify the app. Choose **Done**.
3. Open **System Settings > Privacy & Security**, scroll down and choose **Open Anyway**. Confirm it. This is needed once for each version.

- **Update:** by itself, see [above](#updates). Or download the newest file, drag it onto **Applications** again and choose **Replace**.
- **Remove:** drag Fairwhirl from Applications to the Bin.
- **Players and records:** `~/Library/Application Support/Fairwhirl`.

*Tried:* the app is copied out of the file and started for its help text for every version. The warnings are described from [Apple's own page](https://support.apple.com/en-us/102445). Nobody has played the game on a Mac yet. The update by itself was tried with a small stand-in app on a real Mac, for every version, not with the game. The Mac may ask again whether Fairwhirl may use Bluetooth after an update.

## Linux

For a desktop from 2024 or later, such as Ubuntu 24.04, Fedora 40 or Debian 13, with a graphics driver for Vulkan. `uname -m` tells the processor: `x86_64` or `aarch64` (ARM).

1. Right-click the downloaded file, choose **Properties** and allow it to run as a program ("Executable as Program" or "Is executable").
2. Double-click it.

That is all: it is one file and installs nothing. If it does not start, open a terminal in its folder and run:

```sh
chmod +x fairwhirl-linux-*.AppImage
./fairwhirl-linux-*.AppImage --appimage-extract-and-run
```

The last word is only needed on systems without FUSE.

- **Update:** by itself, see [above](#updates). The file keeps its name and place, so it has to be in a folder you may write to. Or replace the file with the newest one.
- **Remove:** delete the file.
- **Players and records:** `~/.local/share/fairwhirl`.

*Tried:* the file starts on a desktop with FUSE 3 only, and with the last word where there is no FUSE. It starts for its help text for every version, on both processors. The game itself was played and filmed on an Intel or AMD computer. On ARM only a script has played it, whole holes long.

## Android

Android 9 or later, a 64-bit ARM phone (nearly all are) with Vulkan graphics (most phones since 2018). **It is early days:** on a Redmi 13, the only phone we have, it runs with a plain picture, mostly at 30 pictures a second when held sideways. Once Android closed it right after installing, because memory was short. If that happens, open it again.

1. Open the link on the phone and open the downloaded file.
2. The phone asks whether the browser may install apps. Choose **Settings**, switch on **Allow from this source** and go back.
3. Choose **Install**. Play Protect may say it does not know the developer: choose **More details**, then **Install anyway**.

- **Update:** by itself, see [above](#updates). Or open the newest file and choose **Update**. Your players stay.
- **You have version 0.1.0:** it has another key, so the phone refuses the update. Remove 0.1.0 first. **That deletes its players and records.** It is needed only this once.
- **Remove:** hold the icon and choose **Uninstall**. This deletes your players and records too.

*Tried:* the update by itself, in a simulated phone with Android 14 and one with Android 16, not on a real one. Many versions were installed over each other on one phone, from a computer. The clicks above have not been checked by hand, and the words differ from phone to phone.

## iPhone and iPad

**There is no simple way yet.** Apple only lets a phone install apps that are signed for it, and this file is not signed. What works in principle, with iOS 16 or later:

- You need a computer, an Apple account and a program that signs the file for your own device, such as [AltStore](https://altstore.io) or [Sideloadly](https://sideloadly.io). These are not ours. Follow their instructions and choose `fairwhirl-ios-unsigned.ipa`.
- With a free Apple account the app stops after 7 days and has to be signed again. With a paid developer account it lasts a year.
- Signing it again over the old one keeps your players and records. Removing the app deletes them.

*Tried:* nothing. The app builds, but has never run on a device.

**Developers:** [fairwhirl-ios-simulator.zip](https://github.com/ericcurtin/fairwhirl/releases/latest/download/fairwhirl-ios-simulator.zip) is for the simulator on a Mac with Apple silicon. Unpack it, then:

```sh
xcrun simctl install booted Fairwhirl.app
xcrun simctl launch booted io.github.ericcurtin.fairwhirl
```

This has not been tried either.

## Launch monitor

You do not need one to play. If you have one, start the game, choose **Launch monitor** and pick yours. An Approach R10 has to be paired with the computer once: see [Launch monitors](sensors.md) for this and for every other device.

## If something goes wrong

- **It does not start, or the picture is wrong:** update the driver of your graphics card. The game needs Vulkan, DirectX 12 or Metal.
- **It is slow:** choose a lower **Picture** quality in the settings.
- **Is the download whole?** `SHA256SUMS.txt` in each release lists the checksums.
- **Tell us:** [open an issue](https://github.com/ericcurtin/fairwhirl/issues) with your system and the version number from the title screen.
