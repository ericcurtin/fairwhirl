<!-- SPDX-License-Identifier: Apache-2.0 -->
# Launch monitors

Fairwhirl can take real shots from a launch monitor. The real shot decides the result: there are no stat boosts.

**One device has measured real shots:** an Approach R10, in a round with real balls on a Windows 11 laptop. Nobody has compared its numbers with another monitor yet. Everything else was tested with synthetic data, or frames recorded by the authors of the drivers.

Fairwhirl is not affiliated with Garmin, FlightScope, Square Golf or ExPutt. Their names only say which device is meant.

| Sensor | How it connects | Status |
| --- | --- | --- |
| Garmin Approach R10 | Bluetooth, directly. Windows, macOS, Linux | Tested on hardware on Windows 11, accuracy not checked. macOS and Linux: not tried |
| Any monitor with a connector program for Open Connect v1 | The connector program sends shots over TCP, port 921 | Server tested on synthetic data. Monitors: expected through a connector |
| FlightScope Xi | Its own Wi-Fi network. All platforms | Tested on recorded data |
| FlightScope Mevo+, Mevo Gen2 | Its own Wi-Fi network. All platforms | Not tested here. Same driver as the Xi |
| Square Golf Omni | Bluetooth, directly. Windows, macOS, Linux | Tested on synthetic data |
| ExPutt RG (putting only) | Wi-Fi network. All platforms | Tested on synthetic data |
| Simulated monitor | Built in | For tests and demos |

"Tested on hardware" only appears here once somebody has done it.

## R10 on Windows 11

You need a PC with Bluetooth. No Garmin subscription is used or bypassed: Fairwhirl only reads the shots the R10 sends.

1. Charge the R10. On your phone, close the Garmin Golf app and switch Bluetooth off. The R10 talks to one device at a time.
2. Hold the R10's button until its light turns blue. It can now be paired.
3. On the PC open **Settings > Bluetooth & devices > Add device > Bluetooth** and choose **Approach R10**. This is needed once. If it is not listed, open **Bluetooth & devices > Devices**, set **Bluetooth devices discovery** to **Advanced** and try again.
4. Place the R10 on level ground 2 to 2.5 m (6 to 8 ft) behind the ball, pointing at the target.
5. In Fairwhirl choose **Garmin Approach R10**. The search takes about ten seconds. Set the tee distance to what you measured.
6. Wait for **Ready**, then hit. Take any club you like: the game need not be told.

If the R10 falls asleep, press its button. Fairwhirl finds it again without help.

| Message | What to do |
| --- | --- |
| No R10 found | Switch it on, close the phone app, check that it is paired |
| Only another Garmin device answers | Press the R10's button. If that does not help, switch Bluetooth off on Garmin watches nearby |
| Does not answer | Remove the R10 from the Bluetooth settings and pair it again |
| Not level | Level it. Fairwhirl wakes it again after ten seconds |

On Linux pair it with `bluetoothctl pair <address>` and `bluetoothctl trust <address>`. On macOS allow Bluetooth when asked.

The battery level is shown on Windows and Linux. The R10 library has no battery reading, so Fairwhirl asks the system for it. macOS shows none.

With an unmarked ball the R10 works out the spin itself, so Fairwhirl shows that spin as estimated.

## Open Connect

Many launch monitors have a connector program that sends its shots over Open Connect v1. Fairwhirl listens for them, so those programs should work unchanged.

1. Close every other golf program that takes shots this way. It uses the same port.
2. In Fairwhirl choose **Open Connect**. It waits on `127.0.0.1`, port 921.
3. Start the connector program and let it connect, with whatever name its button has.

- **Port in use:** Fairwhirl says so and offers a free port. Set the same port in the connector.
- **Linux and macOS:** ports below 1024 may need administrator rights. Use the port that Fairwhirl offers, for example 9210. Do not run the game as administrator.
- **Connector on another computer:** switch on network access. Anyone on your network can then send shots, because the protocol has no password. Leave it off otherwise.

Fairwhirl tells the connector the club it suggests, the hand and the distance to the flag, and answers every shot. Some connectors only get their monitor ready once they know the distance.

## What counts as a shot

- Practice swings, readings without a ball, impossible values and repeated messages are ignored, with the reason shown.
- Only the ball speed is required. Missing launch angle, direction, spin, axis or club speed are estimated from what was measured, and marked as estimated.
- Every shot has an id made from its number and values. A shot sent again, also after a reconnect, never counts twice.

