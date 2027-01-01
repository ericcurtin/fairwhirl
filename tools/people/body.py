# SPDX-License-Identifier: Apache-2.0
"""Turns the base human into a stylised one and builds the shared skeleton."""
import numpy as np
import mh

SIDES = ("l", "r")
FINGERS = ("thumb", "index", "middle", "ring", "pinky")


def smooth(a, b, x):
    t = np.clip((x - a) / (b - a), 0, 1)
    return t * t * (3 - 2 * t)


def rot(axis, a):
    x, y, z = axis / np.linalg.norm(axis)
    K = np.array([[0, -z, y], [z, 0, -x], [-y, x, 0]])
    return np.eye(3) + np.sin(a) * K + (1 - np.cos(a)) * K @ K


def between(a, b):
    a, b = a / np.linalg.norm(a), b / np.linalg.norm(b)
    c = np.cross(a, b)
    s = np.linalg.norm(c)
    return np.eye(3) if s < 1e-8 else rot(c, np.arctan2(s, a @ b))


class Human:
    """v: styled vertices of the whole base mesh, helpers included. J: joints. W, bones: skin weights."""

    def __init__(s, spec):
        s.spec, b = spec, mh.base()
        s.raw = mh.apply(b["v"].copy(), spec) * .1
        for n, w in spec.get("mood", {}).items():
            i, d = mh.face_unit(n); s.raw[i] += d * .1 * w
        if spec.get("shape"):
            import head_a; s.raw = head_a.fit(spec["shape"])(s.raw)
        if spec.get("sculpt"):
            import head_a; was = s.raw; s.raw = head_a.sculpt(spec["sculpt"])(was)
            if spec.get("keep_eyes"):    # strokes move the lids, never the eyeballs
                for k in [g + sd + e for sd in SIDES for g, e in (("helper-", "-eye"), ("joint-", "-eye"))]: i = mh.groups()[k]; s.raw[i] = was[i]
        s.st = dict(head=1.25, eye=1.35, hand=1.12, foot=1.1, neck=1.0, eye_in=.35, eye_r=3.0, eye_up=0, eye_open=.15, ball=1.0)
        s.st.update(spec.get("style", {}))
        s.W0, s.bones0 = mh.weights()
        s.j0 = mh.joints(s.raw)
        s.pose = s._rest_pose()
        s.v = s.warp(s.raw)
        s.shift = -s.v[:13380, 1].min()
        s.v[:, 1] += s.shift
        s.J = mh.joints(s.v)
        rest = spec.get("look", {}).get("lips", {}).get("rest")
        if rest:    # the resting mouth, drawn like the smiles
            import head_a; s.v = s.v + head_a.lips(s, np.zeros_like(s.v), rest)
        k = s.st["head"]
        s.ball = {sd: (s._c[0]["head"] + (c - s._c[0]["head"]) * k + [0, s.shift, 0], R * k)
                  for sd, (c, R) in s.ball0.items()}
        s._skeleton()

    def b0(s, n):
        return s.W0[:, s.bones0.index(n)]

    def _rest_pose(s):
        """Matrices that bring arms to 45 degrees and straighten the fingers."""
        j, M = s.j0, {}
        for sd, sg in (("l", 1), ("r", -1)):
            g = lambda n: j[f"{sd}-{n}"]
            up = g("elbow") - g("shoulder")
            want = np.array([sg, -1.0, 0.0])
            R = between(up, want)
            A = np.eye(4); A[:3, :3] = R; A[:3, 3] = g("shoulder") - R @ g("shoulder")
            M["upperarm_" + sd] = A
            lo = R @ (g("hand") - g("elbow"))
            R2 = between(lo, want + [0, 0, .12]) @ R
            e = A[:3, :3] @ g("elbow") + A[:3, 3]
            B = np.eye(4); B[:3, :3] = R2; B[:3, 3] = e - R2 @ g("elbow")
            M["lowerarm_" + sd] = B
            wr = R2 @ g("hand") + B[:3, 3]
            hd = R2 @ (g("finger-3-1") - g("hand"))
            R3 = between(hd, want + [0, 0, .12]) @ R2
            C = np.eye(4); C[:3, :3] = R3; C[:3, 3] = wr - R3 @ g("hand")
            M["hand_" + sd] = C
            for k, f in enumerate(FINGERS):
                P = C
                p = [g(f"finger-{k + 1}-{q}") for q in (1, 2, 3, 4)]
                if k == 0:
                    for q in (1, 2, 3):
                        M[f"{f}_0{q}_{sd}"] = C
                    continue
                d0 = C[:3, :3] @ (p[1] - p[0])
                for q in range(3):
                    d = P[:3, :3] @ (p[q + 1] - p[q])
                    Rq = between(d, d0) if q else np.eye(3)
                    o = P[:3, :3] @ p[q] + P[:3, 3]
                    N = np.eye(4); N[:3, :3] = Rq @ P[:3, :3]; N[:3, 3] = o - N[:3, :3] @ p[q]
                    M[f"{f}_0{q + 1}_{sd}"] = N
                    P = N
        T = np.repeat(np.eye(4)[None], len(s.bones0), 0)
        for n, m in M.items():
            T[s.bones0.index(n)] = m
        return np.einsum("vb,bij->vij", s.W0, T)

    def warp(s, p):
        """Rest pose, then bigger head, eyes, hands and feet. Works on moved vertices too, for morphs."""
        st, W = s.st, s.W0
        p = np.einsum("vij,vj->vi", s.pose[:, :3, :3], p) + s.pose[:, :3, 3]
        if not hasattr(s, "_c"):
            j = mh.joints(p)
            eyes = {}
            for sd in SIDES:
                e = p[mh.groups()[f"helper-{sd}-eye"]]
                c = (e.max(0) + e.min(0)) / 2
                eyes[sd] = (c, (e.max(0) - e.min(0))[1] / 2)
            s._c = (j, eyes)
        j, eyes = s._c
        s.ball0 = {}
        q = p.copy()
        for sd in SIDES:
            c, R = eyes[sd]
            d = p - c
            r = np.linalg.norm(d * [1, 1, .8], axis=1)
            f = np.clip(1 - (r / (st["eye_r"] * R)) ** 2, 0, 1) ** 2
            k = st["eye"] - 1
            q += f[:, None] * (k * d + np.array([0, st["eye_up"] * R, -k * R * st["eye_in"]]))
            g = np.clip(1 - (r / (2.1 * R)) ** 2, 0, 1) ** 2 * (d[:, 2] > 0)
            q[:, 1] += g * d[:, 1] * st["eye_open"]
            c2 = c + [0, st["eye_up"] * R, -k * R * st["eye_in"] - (st["ball"] - 1) * R]
            e = q - c2
            l = np.linalg.norm(e, axis=1)
            R2 = R * (1 + k * .82) * st["ball"]
            m = (r < 1.9 * R) & (l < R2 * 1.012) & (e[:, 2] > -.1 * R)
            m[13380:] = False
            q[m] = c2 + e[m] * (R2 * 1.012 / l[m])[:, None]
            s.ball0[sd] = (c2, R2)
        p = q.copy()
        hw = s.b0("head")
        piv = j["head"]
        q += (hw * (st["head"] - 1))[:, None] * (p - piv)
        nw = s.b0("neck_01") * (st["neck"] - 1)
        q += nw[:, None] * (p - (j["neck"] + j["head"]) / 2) * [1, 0, 1]
        for sd in SIDES:
            m = [s.bones0.index("hand_" + sd)] + [s.bones0.index(f"{f}_0{i}_{sd}") for f in FINGERS for i in (1, 2, 3)]
            q += (W[:, m].sum(1) * (st["hand"] - 1))[:, None] * (p - j[f"{sd}-hand"])
            fw = W[:, [s.bones0.index(b + sd) for b in ("foot_", "ball_")]].sum(1)
            q += (fw * (st["foot"] - 1))[:, None] * (p - j[f"{sd}-ankle"])
        return q

    def morph(s, units):
        """Offsets of every base vertex for a mix of face units {name: weight}."""
        p = s.raw.copy()
        for n, w in units.items():
            i, d = mh.face_unit(n)
            p[i] += d * .1 * w * s.spec.get("face_scale", 1)
        q = s.warp(p)
        q[:, 1] += s.shift
        return q - s.v

    def _skeleton(s):
        r, J = mh.rig(), s.J
        B = {}
        ends = {k: (J[r[k]["head"]["cube_name"][6:]], J[r[k]["tail"]["cube_name"][6:]], r[k]["parent"])
                for k in r if k != "Root"}
        order = [k for k in r if k != "Root"]
        done = []
        while order:
            for k in list(order):
                if ends[k][2] in done + ["Root", ""]:
                    done.append(k); order.remove(k)
        for k in done:
            h, t, p = ends[k]
            B[k] = dict(head=h.copy(), tail=t.copy(), parent=None if p in ("Root", "") else p)
        B["spine_02"]["head"][0] = 0
        for k in ("pelvis", "spine_01", "spine_02", "spine_03", "neck_01", "head"):
            B[k]["head"][0] = B[k]["tail"][0] = 0
        W = {n: s.W0[:, i].copy() for i, n in enumerate(s.bones0)}
        for sd in SIDES:
            for up in ("upperarm", "lowerarm"):
                b = B[f"{up}_{sd}"]
                h, t = b["head"], b["tail"]
                ax = t - h
                x = ((s.v - h) @ ax) / (ax @ ax)
                m = h + ax * .5
                B[f"{up}_twist_{sd}"] = dict(head=m, tail=t.copy(), parent=f"{up}_{sd}")
                f = smooth(.12, .92, x) if up == "lowerarm" else smooth(.1, .95, x)
                w = W[f"{up}_{sd}"]
                if up == "lowerarm":
                    W[f"{up}_twist_{sd}"], W[f"{up}_{sd}"] = w * f, w * (1 - f)
                else:
                    # the upper arm bone carries the elbow end, the twist bone undoes the roll near the shoulder
                    W[f"{up}_twist_{sd}"], W[f"{up}_{sd}"] = w * f, w * (1 - f)
            c = s.ball[sd][0]
            s.J[sd + "-eye"] = c
            B[f"eye_{sd}"] = dict(head=c, tail=c + [0, 0, .04], parent="head")
            W[f"eye_{sd}"] = np.zeros(len(s.v))
        s.bones = B
        s.names = list(B)
        s.W = np.stack([W[n] for n in s.names], 1)

    def bvh(s):
        from mathutils.bvhtree import BVHTree
        if not hasattr(s, "_b"):
            b = mh.base()
            s.bodyF = [f for f, g in zip(b["f"], b["g"]) if g == "body"]
            s._b = BVHTree.FromPolygons(s.v.tolist(), s.bodyF)
        return s._b

    def bind(s, p, k=4):
        """Sparse weights tying loose points to the nearest body vertices, for morphs and skinning."""
        from scipy.spatial import cKDTree
        d, i = cKDTree(s.v[:13380]).query(p, k)
        w = 1 / (d + 1e-4) ** 2
        return i, w / w.sum(1, keepdims=True)

    def arm(s, p):
        """Distance along the arm from the shoulder joint, for the nearer side, and the distance from the arm axis."""
        o = np.full(len(p), -1.0); far = np.full(len(p), 9.0)
        for sd in SIDES:
            a, b, c = (s.J[f"{sd}-{n}"] for n in ("shoulder", "elbow", "hand"))
            for h, t, off, ext in ((a, b, 0, (1, 0)), (b, c, np.linalg.norm(b - a), (0, 1))):
                L = np.linalg.norm(t - h); u = (t - h) / L
                x = (p - h) @ u
                xc = np.clip(x, -1 if ext[0] else 0, L + (1 if ext[1] else 0))
                d = np.linalg.norm(p - h - xc[:, None] * u, axis=1)
                m = d < far
                far[m] = d[m]; o[m] = off + xc[m]
        return o, far
