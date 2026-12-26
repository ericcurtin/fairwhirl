# SPDX-License-Identifier: Apache-2.0
"""Who the people are: body shape, face, colours."""
SAIGE = dict(
    macro=dict(gender=0, age=.565, muscle=.66, weight=.47, height=.68, proportions=.95, cup=.68, firm=.85, race={"caucasian": 1.0}),
    detail={"head-oval": .55, "head-rectangular": .2, "head-scale-vert-incr": .25, "head-scale-horiz-decr": .2, "head-fat-decr": .6, "eye-scale-incr": .35, "eye-corner2-up": .45, "eye-height2-decr": .1,
            "nose-scale-horiz-decr": .35, "nose-point-up": .1, "nose-width2-decr": .4, "nose-nostrils-width-decr": .3, "nose-point-width-decr": .5, "nose-volume-decr": .3,
            "mouth-upperlip-volume-incr": .35, "mouth-lowerlip-volume-incr": .45, "mouth-angles-up": .45, "mouth-scale-horiz-incr": .3, "mouth-cupidsbow-incr": .3,
            "cheek-volume-decr": .55, "cheek-bones-incr": 1.0, "chin-width-decr": .25, "chin-bones-incr": .4, "chin-prominent-incr": .3, "chin-height-incr": .25, "eyebrows-angle-up": .35, "eyebrows-trans-up": .1,
            "neck-scale-vert-incr": .35, "neck-scale-horiz-decr": .3,
            "measure-waist-circ-decr": .45, "measure-hips-circ-incr": .15, "measure-upperleg-height-incr": .35, "measure-lowerleg-height-incr": .3, "stomach-tone-incr": .6, "buttocks-volume-incr": .05},
    style=dict(head=1.11, eye=1.14, hand=1.04, foot=1.03, eye_open=0),
    mood={"mouthSmileLeft": .58, "mouthSmileRight": .46, "mouthShrugLower": .15, "browOuterUpLeft": .25, "browOuterUpRight": .1, "eyeSquintLeft": .12, "eyeSquintRight": .12},
    look=dict(tone="d39a70", light="e3b086", warm="b2714c", blush="c9654e", blush_k=.24, lip="b8434c", lip_k=.92, liner_k=.95, liner=.0024, shadow="7d4a3c", shadow_k=.6,
              src="young_caucasian_female/young_lightskinned_female_diffuse.png", detail=.3, iris=.54, pupil=.42, eye=("12403c", "3a8f86", "a5e0d2"),
              brow=dict(pts=[(.2, .24, .05), (.42, .33, .058), (.66, .37, .044), (.88, .24, .010)], col="80562f", n=560)),
)
SAIGE["hair"] = dict(col=("9a6a33", "d9ab5c", "fbe3a4"), root=.16, tip=.35, sheen=.35, rough=.55, seed=4, contrast=.62, round=.82)
SAIGE["look"].update(scalp="94683a", scalp_k=.85)

