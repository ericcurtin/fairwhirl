# Making a course

A course is a folder. You draw the shapes, bring the heights and correct a few text files; the tool guesses the rest, checks it and packs it into the one file that players get.

```
my-course/
  course.toml             name, version, size, sources and licences
  shapes.svg              the drawing
  heights/heights.toml    how the height files are to be read
  heights/inner.raw       heights of the property
  heights/outer.raw       heights of the land around it (optional)
  holes.toml              tees, line of play, greens, pins, par (made by the tool, corrected by you)
  game.toml               names, tips, sky, wind, people (optional)
  plants.csv              trees and bushes (optional)
  buildings.csv           houses and set pieces (optional)
```

Everything is in metres, east and north of the middle of the property. Headings are degrees from north, clockwise. The sea is height 0.

## With the OPCD workflow

The first steps are the same: heights from QGIS as a square of 4097 points with 16 bits, and a drawing in Inkscape with one layer for each hole. Use the same two files here. After that the ways part: tees, pins and the card for this game are in `holes.toml`, and nothing is read from or written for other programs. We have not tried the other way round yet, so we do not promise that a folder made here goes through those tools.

## course.toml

```toml
format = 1
id = "my-course"          # small letters, digits and -
name = "My Course"
version = 1               # one more with every change that players get
setting = "Coast"         # Coast, Links, Parkland, Desert, Alpine, Island, Autumn, Lava, Heath or Lakes
size = [2048.0, 2048.0]   # of the drawing and the inner heights, east and north

[colours]                 # fills of your own
"#efe3c2" = "beach"

[[source]]                # at least one
what = "heights"
author = "..."
licence = "CC0-1.0"
```

## shapes.svg

One millimetre is one metre: a property of 2048 m is a page of 2048 mm. The top is north.

- Layers `Hole01` to `Hole18` with the tees, fairways, green and bunkers of each hole, `Hole98` for paths, `Hole99` for all else.
- Only closed shapes with a fill count. A path is drawn as a ribbon, not as a line.
- Fills: tee `#A0E5B8`, green `#BCE5A4`, fairway `#43E561`, semi rough `#36B74D`, rough `#278438`, deep rough and woods `#164B20`, bunker `#E5E5AA`, water `#0000C0`, path `#BEBEBB`, not needed `#FCA328`.
- The sea is one large shape up to the edge of the page.
- Two holes may share a green or a tee: draw it once, in the layer of either.
- A shape with the name `boundary` is the edge of the course. Without one, a ball is out of bounds 85 m from the line of play (`beside` in `holes.toml`).

## heights/heights.toml

```toml
[inner]
file = "inner.raw"        # 16 bits, low byte first, the first row in the north
points = [4097, 4097]     # any number; half a metre from one to the next is best
size = [2048.0, 2048.0]
low = -30.0               # metres for 0
high = 120.0              # metres for 65535
```

`[outer]` is written the same way; every 8 m is enough, and 8 km across fills the view. `[[fine]]` pieces with a `middle = [east, north]` hold a green, a tee or a bunker every 25 cm.

## holes.toml

`cargo xtask course make FOLDER` writes what is missing and never changes what is there. To have something guessed again, take its line out.

```toml
[[hole]]
number = 1
par = 4
index = 11
tees = [[-133.7, 584.8], [-119.0, 607.5], [-101.0, 633.0]]   # back, middle, front
via = [[-5.8, 751.6]]                                        # where good shots end on the way
green = [97.9, 835.2]
pins = [[91.2, 832.6], [104.3, 835.6], [95.9, 842.7], [100.0, 827.6]]

[[water]]
at = [-60.5, 540.0]       # any point in it
level = 21.2
```

The length of a hole is measured from the tee over the points of `via` to the middle of the green.

## game.toml

```toml
scenery = [["Pine", 0.6], ["Oak", 0.4]]

[[hole]]
number = 1
name = "First Light"
tip = "Plenty of room on the right."
sky = "Day"                     # Day, Bright or Gold
wind = [2.5, 95.0]              # metres per second, and the heading it blows to
crowd = [[-120.0, 590.0, 16]]   # east, north, how many
```

## plants.csv and buildings.csv

`kind,east,north,height,turn,low`: `low` is 1 for what a ball does not notice. `model,east,north,turn,size`: `turn` is the heading of the front.

## Check, pack, play

```
cargo xtask course check FOLDER
cargo xtask course pack FOLDER my-course.fwcourse
FAIRWHIRL_COURSES=FOLDER-WITH-THE-FILE cargo run --release
```
