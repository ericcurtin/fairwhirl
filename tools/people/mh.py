# SPDX-License-Identifier: Apache-2.0
"""Reads the CC0 human base (mesh, targets, rig, weights, fitted assets) into numpy.
Units are metres, +Y up, facing +Z, the character's own left is +X."""
import glob, gzip, json, os
import numpy as np

MH = os.environ.get("MH_SRC", "/fw/assets-src/mh")
DATA = MH + "/mpfb2-2.0.18/src/mpfb/data/"
PACK = MH + "/x/"
_cache = {}


def _once(f):
    def g(*a):
        k = (f.__name__,) + a
        if k not in _cache:
            _cache[k] = f(*a)
        return _cache[k]
    return g


def read_obj(path):
    v, vt, fv, ft, fg, g = [], [], [], [], [], ""
    for l in open(path, encoding="utf-8", errors="replace"):
        p = l.split()
        if not p:
            continue
        if p[0] == "v":
            v.append([float(x) for x in p[1:4]])
        elif p[0] == "vt":
            vt.append([float(x) for x in p[1:3]])
        elif p[0] == "g":
            g = p[1] if len(p) > 1 else ""
        elif p[0] == "f":
            c = [q.split("/") for q in p[1:]]
            fv.append([int(q[0]) - 1 for q in c])
            ft.append([int(q[1]) - 1 if len(q) > 1 and q[1] else 0 for q in c])
            fg.append(g)
    return np.array(v), np.array(vt) if vt else np.zeros((1, 2)), fv, ft, fg


@_once
def base():
    v, vt, fv, ft, fg = read_obj(DATA + "3dobjs/base.obj")
    return dict(v=v, vt=vt, f=fv, ft=ft, g=np.array(fg))


@_once
def groups():
    g = json.load(open(DATA + "mesh_metadata/basemesh_vertex_groups.json"))
    return {k: np.concatenate([np.arange(a, b + 1) for a, b in v]) for k, v in g.items()}


@_once
def target(path):
    """A morph as (indices, offsets in decimetres)."""
    op = gzip.open if path.endswith(".gz") else open
    i, d = [], []
    for l in op(path, "rt", encoding="utf-8", errors="replace"):
        p = l.split()
        if len(p) >= 4 and p[0].isdigit():
            i.append(int(p[0]))
            d.append([float(x) for x in p[1:4]])
    return np.array(i, int), np.array(d).reshape(-1, 3)


def _split(x, names, mids):
    """Linear blend between the two neighbouring named stops."""
    for a in range(len(mids) - 1):
        if x <= mids[a + 1] or a == len(mids) - 2:
            t = min(max((x - mids[a]) / (mids[a + 1] - mids[a]), 0), 1)
            return [(n, w) for n, w in ((names[a], 1 - t), (names[a + 1], t)) if w > 1e-3]


def macro(p):
    """Targets and weights for the overall body settings."""
    G = [(n, w) for n, w in (("female", 1 - p["gender"]), ("male", p["gender"])) if w > 1e-3]
    A = _split(p["age"], ["baby", "child", "young", "old"], [0, .1875, .5, 1])
    M = _split(p["muscle"], ["minmuscle", "averagemuscle", "maxmuscle"], [0, .5, 1])
    W = _split(p["weight"], ["minweight", "averageweight", "maxweight"], [0, .5, 1])
    H = _split(p.get("height", .5), ["minheight", "", "maxheight"], [0, .5, 1])
    P = _split(p.get("proportions", .5), ["uncommonproportions", "", "idealproportions"], [0, .5, 1])
    C = _split(p.get("form_a", p.get("cup", .5)), ["mincup", "averagecup", "maxcup"], [0, .5, 1])
    F = _split(p.get("form_b", p.get("firm", .5)), ["minfirmness", "averagefirmness", "maxfirmness"], [0, .5, 1])
    out = []
    T = DATA + "targets/"
    for g, wg in G:
        for a, wa in A:
            for r, wr in p["race"].items():
                out.append((T + f"macrodetails/{r}-{g}-{a}.target.gz", wg * wa * wr))
            for m, wm in M:
                for w, ww in W:
                    k, x = f"{g}-{a}-{m}-{w}", wg * wa * wm * ww
                    out.append((T + f"macrodetails/universal-{k}.target.gz", x))
                    out += [(T + f"macrodetails/height/{k}-{h}.target.gz", x * wh) for h, wh in H if h]
                    out += [(T + f"macrodetails/proportions/{k}-{q}.target.gz", x * wq) for q, wq in P if q]
                    if g == "female":
                        out += [(T + f"breast/{k}-{c}-{f}.target.gz", x * wc * wf) for c, wc in C for f, wf in F]
    return [(f, w) for f, w in out if w > 1e-3 and os.path.exists(f)]


