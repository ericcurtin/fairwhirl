# SPDX-License-Identifier: Apache-2.0
"""Sculpted heads. The base face is shaped with soft brushes in face units: x to the side, y up, z forward,
the middle between the pupils is the origin and the distance between the pupils is 1."""
import numpy as np
from PIL import Image, ImageDraw
import hair, mh, people


def frame(p):
    j = mh.joints(p); a, b = j["l-eye"], j["r-eye"]
    return (a + b) / 2, a[0] - b[0]


def sculpt(strokes):
    """strokes: (kind, centre, radius, amount). kind "move" pushes by amount, "scale" stretches about the centre. Both sides alike."""
    def f(p):
        o, s = frame(p); q = (p - o) / s; near = np.where((np.abs(q[:, 0]) < 2.2) & (q[:, 1] > -3) & (q[:, 1] < 3) & (np.abs(q[:, 2]) < 4))[0]
        x = q[near]
        for kind, c, r, a in strokes:
            c, r, a = (np.broadcast_to(np.asarray(k, float), 3) for k in (c, r, a)); d = np.zeros_like(x); sides = (1, -1) if c[0] else (1,); sm = 0
            for g in sides:
                m = np.array([g, 1, 1]); e = (x - c * m) / r; w = np.exp(-(e ** 2).sum(1))[:, None]; sm = sm + w
                d += w * (a * m if kind == "move" else (x - c * m) * (a - 1))
            x = x + d / np.maximum(sm, 1) if len(sides) > 1 else x + d
        p = p.copy(); p[near] = x * s + o
        return p
    return f


def fit(strokes):
    """Body shape. strokes: (kind, joint, offset, radius, amount) in metres, both sides alike. Arms and joints stay where they are."""
    def f(p):
        W, n = mh.weights(); J = mh.joints(p); arm = W[:, [i for i, b in enumerate(n) if b.startswith(("upperarm", "lowerarm", "hand", "thumb", "index", "middle", "ring", "pinky"))]].sum(1)
        free = 1 - np.clip(arm * 1.3, 0, 1); free[np.concatenate([i for k, i in mh.groups().items() if k.startswith("joint-")])] = 0; p = p.copy()
        for kind, j, o, r, a in strokes:
            c = J[j] * [0 if o[0] == 0 else 1, 1, 1] + np.array(o, float); r, a = np.array(r, float), np.array(a, float); d = np.zeros_like(p); sm = 0
            for g in (1, -1) if o[0] or c[0] else (1,):
                m = np.array([g, 1, 1]); e = (p - c * m) / r; w = np.exp(-(e ** 2).sum(1))[:, None]; sm = sm + w; d += w * (a * m if kind == "move" else (p - c * m) * (a - 1))
            p += d / np.maximum(sm, 1) * free[:, None]
        return p
    return f


def both(**k):
    """The same amount left and right."""
    return {n + s: w for n, w in k.items() for s in ("Left", "Right")}


def fine_lashes(n=(90, 46), seed=4):
    """Alpha of many fine curved lashes in loose groups. Upper lashes in the top half, lower in the bottom half."""
    S = 3; im = Image.new("L", (1024 * S, 512 * S), 0); d = ImageDraw.Draw(im); r = np.random.default_rng(seed); yy, xx = np.mgrid[0:512, 0:1024]
    for k, y0 in enumerate((256, 512)):
        for i in range(n[k]):
            u = (i + r.uniform(-.3, .3)) / n[k]; g = np.sin(i * 2 * np.pi / 4.0)    # every four lean together
            x = 1024 * ((.26 if k == 0 else .3) + (.71 if k == 0 else .66) * u); L = 250 * (r.uniform(.78, 1.0) if k == 0 else r.uniform(.5, .9)) * (.50 + .50 * min(u / .7, 1)) * (1 - .15 * max(u - .9, 0) / .1)
            w = (11 if k == 0 else 9) * r.uniform(.8, 1.2); lean = 34 + 60 * u - 13 * g; q = np.linspace(0, 1, 9)
            c = np.stack([x + lean * q ** 1.6, y0 - L * q], 1); hw = w / 2 * (1 - q) ** .7 + .8
            d.polygon([(a * S, y * S) for a, y in [(a - b, y) for (a, y), b in zip(c, hw)] + [(a + b, y) for (a, y), b in zip(c[::-1], hw[::-1])]], fill=255)
    a = np.asarray(im.resize((1024, 512), Image.LANCZOS), float) / 255; far = np.clip((256 - yy) / 256, 0, 1); a = a * np.where(yy < 256, 1 - .75 * far, .7)
    band = np.clip(1 - far / (.16 + .22 * np.clip(xx / 800, 0, 1)), 0, 1) ** .7 * (yy < 256)    # a soft dark line at the root
    return np.maximum(a, band)