CRAPPY = dict(
    macro=dict(gender=1, age=.68, muscle=.66, weight=.74, height=.80, proportions=.35, race={"caucasian": 1.0}),
    detail={"head-rectangular": .55, "head-scale-vert-incr": .15, "head-fat-incr": .1, "eye-scale-incr": .45, "eye-height2-decr": .1, "eye-corner1-up": .1, "eye-corner2-down": .55, "eye-bag-incr": .8,
            "nose-hump-incr": .8, "nose-scale-horiz-incr": .45, "nose-width2-incr": .45, "nose-volume-incr": .5, "nose-scale-vert-incr": .15, "asym-nose-1-l": 1.0, "asym-nose-3-l": 1.0,
            "mouth-scale-horiz-incr": .55, "mouth-lowerlip-volume-incr": .15, "mouth-angles-up": .35, "chin-width-incr": .55, "chin-prominent-incr": .75, "chin-cleft-incr": .5, "chin-height-incr": .3, "chin-bones-incr": .5,
            "chin-jaw-drop-incr": .35, "cheek-volume-incr": .1, "cheek-bones-incr": .4, "eyebrows-trans-down": .35, "neck-scale-horiz-incr": .35, "stomach-tone-decr": .5, "stomach-pregnant-incr": .18},
    style=dict(head=1.17, eye=1.17, hand=1.14, foot=1.1, eye_open=-.06),
    mood={"mouthSmileLeft": .85, "mouthSmileRight": .12, "mouthShrugLower": .15, "browOuterUpLeft": .6, "browDownRight": .35, "eyeSquintRight": .35, "eyeWideLeft": .15},
    seed=5, scale=.93,
    look=dict(tone="d99b72", light="e6ae84", warm="b9674a", blush="c95f46", blush_k=.45, nose_k=.55, lip="ad6758", lip_k=.45, liner_k=.35, liner=.0012, shadow="8a5a42", shadow_k=.45,
              src="middleage_caucasian_male/middleage_lightskinned_male_diffuse.png", detail=.75, iris=.56, pupil=.4, eye=("22303a", "557a92", "a9c6d4"),
              brow=dict(pts=[(.15, .22, .070), (.42, .31, .086), (.68, .31, .070), (.94, .17, .026)], col="4b3320", n=640, hair=10, lift=.004),
              lash=.35, lash_spikes=(6, 0), lash_base=.5, stubble=.72, stubble_col="4d382b", scalp="5a4028", scalp_k=.9),
    hair=dict(col=("4a3018", "7d5933", "b48a55"), root=.35, tip=.40, sheen=.12, rough=.85, seed=9, part=.75, len=1.42, mess=1.9, vol=.029, nape=.95, fringe=-.15),
)

NAPE = [(0, 47), (25, 46), (42, 40), (54, 26), (62, 10), (69, -6), (76, -14), (83, -6), (91, 3), (100, 5), (112, -8), (124, -25), (140, -37), (160, -44), (180, -47)]    # the hairline goes down to the neck
JUNO = dict(
    macro=dict(gender=0, age=.47, muscle=.5, weight=.50, height=.48, proportions=.7, cup=.35, firm=.7, race={"african": 1.0}),
    detail={"head-round": .5, "head-scale-vert-decr": .3, "eye-scale-incr": 1.0, "eye-height2-incr": .35, "eye-corner2-up": .5, "nose-scale-depth-decr": .3, "nose-scale-vert-decr": .3,
            "nose-scale-horiz-decr": .15, "nose-point-up": .2, "mouth-scale-vert-decr": .45, "mouth-angles-up": .6, "mouth-scale-horiz-decr": .1,
            "cheek-volume-incr": .5, "cheek-bones-incr": .3, "chin-width-decr": .4, "chin-height-decr": .2, "eyebrows-trans-up": .2, "mouth-trans-backward": .3,
            "neck-scale-horiz-decr": .4, "neck-scale-vert-incr": .3},
    style=dict(head=1.27, eye=1.36, hand=1.12, foot=1.1, eye_open=-.03),
    mood={"mouthSmileLeft": .3, "mouthSmileRight": .3, "mouthShrugLower": .3, "mouthRollLower": .15},
    seed=8,
    look=dict(tone="8a5636", light="a26a45", warm="6b3b22", blush="a34e35", blush_k=.35, nose_k=.15, lip="8c463e", lip_k=.7, liner_k=.9, shadow="5c3120", shadow_k=.35,
              src="young_african_female/young_darkskinned_female_diffuse.png", detail=.2, iris=.64, pupil=.42, eye=("2a1409", "6b3a18", "b9793c"), scalp="20130d", scalp_k=.9, hairline=NAPE, scalp_soft=7, teeth_room=.015,
              brow=dict(pts=[(.2, .27, .045), (.42, .36, .054), (.66, .37, .042), (.88, .25, .012)], col="1f130d", n=480)),
    hair=dict(col=("120a07", "2f1c13", "5f3d28"), curl=1.0, root=.25, tip=.3, sheen=.25, rough=.75, seed=6, line=NAPE, nape=135),
)

