#!/bin/bash
# SPDX-License-Identifier: Apache-2.0
# Downloads the CC0 recordings listed in sources.toml. Usage: fetch.sh <dir>
set -euo pipefail
D=${1:?target directory}; mkdir -p "$D"; cd "$D"
get() { [ -s "$2" ] || { curl -fsSL --retry 5 -A "fairwhirl-assets/1.0" -o "$2.part" "$1" && mv "$2.part" "$2"; }; }
O=https://opengameart.org/sites/default/files; C=https://upload.wikimedia.org/wikipedia/commons
get $O/applause-clapping-church-crowd-immersive.wav applause_hall.wav
get $C/6/6d/277021_sandermotions_applause-2.wav applause_2.wav
get $C/3/32/Sound_Effects_-_Applause_after_a_concert.ogg applause_concert.ogg
get $O/crowd_shouting_0.ogg crowd_talk.ogg
for n in 1 2 3 5 7; do get "$O/Seagull%20Ambient%20$n.wav" gull_$n.wav; done
get $O/082526-cicadasounds2_0.ogg cicada_2.ogg
get $C/3/3d/Cicada_20200619.wav cicada_3.wav
for n in 1 2 3 4; do get $O/wave_0${n}_cc0-18363__jasinski__alkaibeach.flac wave_$n.flac; done
get $O/birds-isaiah658_0.ogg birds.ogg
get $O/park_ambience_birds.wav park_birds.wav
get $O/park_ambience_wind.wav park_wind.wav
get $O/Fantozzi-footsteps.7z steps.7z
get $O/splash1_0.wav splash_1.wav
get $O/water-splash-slime-sfx.zip water.zip
get $O/qubodup-rustle.7z rustle.7z
get $O/100-CC0-wood-metal-SFX.zip woodmetal.zip