## How a measured shot flies

Ball speed, launch angle, direction, spin and spin axis go into the flight as they were measured. Golfer, level, outfit, clubs, swing help and the spin control change nothing, and there is no luck: the same numbers on the same day give the same shot.

- **Air:** density comes from altitude, temperature and humidity. Wind is stronger higher up.
- **Lies:** a bad lie takes a fixed share, shown before the shot. First cut 3% of ball speed and 10% of spin, rough 10% and 35%, sand 20% and 20%, deep rough 24% and 55%. The setting has Realistic, Light (half) and Off.
- **Ground:** firmness changes bounce and run. Green speed is given in feet on the stimpmeter.
- **The day:** wind, temperature, altitude, humidity, ground, green speed and lies are on the Launch monitor page. The standard day is 24 °C (75 °F) at sea level with the wind of the course.

Checked against published averages from driver to pitching wedge, for tour players and amateurs (`crates/core/tests/published.rs`, with sources): carry within 4%, height within 3 yards, landing angle within 6 degrees, total distance within 3%. Tops, thin and fat shots, shanks, hooks, slices and shots with too little spin have tests too.

After each shot the screen shows carry, total, offline, ball speed, launch angle, direction, height, spin, spin axis and landing angle, and club speed, smash, path and face when the monitor sends them. Estimated values are marked ≈. **Mulligan** (or the M key) takes a shot back.

After a ball in the water you play on from where it crossed. **Drop past the water** (or the X key) takes you to the far side instead, for the same penalty, and a second press brings you back.

Once the game has seen a few of your shots, the course page says which tees suit your carries. You choose.

## Which club

A monitor sees the ball, not the club, and nothing about the shot depends on the club on the screen. The game suggests one, as advice only.

After the shot it says which club that probably was, worked out from ball speed, launch angle, spin and club speed. Neighbouring clubs give nearly the same numbers, so this is a guess. The arrows beside it (or the up and down keys) put it right, the tick confirms it. A club you picked by hand counts as confirmed, unless the numbers cannot be its.

Numbers for each club are only kept for shots with a confirmed or unmistakable club. All others appear under **Any club**. A slow, low ball on the green is a putt, without being told.

## Phones and tablets

| | Android | iPhone, iPad |
| --- | --- | --- |
| R10, Square Omni | Not yet | Not yet |
| FlightScope, ExPutt, Open Connect | Compiles, not tried | Compiles, not tried |

What the R10 needs:

- **Android:** the library uses `btleplug` 0.11, which needs its Java part built into the app, a start call from the activity, and the `BLUETOOTH_SCAN` and `BLUETOOTH_CONNECT` permissions asked for at run time. Pairing should happen in the Android settings.
- **iPhone:** `btleplug` supports iOS. The app needs `NSBluetoothAlwaysUsageDescription` in its `Info.plist`, and iOS asks for pairing on the first protected read. The library itself is not tested there.
- **Both:** a wrapper that implements the library's `Transport` trait with the system's own Bluetooth calls would also do. The protocol part has no platform code.

Local network use on iPhone also needs `NSLocalNetworkUsageDescription`. On Android the game must keep using a Wi-Fi network without internet, or a monitor's own network is dropped.

## Later: the phone as a club

A plan, not built. The phone reads its gyroscope and accelerometer at 100 Hz or more while it is held like a club.

1. Hold still at address for half a second. This sets the zero.
2. Swing. The peak turn rate times the club's length gives the club speed. Path and face come from the turn about the other two axes at the lowest point.
3. The game turns that into a shot with the same estimates as for a monitor. Every value except the timing is marked as estimated.

It fits the existing `Driver` trait. On the same phone it reads the sensors directly. With a second screen it sends them over the local network, after pairing with a code. It needs a strap warning and a speed limit. It must never be called a launch monitor.

## Other monitors we looked at

| Project | Why it is not built in |
| --- | --- |
| `flightrelay` over the network | Used here only to run the drivers above. `flighthook`, the program that speaks it, can also send Open Connect |
| `trakr` (SkyTrak) | Its licence forbids commercial use, so it cannot be part of an Apache-2.0 game |
| Open source connector for the Rapsodo MLM2PRO | GPL-3.0. Use it as a connector program |
| `thumbswing` (trackball) | Not a launch monitor, and Linux only |

## For developers

Building with the `r10` feature needs `protoc` (package `protobuf-compiler` or `protobuf`). The Bluetooth features have no effect on Android and iOS.