BRUNO = dict(
    macro=dict(gender=1, age=.80, muscle=.5, weight=.86, height=.40, proportions=.35, race={"caucasian": 1.0}),
    detail={"head-round": .5, "head-fat-incr": .4, "head-scale-vert-decr": .3, "eye-scale-incr": .9, "eye-height2-incr": .4, "eye-corner2-down": .3,
            "nose-scale-horiz-incr": .4, "nose-volume-incr": .5, "nose-point-width-incr": .5, "nose-scale-vert-decr": .2, "mouth-angles-up": .5, "cheek-volume-incr": .7,
            "chin-width-incr": .2, "ear-scale-incr": .3, "neck-scale-vert-decr": .3},
    style=dict(head=1.25, eye=1.36, hand=1.14, foot=1.1, eye_open=.0),
    mood={"mouthSmileLeft": .7, "mouthSmileRight": .7, "cheekSquintLeft": .3, "cheekSquintRight": .3, "browInnerUp": .5, "browOuterUpLeft": .7, "browOuterUpRight": .7, "eyeWideLeft": .4, "eyeWideRight": .4},
    seed=3,
    look=dict(tone="cf8f63", light="dba278", warm="a9623f", blush="c65f45", blush_k=.45, nose_k=.45, lip="b0665a", lip_k=.6, liner_k=.45, liner=.0014, shadow="9a5c3c", shadow_k=.3,
              src="old_caucasian_male/old_lightskinned_male_diffuse.png", detail=.55, iris=.62, pupil=.4, eye=("1d2f45", "4f86b0", "a8d4ea"),
              brow=dict(pts=[(.17, .27, .07), (.42, .35, .08), (.68, .33, .066), (.92, .17, .022)], col="e6e2da", n=560, hair=8, lift=.0045),
              lash=.4, lash_spikes=(7, 0), lash_base=.6, lash_col="4a3a30", stubble=.12, stubble_col="d8d2c8", scalp="b9a99a", scalp_k=.6),
    hair=dict(col=("a9a49c", "dedad2", "fbf9f4"), root=.12, tip=.1, sheen=.2, rough=.7, seed=12, len=.38, vol=.009, nape=.05, mess=.45, part=.05, fringe=.6,
              rows=((.99, 52, .085, .017, .7), (.86, 46, .09, .018, .9), (.72, 38, .10, .019, 1.0))),
)

MOSS = dict(
    macro=dict(gender=1, age=.53, muscle=.35, weight=.30, height=.62, proportions=.3, race={"caucasian": .5, "asian": .5}),
    detail={"head-oval": .5, "head-scale-vert-incr": .3, "eye-scale-incr": .7, "eye-height2-decr": .35, "eye-corner2-down": .6, "nose-scale-vert-incr": .3, "nose-volume-incr": .3, "mouth-angles-up": .3,
            "chin-width-decr": .3, "ear-scale-incr": .6, "neck-scale-vert-incr": .5, "cheek-volume-decr": .4},
    style=dict(head=1.22, eye=1.28, hand=1.16, foot=1.22, eye_open=-.10),
    mood={"mouthSmileLeft": .3, "mouthSmileRight": .55, "browInnerUp": .6, "browOuterUpLeft": .5},
    seed=17,
    look=dict(tone="c98f63", light="d8a377", warm="a3623f", blush="bd6048", blush_k=.3, nose_k=.3, lip="a5665a", lip_k=.45, liner_k=.4, liner=.0013, shadow="85553a", shadow_k=.45,
              src="young_caucasian_male/young_lightskinned_male_diffuse.png", detail=.5, iris=.6, pupil=.4, eye=("2a1a0c", "6f4a22", "b98a4c"),
              brow=dict(pts=[(.17, .27, .06), (.42, .35, .07), (.68, .34, .055), (.92, .22, .02)], col="2a1c14", n=520, hair=8, lift=.003),
              lash=.4, lash_spikes=(7, 0), lash_base=.6, stubble=.45, stubble_col="2f2119", scalp="3a281c", scalp_k=.9),
    hair=dict(col=("20140d", "46301f", "7a5636"), root=.3, tip=.3, sheen=.12, rough=.85, seed=23, part=-.4, len=1.6, mess=1.7, vol=.030, nape=1.2, fringe=-.35),
)