# Short names for a few shapes of the library.
FORM = {"form-1": "measure-waist-circ-decr", "form-2": "measure-hips-circ-incr", "form-3": "stomach-tone-incr", "form-4": "buttocks-volume-incr"}


@_once
def _names():
    return {os.path.basename(f)[:-10]: f for f in glob.glob(DATA + "targets/*/*.target.gz")}


def apply(v, spec):
    for f, w in macro(spec["macro"]):
        i, d = target(f)
        v[i] += d * w
    for n, w in spec.get("detail", {}).items():
        n = FORM.get(n, n)
        # "x-" stands for both sides
        for k in ([n] if n in _names() else ["l-" + n, "r-" + n]):
            i, d = target(_names()[k])
            v[i] += d * w
    return v


@_once
def face_unit(n):
    return target(PACK + f"targets/faceunits/{n}.target")


@_once
def rig():
    return json.load(open(DATA + "rigs/standard/rig.game_engine.json"))


@_once
def weights():
    """Dense (vertices, bones) weights and the bone names."""
    w = json.load(open(DATA + "rigs/standard/weights.game_engine.json"))["weights"]
    n = [b for b in rig() if b != "Root"]
    m = np.zeros((19158, len(n)))
    for j, b in enumerate(n):
        if w.get(b):
            a = np.array(w[b])
            m[a[:, 0].astype(int), j] = a[:, 1]
    return m / np.maximum(m.sum(1, keepdims=True), 1e-9), n


def joints(v):
    return {k[6:]: v[i].mean(0) for k, i in groups().items() if k.startswith("joint-")}


@_once
def mhclo(path):
    """A fitted asset: three base vertices, weights and a scaled offset for each vertex."""
    sc, rows, on, obj, dele = {}, [], False, None, []
    mode = None
    for l in open(path, encoding="utf-8", errors="replace"):
        p = l.split()
        if not p or p[0].startswith("#"):
            continue
        if p[0] in ("x_scale", "y_scale", "z_scale"):
            sc[p[0][0]] = (int(p[1]), int(p[2]), float(p[3]))
        elif p[0] == "obj_file":
            obj = p[1]
        elif p[0] == "verts":
            mode = "v"
        elif p[0] in ("delete_verts", "weights"):
            mode = p[0]
        elif mode == "v" and (p[0].isdigit()):
            x = [float(q) for q in p]
            rows.append(x if len(x) >= 9 else [x[0]] * 3 + [1, 0, 0, 0, 0, 0])
    r = np.array(rows)
    v, vt, f, ft, g = read_obj(os.path.join(os.path.dirname(path), obj))
    return dict(i=r[:, :3].astype(int), w=r[:, 3:6], d=r[:, 6:9], sc=sc, vt=vt, f=f, ft=ft, n=len(v))


def asset(kind, name):
    return mhclo(glob.glob(PACK + f"{kind}/{name}/*.mhclo")[0])


def fit(a, v):
    s = np.array([abs(v[a["sc"][c][0], k] - v[a["sc"][c][1], k]) / a["sc"][c][2] if c in a["sc"] else .1
                  for k, c in enumerate("xyz")])
    return (v[a["i"]] * a["w"][..., None]).sum(1) + a["d"] * s


def fit_weights(a, W):
    w = (W[a["i"]] * np.clip(a["w"], 0, None)[..., None]).sum(1)
    return w / np.maximum(w.sum(1, keepdims=True), 1e-9)