FRAME = [(1, .01, .70, 13, 50), (-1, .01, .78, 15, 45), (1, .03, .84, 8, 54), (-1, .03, .90, 9, 47), (1, .02, .80, 5, 54), (1, .05, .92, 0, 58), (1, .08, .95, 0, 61), (1, .11, .84, 0, 63), (1, .14, .88, 0, 65), (-1, .02, .85, 3, 48), (-1, .045, .95, 1, 44), (-1, .07, .97, 0, 50), (-1, .095, .90, 0, 54), (-1, .12, .92, 0, 58), (-1, .145, .88, 0, 61)]
HAIRLINE = [(0, 37.5), (22, 37), (38, 32.5), (50, 22), (59, 9), (67, -4), (75, -12), (83, -6), (91, 3), (100, 5), (112, -5), (124, -18), (140, -28), (180, -34)]
SAIGE = dict(
    macro=dict(gender=0, age=.535, muscle=.62, weight=.48, height=.68, proportions=.95, form_a=.96, form_b=.95, race={"caucasian": 1.0}),
    detail={"head-oval": .6, "forehead-temple-decr": .3, "head-scale-vert-incr": .1, "chin-width-decr": .75, "chin-triangle": .15, "eye-corner2-up": .8, "eye-trans-in": .3, "eye-height2-incr": .6, "eye-height1-incr": .3, "eye-height3-incr": .4, "cheek-bones-incr": .5, "cheek-trans-up": .35, "cheek-volume-incr": .15,
            "nose-width1-decr": .4, "nose-width2-decr": .45, "nose-scale-horiz-decr": .3, "nose-nostrils-width-decr": .7, "nose-flaring-decr": .4, "nose-point-width-decr": .5, "nose-width3-decr": .35, "nose-point-up": .25, "nose-volume-decr": .35,
            "mouth-upperlip-volume-incr": .5, "mouth-lowerlip-volume-incr": .5, "mouth-scale-horiz-incr": .35, "mouth-cupidsbow-incr": .4, "mouth-upperlip-height-incr": .35, "mouth-lowerlip-height-incr": .25, "mouth-angles-up": .35,
            "neck-scale-horiz-decr": .8, "neck-scale-depth-decr": .45, "measure-shoulder-dist-decr": .15, "upperarm-shoulder-muscle-decr": .2, "ear-scale-decr": .3, "ear-wing-decr": .6,
            "form-1": .5, "form-2": .2, "measure-upperleg-height-incr": .35, "measure-lowerleg-height-incr": .3, "form-3": .5, "form-4": .1},
    fit=dict(hold=.6, back=.012, pit=.22, arm=.042, hide=.004, main=dict(short_col="f0ece3"), crop=dict(short_col="e2356c"), club=dict(short_col="175f67", arm=.044), ease=.014, short=.046, follow=.65, flare=.014, rows=17),
    style=dict(head=1.08, eye=1.40, hand=1.03, foot=1.02, eye_open=0),
    mood={"mouthSmileLeft": .42, "mouthSmileRight": .42, "cheekSquintLeft": .2, "cheekSquintRight": .2, "mouthShrugLower": .22, "mouthLowerDownLeft": -.3, "mouthLowerDownRight": -.3, "mouthUpperUpLeft": -.2, "mouthUpperUpRight": -.2, "browInnerUp": .22, "eyeBlinkLeft": .12, "eyeBlinkRight": .12, "eyeSquintLeft": .08, "eyeSquintRight": .08},
    shape=[
        ("scale", "spine-4", (0, .075, 0), (.40, .085, .40), (.89, 1, .94)),
        ("move", "l-upper-leg", (.070, .010, .02), (.075, .125, .12), (.017, 0, 0)),
        ("move", "l-upper-leg", (-.005, .020, -.095), (.085, .085, .075), (.004, .016, -.036)),
        ("move", "l-upper-leg", (-.005, -.090, -.080), (.080, .045, .060), (0, .008, .010)),
        ("move", "l-shoulder", (-.085, -.105, .09), (.075, .065, .08), (0, .012, .014)),
        ("scale", "l-upper-leg", (.010, -.200, 0), (.09, .13, .12), (.955, 1, .97)),
        ("scale", "l-knee", (0, .02, 0), (.09, .11, .10), (.93, 1, .95)), ("scale", "l-ankle", (0, .06, 0), (.07, .10, .08), (.90, 1, .92)), ("move", "l-knee", (.004, -.13, -.05), (.05, .08, .05), (.003, 0, -.007)),
    ],
    sculpt=[
        ("move", (0, -1.72, .35), (.45, .30, .5), (0, .05, .03)),       # chin a little shorter and further forward
        ("scale", (0, -1.62, .35), (.75, .42, .8), (.68, 1, 1)),       # a small rounded chin
        ("scale", (0, .9, 0), (1.6, .7, 1.4), (.93, 1, 1)),           # narrower temples
        ("move", (.95, -1.15, -.1), (.35, .45, .6), (-.05, .02, 0)),   # softer corner of the jaw
        ("scale", (0, -1.15, .1), (1.3, .65, 1.0), (.91, 1, 1)),      # a slimmer lower face
        ("scale", (0, -2.3, -.6), (1.3, .7, 1.3), (.88, 1, .93)),      # a slim neck
        ("scale", (0, -.40, -.2), (1.7, .75, 1.3), (.918, 1, 1)),      # narrower at the ears and cheeks
        ("move", (.76, .0, .1), (.13, .10, .35), (0, .024, 0)),        # outer corner of the eye
        ("move", (.36, -1.12, .4), (.10, .09, .3), (0, .022, 0)),      # corner of the mouth
        ("move", (0, .28, .5), (.35, .3, .4), (0, 0, -.03)),           # softer brow bone
        ("move", (.70, -.34, .35), (.33, .25, .4), (.008, .03, .042)),  # apples of the cheeks
        ("move", (.50, .20, .25), (.28, .14, .4), (0, .035, .065)),     # lids less deep under the brow
        ("move", (0, .1, .5), (.13, .35, .3), (0, 0, .03)),            # root of the nose
    ],
    look=dict(tone="c08c71", light="d0a28a", warm="ad6c50", blush="c3625a", blush_k=.30, nose_k=.14, lip="a3454f", lip_k=.80, ao=.3, soft=26, teeth_shade=.80, firm_teeth=True, teeth_line=1.0, teeth_slim=.80, gum=.16, teeth_dark=12, arch=60, teeth_n=41, teeth_arc=.021, tooth="ece4d6", teeth_back=.002, scallop=.0011, teeth_lip=.45, mouth_in=(.001, 24), lip_soft=3.2, lip_sheen=.05, liner_k=.85, liner=.0024, lid_in=1.09, lid_dark=1.0, lid_col="a5644f", fine=19700, liner_col="2b1a14", shadow="96604c", shadow_k=.26,
              src="young_caucasian_female/young_lightskinned_female_diffuse.png", detail=.25, iris=.60, pupil=.30, ring=.74, iris_top=.25, lid_shade=.9, white_shade=.8, glint=((-.30, .26, .16, 1),), eye_rough=.2, liner_up=3.4, eye=("081a22", "265564", "78a9b2"),
              moods=dict(
                  smile=dict(both(mouthSmile=1.05, mouthStretch=.3, mouthUpperUp=1.0, mouthLowerDown=.95, cheekSquint=.9, eyeSquint=.32, browOuterUp=.2), jawOpen=.12, mouthRollUpper=.25, browInnerUp=.2),
                  laugh=dict(both(mouthSmile=1.05, mouthStretch=.45, mouthUpperUp=1.1, mouthLowerDown=.6, cheekSquint=1.1, eyeSquint=.55, browOuterUp=.3), jawOpen=.5, mouthRollUpper=.2, browInnerUp=.35),
                  sad={"browInnerUp": 1.7, "mouthFrownLeft": .5, "mouthFrownRight": .5, "mouthShrugLower": .35, "eyeSquintLeft": .15, "eyeSquintRight": .15},
                  frown={"mouthFrownLeft": .6, "mouthFrownRight": .6, "browDownLeft": .35, "browDownRight": .35, "mouthShrugLower": .35}),
              brow=dict(pts=[(.21, .322, .018), (.31, .340, .046), (.48, .372, .053), (.68, .398, .042), (.93, .300, .011)], col="59401f", n=1400, hair=4.2, core=.40, soft=330, lift=.0012), lash_draw=fine_lashes, lash=.80, lash_low=.09, lash_col="1a100c",
              scalp="b08650", scalp_k=.75, scalp_soft=8, hairline=HAIRLINE),
    hair=dict(col=("94754b", "c5a169", "eedcb4"), root=.0, tip=.22, rough=.60, seed=4, round=.72, dense=.83, shade=.28, fringe=3900, uneven=1.0, cap_k=1.0, root_lift=.0085, cap_lift=.011, clear=.019, back=.55, loose=.14, wave_top=.0, pole=(180, 58), wave=1.9, freq=41, body=2.0, crown=.15, stand=.35, low_front=.25, front_k=1.35, baby=46, frame_w=.052, frame_in=1.0, mid_w=.062, frame=FRAME, frame_lift=.015, frame_wave=1.0, frame_out=1.15, ends=(131, 145, 180), fly=0, part=13, long=.25,
              line=HAIRLINE),
)

