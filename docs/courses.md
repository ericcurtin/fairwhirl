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

- Layers `Hole01` to `Hole18`, or to `Hole09` for a course of nine, with the tees, fairways, green and bunkers of each hole, `Hole98` for paths, `Hole99` for all else.
- Only closed shapes with a fill count. A path is drawn as a ribbon, not as a line.
- Fills: tee `#A0E5B8`, green `#BCE5A4`, fairway `#43E561`, semi rough `#36B74D`, rough `#278438`, deep rough and woods `#164B20`, bunker `#E5E5AA`, water `#0000C0`, path `#BEBEBB`, not needed `#FCA328`.
- Four kinds of ground have no fill of their own there. Name a fill for them under `[colours]`: `beach` is sand by the sea, `rock` is bare rock on the shore and in the sea, where a ball bounces as on a cliff, `surf` is white water where waves break, and `waste` is the ground past the rough: dry grass, sand or heather, as `game.toml` has it. Rocks get a little white water round them by themselves.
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

[look]                          # all optional: factors on red, green and blue of the pictures
fairway = [0.8, 0.84, 1.1]
rough = [0.8, 0.8, 1.15]
cover = [1.35, 1.05, 0.72]      # what is drawn as waste
path = [0.62, 0.68, 0.84]       # grey asphalt instead of gravel
rock = [0.8, 0.74, 0.66]
bands = 0.25                    # how strongly the rock is layered, 1 is usual
turf = 1.0                      # steep faces of bunkers and banks of streams are walls of stacked turf, as on a links
sea = [[0.03, 0.3, 0.31], [0.006, 0.055, 0.105]]   # shallow and deep
haze = [[0.95, 1.0, 1.03], 0.85]                   # colour, and how far one sees
ground = [["rock", "rock_grey"], ["scrub", "links"]]   # other pictures: rock, waste

[[hole]]
number = 1
name = "First Light"
tip = "Plenty of room on the right."
sky = "Day"                     # Day, Bright or Gold
sun = 262.0                     # where the sun stands, if it matters
wind = [2.5, 95.0]              # metres per second, and the heading it blows to
crowd = [[-120.0, 590.0, 16]]   # east, north, how many
```

## plants.csv and buildings.csv

`kind,east,north,height,turn,low`: `low` is 1 for what a ball does not notice. A letter behind the kind asks for one shape of it: `windcypress_b`. Trees that the wind has bent lean to the heading `turn` + 90. `model,east,north,turn,size`: `turn` is the heading of the front.

## Check, pack, play

```
cargo xtask course check FOLDER
cargo xtask course pack FOLDER my-course.fwcourse
FAIRWHIRL_COURSES=FOLDER-WITH-THE-FILE cargo run --release
```

`check` also lets the game draw the view from every tee as a phone does, and fails if one takes more than 275 thousand corners or 172 draws: phones have to keep 30 pictures a second. It needs the bundle for phones, `cargo xtask phone assets assets-small`, or `FAIRWHIRL_PHONE=FOLDER`, and `FAIRWHIRL_ALL`, see below. Mostly it is the houses: leave out those that nobody sees, and take models that have a light copy for far away (`NAME_lod1.glb`).

## What players get

`course pack` writes the land alone, enough to try a course with all models in the bundle. Players have only the bundle of the game, so their file also holds every model and picture that is not in it: plants, houses, ground, far pictures.

```
export FAIRWHIRL_ALL=FOLDER-WITH-ALL-MODELS FAIRWHIRL_PHONE=assets-small
cargo xtask course whole my-course.fwcourse OUT
```

That makes `ID-VERSION.fwcourse` for computers and `ID-VERSION-phone.fwcourse` for phones, each packed without loss. The game says itself what a course needs (`fairwhirl --files ID`). A model in the course goes before one of the same name in the game. What a course takes from the game stays in the bundle for good: `crates/content/data/leans.txt` lists it for the courses that were given out, and `cargo xtask check` looks after it.
