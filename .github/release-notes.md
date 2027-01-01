<!-- SPDX-License-Identifier: Apache-2.0 -->
Arcade golf in 3D with real ball physics. No accounts, no ads, no purchases. This is an early version: one 18-hole course in the game and more to fetch, ten golfers, and play with a launch monitor.

| System | Download |
| --- | --- |
| Windows 10 and 11 | [Setup](https://github.com/ericcurtin/fairwhirl/releases/download/vVERSION/fairwhirl-windows-x86_64-setup.exe) · [for ARM processors](https://github.com/ericcurtin/fairwhirl/releases/download/vVERSION/fairwhirl-windows-arm64-setup.exe) |
| Mac with M1 or later | [Disk image](https://github.com/ericcurtin/fairwhirl/releases/download/vVERSION/fairwhirl-macos-arm64.dmg) |
| Linux | [AppImage](https://github.com/ericcurtin/fairwhirl/releases/download/vVERSION/fairwhirl-linux-x86_64.AppImage) · [for ARM processors](https://github.com/ericcurtin/fairwhirl/releases/download/vVERSION/fairwhirl-linux-arm64.AppImage) |
| Android 9 and later | [APK](https://github.com/ericcurtin/fairwhirl/releases/download/vVERSION/fairwhirl-android.apk) |
| iPhone and iPad | [Unsigned app](https://github.com/ericcurtin/fairwhirl/releases/download/vVERSION/fairwhirl-ios-unsigned.ipa), cannot be installed directly |

**[The manual](https://github.com/ericcurtin/fairwhirl/blob/vVERSION/docs/manual.md)** says how to play. **[How to install, update and remove it](https://github.com/ericcurtin/fairwhirl/blob/vVERSION/docs/install.md).** The files are not signed with a paid certificate, so most systems warn you the first time. Your players and records stay when you update. On Android, version 0.1.0 has to be removed first, which deletes its players.

**Updates by itself.** The game gets newer versions on its own on Windows, Linux, Android and Mac: it fetches only what has changed (from 0.1.43 on usually about 3 MB, on Linux about 29 MB; more when pictures or models are new), never during a round, and goes back to the old version if the new one does not start. If yours is older than 0.1.39, or 0.1.40 on Android, or 0.1.42 on a Mac, install it by hand one last time. The first time Android asks whether the game may install updates, and closes the game after it. Settings has "Ask me", "Off" and "Check now". The check asks GitHub for the newest version and sends nothing else. It was tried with a test server on Linux, on GitHub's Windows computers and in an Android 16 emulator; nobody has tried it on a phone, on a Mac or on a Windows computer at home yet. An iPhone or iPad only says when there is a new version.

**More courses, fetched in the game.** "Courses" on the first page, or "More courses" after "Play golf": press "Get", and once it is there you can play it without a network. There are fourteen so far, from Pebbly Beach and the Auld Course at St Andrew to Augustus National and Sawgrace, made from open data about real land; the page of each course names its sources. Porto Velara stays in the game. If the connection breaks, the rest comes later, and "Delete" makes room again. Tried on Linux only; how fast these courses run on a phone has not been measured yet.

**Phones are held upright now.** Everything has its place for one thumb. With a launch monitor the picture turns sideways for the whole round, and tablets turn as you hold them. "Screen" under Settings > Picture sets it by hand. Tried in pictures only; how fast it runs upright has not been measured on a phone yet.

**New controls.** Pull down a meter for power and flick back up through the ball; a slanted flick bends the shot. Hold at the bottom until the meter turns red for a power boost, and swipe while the ball is in the air to give it spin. Aim with a sideways drag. On a controller the left stick swings now; the old layout and a three-click swing are in the settings. The [manual](https://github.com/ericcurtin/fairwhirl/blob/vVERSION/docs/manual.md) explains it all. Scores on screen start a new book, because spin in the air makes them lower; the old marks stay visible.

**Also new since 0.1.30.** Medals and levels come together on one card after the hole, long rolls take less time, "Perfect!" is rarer, and with less swing help a crooked shot misses wider. "Relaxed" plays as before. Whoever you pick on the first page is seen whole beside the card. A first round is three holes from the front tees.

**With a launch monitor you now play through your own eyes.** The view looks down the line from the ball, one smooth move follows your shot until it lies still, and the numbers can be read from across the room. A ball you hit while the last one is still rolling counts too. In a group some can play with real balls and others on the screen. "Camera with sensor" in the settings brings the old view back. Tried with made-up shots only, not with a real monitor yet.

**Juno has moves of her own.** She proves where the ball lies, needs a bigger error bar, does sums in the air and reads a green with her putter as a spirit level. Crappy blows the whistle over his own long shots.

**Every number of your launch monitor.** Angle of attack, face to path, back and side spin, the times and the tempo of your swing, and what other monitors send of the club: after the shot, on the monitor page and over time for each club. You choose which numbers stand on the screen. "≈" is estimated, "-" was not measured. From now on every real shot is kept with all its values.

**Shot tips.** After a full shot with a real club that did not go well, the game says what happened, why, and one thing to try. It uses only what your monitor measured, stays with one fault until it is gone, and keeps quiet after good shots. "Shot tips" in the settings turns it off. Tried with made-up shots only, not with a real monitor yet.

**The range is a place of its own.** "Practice" on the first page, then "The range", leads to a field above the bay with seven flags from 50 to 250 yards. Choose a flag, light and wind; after each ball you see how far it lies from the flag. The balls stay: the last ten show how they flew, all show where they came down, an oval shows how far apart those of one club lie, and beside it stand its averages. The pause page lists every ball: take out the one that slipped, or save them all as a table. The camera can stay at the ball, and from there you walk straight to the first tee. It has not been measured on a phone yet.

**Know your clubs.** On the range the game takes you through your bag, five balls with each club. Then you see how far each one goes, where two do the same and where a distance is missing: as a list, from above, from the side, two clubs beside each other, and week by week. With real balls the caddie goes by your own distances. Clubs you do not carry can be left out, in three bags. Tried with made-up shots only, not with a real monitor yet.

**Your rules.** One page for everything a round can be played by: who plays next, a clock for each shot, where a hole ends, the flag from Thursday to Sunday, wind, hard or soft ground, mulligans, and no help at all. Putts can be added from distances you choose, given from 2 to 20 feet with a ring on the green, or counted by yourself. Play only the short holes, only the long ones, or those you pick. With real balls it was tried with made-up shots only.

**Rings and fairways to aim at.** On the range you can paint a ring at any distance from 30 to 280 yards or metres, or a fairway as wide as you like, and see how many balls were good. The ring can move by itself after so many balls. From above you see the whole field, with the balls of each club in its colour. With real balls it was tried with made-up shots only.

**Four small games on the range.** "Games" on the first page: hit the painted rings, sink the boats before the time is up, come closest to the pin, or hit the longest drive. For one to four people, with real clubs or on the screen, each game easy, medium or hard and with your own best marks. With real balls they were tried with made-up shots only.

**Places to practise.** "Practice" on the first page now has the range, a green to chip and putt, and four drills with points: approach shots, the scoring zone, around the green and putts. Wherever you practise, ball and flag go where you like: from above with a press, or by distance, ground and part of the green on the pause page. With real balls it was tried with made-up shots only.

**Help for real balls.** For whoever has only just begun: less curve, a little more power, putts pulled straight, and rough and sand that cost less. Each player has their own, it is off until you want it, a ball with help is marked and sets no record. One switch takes all help away from everybody. Tried with made-up shots only.

**Your line, where you stand.** With a launch monitor the line of the ball can be moved to a side of the screen, for whoever does not stand before its middle. Tried in pictures only.

**Auto-putt with a launch monitor.** Whoever hits real balls now starts with auto-putt: the hole ends on the green and the putts are added by the distance to the hole. On the screen everybody still putts. Both can be changed for each player and stay as chosen.

**Somebody to beat.** On the course page "Against nobody" changes to one of the other golfers: hole against hole, by your rules, about as strong as you are, with a few words between the two of you. After each hole your rival comes over and shows what they think of it, and after the last one you meet hands. Level at the end? A play-off: the next hole won wins the match. Two players on one device can play against each other as well. It has not been measured on a phone yet.

**Rounds are kept.** If the game is closed in the middle of a round, also by the phone, the first page offers to carry on, ball for ball.

**Real putts roll differently.** With a launch monitor a putt now slides before it rolls, as measured putts do, so most of them stop shorter than before: the old way was too kind. The length no longer jumps with a small change of spin. Putts on screen are as before.

**Up to eight can play together now, and for more than strokes.** Stableford counts points for each hole, skins go to the best score alone on it. Two to four teams with a name and a colour of their own play best ball. On par 3s the nearest to the pin can be measured, on par 5s the longest drive, and if you like there are points at stake, never money. It is all behind "Playing together" on the course page, for two or more people, on the screen, with real balls or mixed. Tried with made-up balls only, not with eight people yet.

**A cup of your own.** The Seven Lanterns Cup on the first page: three days of nine holes against 23 others who play about as well as you. The board moves with every hole, after two days the lower half goes home, and if somebody is level with you at the end there is a play-off. Play a day whenever you like, or only the last one. Whoever of the golfers stands next to you plays beside you on the last day. Tried on the screen only, not with a real monitor yet.

**Seven more golfers.** Odalys Brightwater steered a ferry for forty-one years. She hits it low and straight, and nobody gets out of trouble better. Pim Aldervink mends clocks and swings like one, until he stands on a green. Xiulan Fei is seventy-two, grows tea, and pours the ball down the middle. Marisol Quintanar comes from the wrestling ring and turns once all the way round with every full shot. Ignatius Vell makes the ball vanish and come out by the flag. Liger Goods says nine words a round and is best when the lie is bad and the putt has to go in. Cory Gilroy drives it a very long way and tells you how it felt. The two have been rivals for years, and it shows when they play each other. All are on the page Golfer, for everybody and from the start, with two outfits each and words for a match against any of the others. Looked at on a Linux computer only, not yet on a phone.

**Known faults**

- **Android:** our goal is never less than 30 pictures a second, and it is not reached yet. A build of the evening of 27 December was measured on a Redmi 13, the only phone we have, over three whole holes, sideways and with the plainest picture. The first seconds after the start are the worst: by the game's own clock 20 to 50 late pictures, single ones of up to about a second. Loading a hole stutters: 12 to 23 late pictures, the longest 184 thousandths of a second. The start and the loading have been cut into smaller steps since, which has not been measured on a phone yet. In play one hole ran without a single late picture, the other two had four and six, the longest 67 thousandths. Once, with an older build, Android closed the game while it started, right after installing, because memory was short. This exact version has not been run on a phone. On phones with PowerVR graphics the game probably ended at its first picture until now; that is repaired, but only tried in an emulator. Devices whose graphics driver allows few buffers used to stop while loading; now the game draws there too, with simpler light on the weakest. If the graphics fail, the game says so before it closes.
- **Golfers:** in a few moves a wrist still bends too far or a hand gets lost in hair and clothes, most of all when Crappy Gilmoor loses his temper. In a high kick a little skin can show through a skirt. We are working on this now.
- **Launch monitor:** the club is a guess from the measured numbers, and neighbouring clubs are often hard to tell apart. Correct it after the shot if it matters to you.
- **Windows laptops with two graphics chips:** the picture could run at half speed. The game now notices this and goes round it, but that has not been tried on such a laptop yet. If it still looks jerky, switch off "Wait for the screen" in the settings.

**Not tried by anybody yet:** playing on a Mac, on an iPhone or iPad, on Linux or Windows with an ARM processor, and with a game controller. The Approach R10 has worked with real balls on a Windows laptop; how exact it is was not checked. The other launch monitors were tested with recorded or made-up data only.

What changed: see the [list of commits](https://github.com/ericcurtin/fairwhirl/commits/vVERSION).
