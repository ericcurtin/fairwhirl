# SPDX-License-Identifier: Apache-2.0
"""Who the people are: body shape, face, colours."""
SAIGE = dict(
    macro=dict(gender=0, age=.52, muscle=.62, weight=.42, height=.62, proportions=.85, cup=.42, firm=.75, race={"caucasian": 1.0}),
    detail={"head-oval": .6, "head-scale-horiz-decr": .35, "head-fat-decr": .35, "head-scale-vert-decr": .3, "eye-scale-incr": 1.0, "eye-height2-incr": .35, "eye-corner2-up": .8,
            "nose-scale-vert-decr": .4, "nose-scale-horiz-decr": .5, "nose-scale-depth-decr": .2, "nose-point-up": .15, "nose-curve-concave": .25, "nose-width2-decr": .5,
            "nose-nostrils-width-decr": .4, "nose-point-width-decr": .6, "nose-volume-decr": .4, "mouth-upperlip-volume-incr": .1, "mouth-lowerlip-volume-incr": .25, "mouth-angles-up": .7, "mouth-scale-horiz-decr": .1,
            "cheek-volume-incr": .3, "cheek-bones-incr": .5, "chin-width-decr": .6, "chin-jaw-drop-decr": .3, "eyebrows-trans-up": .3,
            "neck-scale-vert-incr": .4, "neck-scale-horiz-decr": .5, "neck-scale-depth-decr": .3},
    style=dict(head=1.24, eye=1.36, hand=1.1, foot=1.08, eye_open=-.05),
    mood={"mouthSmileLeft": .28, "mouthSmileRight": .28, "mouthShrugLower": .3, "mouthRollLower": .15},
    look=dict(tone="f0bd9a", light="f8cdae", warm="d98a68", blush="ea8068", blush_k=.32, lip="d9706b", lip_k=.8, liner_k=.9, shadow="b97766", shadow_k=.4,
              src="young_caucasian_female/young_lightskinned_female_diffuse.png", detail=.2, iris=.64, pupil=.4, eye=("0f3f63", "2f8fc4", "9fe0f2"),
              brow=dict(pts=[(.22, .3, .04), (.42, .38, .046), (.64, .39, .036), (.84, .27, .01)], col="9a6a3a", n=420)),
)
SAIGE["hair"] = dict(col=("a8722f", "e2b65f", "ffe7a6"), root=.28, tip=.25, sheen=.35, rough=.62, seed=4)
SAIGE["look"].update(scalp="b98a4c", scalp_k=.85)

CRAPPY = dict(
    macro=dict(gender=1, age=.57, muscle=.78, weight=.80, height=.74, proportions=.45, race={"caucasian": 1.0}),
    detail={"head-square": .35, "head-fat-incr": .25, "head-scale-vert-decr": .25, "eye-scale-incr": 1.0, "eye-height2-incr": .3, "eye-corner1-up": .2, "eye-corner2-down": .35,
            "nose-hump-incr": .6, "nose-scale-horiz-incr": .35, "nose-width2-incr": .4, "nose-volume-incr": .3, "nose-scale-vert-decr": .3, "asym-nose-1-l": .9, "asym-nose-3-l": .8,
            "mouth-scale-horiz-incr": .45, "mouth-lowerlip-volume-incr": .35, "mouth-angles-up": .5, "chin-width-incr": .35, "chin-prominent-incr": .3, "chin-cleft-incr": .3,
            "chin-jaw-drop-incr": .2, "cheek-volume-incr": .45, "eyebrows-trans-down": .15, "neck-scale-horiz-incr": .3, "neck-scale-vert-decr": .2},
    style=dict(head=1.23, eye=1.36, hand=1.14, foot=1.1, eye_open=-.04),
    mood={"mouthSmileLeft": .55, "mouthSmileRight": .3, "mouthShrugLower": .25, "browOuterUpLeft": .3, "eyeWideLeft": .3, "eyeWideRight": .3},
    seed=5, scale=.91,
    look=dict(tone="e9ae86", light="f0bd97", warm="c97c58", blush="df7a5c", blush_k=.38, nose_k=.45, lip="c4776a", lip_k=.6, liner_k=.55, liner=.0016, shadow="b0744f", shadow_k=.3,
              src="young_caucasian_male/young_lightskinned_male_diffuse.png", detail=.35, iris=.62, pupil=.4, eye=("2d2f14", "7d8a3c", "c9cf86"),
              brow=dict(pts=[(.17, .24, .062), (.42, .33, .072), (.68, .33, .058), (.9, .2, .018)], col="4b2f1b", n=560, hair=8, lift=.003),
              lash=.45, lash_spikes=(8, 0), lash_base=.6, stubble=.42, stubble_col="5b3d2a", scalp="4a3020", scalp_k=.9),
    hair=dict(col=("3b2414", "68432a", "94643c"), root=.35, tip=.25, sheen=.22, rough=.7, seed=9, part=.6),
)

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
              src="young_african_female/young_darkskinned_female_diffuse.png", detail=.2, iris=.64, pupil=.42, eye=("2a1409", "6b3a18", "b9793c"), scalp="20130d", scalp_k=.9,
              brow=dict(pts=[(.2, .27, .045), (.42, .36, .054), (.66, .37, .042), (.88, .25, .012)], col="1f130d", n=480)),
    hair=dict(col=("120a07", "2f1c13", "5f3d28"), curl=1.0, root=.25, tip=.3, sheen=.25, rough=.75, seed=6),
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