# The same head on the newer body: proportions and necklines adjusted.
SAIGE_3 = dict(SAIGE,
    fit=dict(SAIGE["fit"], follow=.62, main=dict(short_col="f0ece3", neck=("deep", .222), half=.080), crop=dict(short_col="e2356c", neck=("deep", .195), half=.082), club=dict(short_col="175f67", arm=.044, neck=("open", .165), half=.072)),
    shape=[
        ("scale", "spine-4", (0, .075, 0), (.40, .085, .40), (.89, 1, .94)),
        ("move", "l-upper-leg", (.070, .000, .02), (.075, .125, .12), (.010, 0, 0)),
        ("move", "l-upper-leg", (-.005, .020, -.095), (.085, .085, .075), (.002, .004, .015)),
        ("move", "l-upper-leg", (-.005, -.090, -.080), (.080, .045, .060), (0, .006, .001)),
        ("move", "l-shoulder", (-.085, -.105, .09), (.075, .065, .08), (-.006, .012, .014)),
        ("scale", "l-upper-leg", (.010, -.190, 0), (.10, .18, .13), (1.15, 1, 1.14)),
        ("scale", "l-knee", (0, .02, 0), (.09, .08, .10), (1.03, 1, 1.02)),
        ("scale", "l-knee", (.004, -.135, -.015), (.08, .11, .09), (1.23, 1, 1.20)), ("move", "l-knee", (.004, -.12, -.05), (.05, .08, .05), (.003, 0, -.007)),
        ("scale", "l-ankle", (0, .05, 0), (.07, .07, .08), (.98, 1, .99)),
    ])

BASE = people.CRAPPY
CRAPPY = dict(BASE,
    mood=dict(BASE["mood"], eyeBlinkLeft=.07, eyeBlinkRight=.14),
    look=dict(BASE["look"], scalp="1c120c", scalp_k=.88, scalp_soft=6, stubble=.50, stubble_col="2a201a", stubble_nose=(-.98, .42), lash_col="17100c",
              brow=dict(pts=[(.15, .23, .066), (.42, .32, .084), (.68, .32, .068), (.94, .18, .024)], col="1f140d", n=760, hair=9, lift=.004)),
    hair=dict(col=("0e0806", "20150f", "423022"), root=.0, tip=.12, rough=.68, seed=9, round=.45, dense=1.5, card=.80, tuft=26, narrow=.25, cap_lift=.0014, strip=.0036, side_up=.0016, top_up=.0065, front_up=.0015, mess=.13, cross=.14, shade=.22, fringe=2600, uneven=1.0, part_u=.5, line=hair.HAIRLINE_M, top=.034, sides=.011, sweep=.05, back_l=.013, tiles=14, stray=300, vary=.40, contrast=1.5),
)
