# SPDX-License-Identifier: Apache-2.0
"""Light far versions of finished buildings: few flat faces, and one picture that has all the rest in it.
Large flat pieces of walls and roofs stay as faces. Windows, doors, frames, benches and stones are painted on them, as they
look from straight in front. Loose things that stand out, a chimney pot or a column, become boxes.
Usage: blender -b -P far.py -- <bundle folder of the models> <out folder> [_lod1|_lod2] [names...]
Open things do not suit it: bridges, piers, frames, thatch. Towers with a gallery or a cross only get a _lod2, for phones and from 600 m on."""
import json, math, os, struct, sys
import bpy
import numpy as np
from mathutils import Vector as V
from mathutils.bvhtree import BVHTree
from mathutils.geometry import tessellate_polygon
from PIL import Image
from scipy import ndimage
from scipy.sparse import coo_matrix
from scipy.spatial import cKDTree
from scipy.sparse.csgraph import connected_components

DEEP = .32                                              # what lies this far before or behind a wall is painted on it
PLAIN = 3.2                                             # square metres that a face needs to be seen from half a kilometre
WAVE = .13                                              # so far a surface may swing and still be one face
SIDE = 1024                                             # of the picture
CELL = .05                                              # metres, for the outline of a face
KIND = {5120: "i1", 5121: "u1", 5122: "i2", 5123: "u2", 5125: "u4", 5126: "f4"}
WIDE = {"SCALAR": 1, "VEC2": 2, "VEC3": 3, "VEC4": 4}

# ---------- reading ----------
def to_line(c): return np.where(c <= .04045, c / 12.92, ((c + .055) / 1.055) ** 2.4)
def to_eye(c): return np.where(c <= .0031308, c * 12.92, 1.055 * np.maximum(c, 1e-9) ** (1 / 2.4) - .055)

class Picture:
    """A picture with all its smaller copies, linear."""
    def __init__(s, file, colour):
        a = np.asarray(Image.open(file).convert("RGBA"), np.float32) / 255
        if colour: a = np.concatenate([to_line(a[..., :3]), a[..., 3:]], -1).astype(np.float32)
        s.steps = [a]
        while min(s.steps[-1].shape[:2]) > 1:
            b = s.steps[-1]; h, w = b.shape[0] // 2 * 2, b.shape[1] // 2 * 2; b = b[:h, :w]; s.steps.append((b[::2, ::2] + b[1::2, ::2] + b[::2, 1::2] + b[1::2, 1::2]) / 4)
    def at(s, uv, step):
        out = np.empty((len(uv), 4), np.float32); step = np.clip(np.round(step).astype(int), 0, len(s.steps) - 1)
        for k in np.unique(step):
            q = step == k; a = s.steps[k]; h, w = a.shape[:2]; x, y = uv[q, 0] * w - .5, uv[q, 1] * h - .5; i, j = np.floor(x).astype(int), np.floor(y).astype(int); fx, fy = (x - i)[:, None], (y - j)[:, None]
            g = lambda j_, i_: a[j_ % h, i_ % w]; out[q] = (g(j, i) * (1 - fx) + g(j, i + 1) * fx) * (1 - fy) + (g(j + 1, i) * (1 - fx) + g(j + 1, i + 1) * fx) * fy
        return out

class Building:
    """All triangles of a file that stand still, with what is painted on them."""
    def __init__(s, file):
        b = open(file, "rb").read(); n = struct.unpack_from("<I", b, 12)[0]; s.j = j = json.loads(b[20:20 + n]); s.bin = b[28 + n:]; s.dir = os.path.dirname(file)
        P, N, U, C, M, F, o = [], [], [], [], [], [], 0; s.still = [x for x in j["nodes"] if "mesh" in x and x["name"].split(".")[0] not in ("fall", "steam", "pool") and not any(k in x for k in ("translation", "rotation", "scale", "matrix"))]
        for x in s.still:
            for p in j["meshes"][x["mesh"]]["primitives"]:
                a = p["attributes"]; v = s.list(a["POSITION"]); k = len(v); i = s.list(p["indices"]).reshape(-1, 3).astype(np.int64)
                P.append(v); N.append(s.list(a["NORMAL"])); U.append(s.list(a["TEXCOORD_0"]) if "TEXCOORD_0" in a else np.zeros((k, 2), "f4")); C.append(s.list(a["COLOR_0"])[:, :3] if "COLOR_0" in a else np.ones((k, 3), "f4")); F.append(i + o); M.append(np.full(len(i), p["material"])); o += k
        s.P, s.N, s.U, s.C, s.F, s.M = (np.concatenate(q) for q in (P, N, U, C, F, M)); s.pics = {}
        T = s.P[s.F]; c = np.cross(T[:, 1] - T[:, 0], T[:, 2] - T[:, 0]).astype(np.float64); L = np.linalg.norm(c, axis=1); ok = L > 1e-7; s.F, s.M, c, L = s.F[ok], s.M[ok], c[ok], L[ok]; s.n, s.area = c / L[:, None], L / 2
        # dots of the picture per metre, for each triangle
        T, u = s.P[s.F], s.U[s.F]; s.dense = np.sqrt(np.abs(np.linalg.det(np.stack([u[:, 1] - u[:, 0], u[:, 2] - u[:, 0]], 1).astype(np.float64))) / 2 / s.area + 1e-12)
        # rows of round tiles count as the slope they lie on
        s.wavy = np.array([j["materials"][m]["name"].startswith(("roof", "straw")) for m in s.M]); s.slope = s.n.copy(); w = np.flatnonzero(s.wavy)
        if len(w):
            t = cKDTree(T[w].mean(1)); up = np.where(s.n[w, 1:2] > .2, 1, 0) * s.n[w] * s.area[w, None]
            for k, near in zip(w, t.query_ball_point(T[w].mean(1), .7)):
                if s.n[k, 1] < 0: continue
                near = np.array(near); near = near[s.n[w[near]] @ s.n[k] > .1]; v = up[near].sum(0); L = np.linalg.norm(v)
                if L > 1e-6: s.slope[k] = v / L
        s.leaf = np.array([j["materials"][m].get("alphaMode", "OPAQUE") != "OPAQUE" for m in s.M])
    def list(s, i):
        a = s.j["accessors"][i]; v = s.j["bufferViews"][a["bufferView"]]; t = np.dtype(KIND[a["componentType"]]); w = WIDE[a["type"]]; o = v.get("byteOffset", 0) + a.get("byteOffset", 0); q = v.get("byteStride") or t.itemsize * w
        d = np.ndarray((a["count"], w), t, s.bin, o, (q, t.itemsize)).copy(); d = d / np.float32(np.iinfo(t).max) if a.get("normalized") else d
        return d
    def picture(s, i, colour):
        f = s.j["images"][s.j["textures"][i]["source"]]["uri"]
        if (f, colour) not in s.pics: s.pics[f, colour] = Picture(os.path.join(s.dir, f), colour)
        return s.pics[f, colour]
    def look(s, tri, at, per):
        """Colour, share of what is solid, and roughness of points on triangles, seen with so many dots per metre."""
        c, solid, rough = np.zeros((len(tri), 3), np.float32), np.ones(len(tri), np.float32), np.full(len(tri), .9, np.float32); T = s.P[s.F[tri]].astype(np.float64); a, b, q = T[:, 1] - T[:, 0], T[:, 2] - T[:, 0], at - T[:, 0]
        aa, ab, bb, qa, qb = ((x * y).sum(1) for x, y in ((a, a), (a, b), (b, b), (q, a), (q, b))); D = np.maximum(aa * bb - ab * ab, 1e-14); v, w = (bb * qa - ab * qb) / D, (aa * qb - ab * qa) / D; k = np.stack([1 - v - w, v, w], 1)[..., None]
        uv, shade = (s.U[s.F[tri]] * k).sum(1), (s.C[s.F[tri]] * k).sum(1)
        for m in np.unique(s.M[tri]):
            q = s.M[tri] == m; x = s.j["materials"][m]; p = x.get("pbrMetallicRoughness", {}); col = np.tile(np.array(p.get("baseColorFactor", [1, 1, 1, 1]), np.float32), (q.sum(), 1)); r = np.full(q.sum(), p.get("roughnessFactor", 1), np.float32)
            for key in ("baseColorTexture", "metallicRoughnessTexture"):
                if key in p:
                    t = s.picture(p[key]["index"], key[0] == "b"); g = t.at(uv[q], np.log2(np.maximum(s.dense[tri[q]] * t.steps[0].shape[0] / per, 1)))
                    if key[0] == "b": col = col * g
                    else: r = r * g[:, 1]
            glow = np.array(x.get("emissiveFactor", [0, 0, 0]), np.float32); c[q] = col[:, :3] * shade[q] + glow * .5; solid[q] = col[:, 3] if x.get("alphaMode", "OPAQUE") != "OPAQUE" else 1; rough[q] = r
        return c, solid, rough

# ---------- what is seen ----------
def around(n):
    out = []
    for i in range(n): z = -.12 + 1.10 * (i + .5) / n; a = i * 2.39996; r = math.sqrt(max(0, 1 - z * z)); out.append(V((r * math.cos(a), z, r * math.sin(a))))
    return out
def outside(b, tree, n=90):
    """Which triangles anybody can see from outside."""
    ways = around(n); D = np.array([tuple(d) for d in ways]); T = b.P[b.F].astype(np.float64); c = T.mean(1); out = np.zeros(len(T), bool); face = b.n @ D.T
    for i in range(len(T)):
        spots = [c[i]] + ([c[i] + (p - c[i]) * .9 for p in T[i]] if b.area[i] > .05 else [])
        for d in np.argsort(-face[i]):
            if face[i, d] < .05: break
            if any(tree.ray_cast(V(p + b.n[i] * .006), ways[d])[0] is None for p in spots): out[i] = True; break
    return out

# ---------- flat pieces ----------
def frame(n):
    """Across and up in a plane."""
    u = np.cross([0, 1, 0], n) if abs(n[1]) < .97 else np.array([1., 0, 0]); u /= np.linalg.norm(u); return u, np.cross(n, u)
def planes(b, use):
    """Triangles that lie nearly in one plane, the largest planes first."""
    T = b.P[b.F].astype(np.float64); left = use & ~b.leaf; order = np.argsort(-b.area); out = []
    for i in order:
        if not left[i] or b.area[i] < .02: continue
        # the plane where most of the surface lies, not that of the one large triangle
        like = left & (b.slope @ b.slope[i] > .985); d = (T @ b.slope[i]); mid = d.mean(1); near = like & (np.abs(d - mid[i]).max(1) < DEEP * 1.5)
        n = (b.slope[near] * b.area[near, None]).sum(0); n /= np.linalg.norm(n); n = b.slope[i] if n @ b.slope[i] < .99 else n; d = T @ n; mid = d.mean(1); k = np.argsort(mid[near]); w = np.cumsum(b.area[near][k]); at = mid[near][k][np.searchsorted(w, w[-1] / 2)]
        e = np.abs(d - at).max(1); c = b.slope @ n; mine = left & ((c > .97) & (e < DEEP) | (c > .80) & (e < np.where(b.wavy, WAVE * 1.7, WAVE))); mine[i] = True; left &= ~mine; out.append((n, at, np.flatnonzero(mine)))
    return out
def cover(tris, lo, shape, cell):
    """Cells of a grid whose middle lies in one of the triangles."""
    m = np.zeros(shape, bool)
    for t in (tris - lo) / cell - .5:
        (x0, y0), (x1, y1) = np.maximum(np.ceil(t.min(0) - 1e-6), 0).astype(int), np.minimum(np.floor(t.max(0) + 1e-6), [shape[1] - 1, shape[0] - 1]).astype(int)
        if x1 < x0 or y1 < y0: continue
        X, Y = np.meshgrid(np.arange(x0, x1 + 1), np.arange(y0, y1 + 1)); e = [(q[0] - p[0]) * (Y - p[1]) - (q[1] - p[1]) * (X - p[0]) for p, q in ((t[0], t[1]), (t[1], t[2]), (t[2], t[0]))]; e = np.array(e)
        m[y0:y1 + 1, x0:x1 + 1] |= (e >= -1e-6).all(0) | (e <= 1e-6).all(0)
    return m
def filled(m, most):
    """Closes small holes. A large one is the way into a porch."""
    name, count = ndimage.label(~m); big = np.bincount(name.ravel()) > most; big[name[0, 0]] = True; big[0] = False; return ~big[name]
def outline(m):
    """Lines round the cells of a mask, the outer one first against the clock, holes with it."""
    m = np.pad(m, 1); step = {}
    H, W = m.shape
    for (dy, dx, a, b) in ((-1, 0, (0, 0), (1, 0)), (1, 0, (1, 1), (0, 1)), (0, 1, (1, 0), (1, 1)), (0, -1, (0, 1), (0, 0))):
        o = np.zeros_like(m); o[1:-1, 1:-1] = m[1:-1, 1:-1] & ~m[1 + dy:H - 1 + dy, 1 + dx:W - 1 + dx]
        for y, x in zip(*np.nonzero(o)): step.setdefault((x + a[0] - 1, y + a[1] - 1), []).append((x + b[0] - 1, y + b[1] - 1))
    out = []
    while step:
        s = min(step); ring = [s]; p = s; last = None
        while True:
            q = step[p]; k = 0
            if len(q) > 1 and last: k = min(range(len(q)), key=lambda i: (q[i][0] - p[0]) * -last[1] + (q[i][1] - p[1]) * last[0])
            nxt = q.pop(k); last = (nxt[0] - p[0], nxt[1] - p[1])
            if not q: del step[p]
            p = nxt
            if p == s: break
            ring.append(p)
        out.append(np.array(ring, float))
    return out
def plainer(r, off):
    """A ring with only the corners it needs (Douglas and Peucker)."""
    a = int(np.argmin(r.sum(1))); r = np.roll(r, -a, 0); b = int(np.argmax(((r - r[0]) ** 2).sum(1)))
    def go(p):
        if len(p) < 3: return [p[0]]
        d = p[-1] - p[0]; L = np.hypot(*d); e = np.abs(d[0] * (p[:, 1] - p[0, 1]) - d[1] * (p[:, 0] - p[0, 0])) / L if L > 1e-9 else np.hypot(*(p - p[0]).T); k = int(np.argmax(e))
        return go(p[:k + 1]) + go(p[k:]) if e[k] > off else [p[0]]
    return np.array(go(r[:b + 1]) + go(np.vstack([r[b:], r[:1]])))
def straight(r, off):
    """Which corners of a ring are needed."""
    keep = np.ones(len(r), bool)
    while keep.sum() > 3:
        i = np.flatnonzero(keep); p, a, c = r[i], r[np.roll(i, 1)], r[np.roll(i, -1)]; d = c - a; L = np.maximum(np.hypot(*d.T), 1e-9); e = np.abs(d[:, 0] * (p[:, 1] - a[:, 1]) - d[:, 1] * (p[:, 0] - a[:, 0])) / L; k = int(np.argmin(e))
        if e[k] > off: break
        keep[i[k]] = False
    return keep
def size(r): x, y = r.T[:2]; return (x @ np.roll(y, -1) - y @ np.roll(x, -1)) / 2

def wider(r, by=.04):
    """A ring a little larger, so that no light falls through between two faces."""
    a, c = r - np.roll(r, 1, 0), np.roll(r, -1, 0) - r; L = lambda d: d[:, :2] / np.maximum(np.hypot(d[:, 0], d[:, 1]), 1e-9)[:, None]; p, q = L(a), L(c); n, m = np.stack([p[:, 1], -p[:, 0]], 1), np.stack([q[:, 1], -q[:, 0]], 1); k = (n + m) / np.maximum(1 + (n * m).sum(1), .4)[:, None]; out = r.copy(); out[:, :2] += k * by * np.sign(size(r)); return out
def gaps(b, use, faces, own, off):
    """Smaller faces where a tower or a dome is still open."""
    P, F = [], []
    for n, u, w, at, rings in faces:
        o = len(P); P += [tuple(p) for p in np.vstack(rings) @ np.stack([u, w, n])]; F += [tuple(o + k for k in t) for t in tessellate_polygon([[V((*p[:2], 0)) for p in r] for r in rings])]
    tree = BVHTree.FromPolygons(P, F); T = b.P[b.F].astype(np.float64); part = parts(b); big = np.zeros(part.max() + 1, bool)
    for p in np.unique(part[use]): t = T[part == p].reshape(-1, 3); big[p] = np.sort(np.ptp(t, 0))[1] > 2.2 and b.area[part == p].sum() > 6
    rest = use & big[part] & ~b.leaf; c = T.mean(1)
    for i in np.flatnonzero(rest): h = tree.find_nearest(V(c[i])); rest[i] = h[3] is None or h[3] > .10
    return flats(b, rest, .12, off, 1) if rest.any() else ([], [], None)

def flats(b, use, least, off, thin=0):
    """Faces for the large flat pieces: (normal, across, up, distance, rings of across, up, distance in metres), and the triangles they stand for."""
    out = []; T = b.P[b.F].astype(np.float64); done = np.zeros(len(T), bool); own = []
    for n, at, mine in planes(b, use):
        if b.area[mine].sum() < least * .5 or thin and b.area[mine].sum() < .1: continue
        u, w = frame(n); q = np.stack([T[mine] @ u, T[mine] @ w], -1); lo = q.reshape(-1, 2).min(0) - 1.0; shape = tuple(np.ceil((q.reshape(-1, 2).max(0) + 1.0 - lo) / CELL).astype(int)[::-1])
        m = cover(q, lo, shape, CELL); k = 1 if thin else int(.2 / CELL)
        # windows and gaps are closed, bars and battens fall away
        m = ndimage.binary_closing(m, np.ones((2 * k + 1, 2 * k + 1))); m = m if thin else filled(m, 1.2 / CELL ** 2); j = 0 if thin else 2; m = ndimage.binary_opening(m, np.ones((2 * j + 1, 2 * j + 1)))
        name, count = ndimage.label(m); corners = q.reshape(-1, 2); high = (T[mine] @ n).ravel(); mid = q.mean(1); where = name[tuple(np.clip(((mid - lo) / CELL).astype(int)[:, ::-1], 0, np.array(shape) - 1).T)]
        for i in range(1, count + 1):
            one = name == i
            if one.sum() * CELL ** 2 < least or ndimage.distance_transform_cdt(one, "chessboard").max() * CELL * 2 < (.1 if thin else .3): continue
            rings = []
            for r in outline(one):
                if abs(size(r)) * CELL ** 2 < (least if len(rings) == 0 else 1.0): continue
                r = plainer(r, off / CELL) * CELL + lo
                # back onto the true corners, so that faces meet
                d = np.hypot(*(r[:, None] - corners[None]).transpose(2, 0, 1)); g = (d + np.abs(high - at) * .15).argmin(1); true = (d[np.arange(len(r)), g] < CELL * 2.4) & (not b.wavy[mine].mean() > .5); r = np.column_stack([np.where(true[:, None], corners[g], r), np.where(true & (np.abs(high[g] - at) < WAVE), high[g], at)]); r = r[straight(r[:, :2], .07)]
                r = np.array([p for p, l in zip(r, np.roll(r, 1, 0)) if np.hypot(*(p - l)[:2]) > .03])
                if len(r) > 2: rings.append(r)
            if not rings: continue
            rings.sort(key=lambda r: -abs(size(r))); rings[0] = wider(rings[0]); out.append((n, u, w, at, rings)); own.append(mine[where == i]); done[own[-1]] = True
    return out, own, done

# ---------- loose things ----------
def parts(b):
    """Which triangles hang together."""
    key = np.round(b.P * 500).astype(np.int64); _, at = np.unique(key, axis=0, return_inverse=True); at = at.ravel()[b.F]; k = at.max() + 1; g = coo_matrix((np.ones(len(at) * 2), (np.r_[at[:, 0], at[:, 0]], np.r_[at[:, 1], at[:, 2]])), (k, k)); return connected_components(g, False)[1][at[:, 0]]
def loose(b, use, done, most, tall):
    """Boxes and posts for the things that are not on any face but stand out."""
    part = parts(b)
    T = b.P[b.F].astype(np.float64); found = []
    whole = np.bincount(part, b.area, part.max() + 1); kept = np.bincount(part, b.area * done, part.max() + 1); shows = np.bincount(part, b.area * (use & ~b.leaf), part.max() + 1)
    for p in np.flatnonzero((kept < whole * .3) & (shows > .15)):
        q = part == p; pts = T[q].reshape(-1, 3); lo, hi = pts.min(0), pts.max(0); h = hi[1] - lo[1]
        if h < tall or hi[1] < .6: continue
        # the way it stands, by the least ground it needs
        best = min(((np.ptp(pts[:, 0] * math.cos(a) + pts[:, 2] * math.sin(a)) * np.ptp(pts[:, 2] * math.cos(a) - pts[:, 0] * math.sin(a)), a) for a in np.linspace(0, math.pi / 2, 19)[:-1])); a = best[1]
        u, w = np.array([math.cos(a), 0, math.sin(a)]), np.array([-math.sin(a), 0, math.cos(a)]); x, z = pts @ u, pts @ w; wide, thick = np.ptp(x), np.ptp(z)
        if min(wide, thick) < .14 or max(wide, thick) > 6: continue
        # a thing with holes in it would become a block
        full = np.bincount(np.zeros(q.sum(), int), b.area[q])[0] / (2 * (wide + thick) * h + 2 * wide * thick)
        if full < .55: continue
        n = b.n[q]; round_ = (np.abs(n @ u) > .97) * b.area[q] + (np.abs(n @ w) > .97) * b.area[q]; round_ = round_.sum() < .45 * (b.area[q] * (np.abs(n[:, 1]) < .5)).sum(); found.append((h * max(wide, thick) * (1.6 if hi[1] > 4 else 1), u, w, x.min(), x.max(), z.min(), z.max(), lo[1], hi[1], round_, np.flatnonzero(q)))
    out, own = [], []
    for _, u, w, x0, x1, z0, z1, y0, y1, round_, q in sorted(found, key=lambda f: -f[0])[:most]:
        c = [(x0, z0), (x0, z1), (x1, z1), (x1, z0)]
        if round_ and x1 - x0 > .5: c = [((x0 + x1) / 2 + (x1 - x0) / 2 * 1.04 * math.cos(-i * math.pi / 3), (z0 + z1) / 2 + (z1 - z0) / 2 * 1.04 * math.sin(-i * math.pi / 3)) for i in range(6)]
        P = [np.array(u * x + w * z) for x, z in c]; mid = sum(P) / len(P)
        for i in range(len(P)):
            p, r = P[i], P[(i + 1) % len(P)]; n = np.cross([0, 1, 0], r - p); n /= np.linalg.norm(n)
            if n @ (p - mid) < 0: n = -n; p, r = r, p
            a, up = frame(n); out.append((n, a, up, n @ p, [np.array(sorted([(p @ a, y0, n @ p), (r @ a, y0, n @ p)]) + sorted([(p @ a, y1, n @ p), (r @ a, y1, n @ p)])[::-1])])); own.append(q)
        if y1 < 7: n = np.array([0., 1, 0]); a, up = frame(n); out.append((n, a, up, y1, [ccw(np.array([(p @ a, p @ up, y1) for p in P]))])); own.append(q)
    return out, own
def ccw(r): return r if size(r) > 0 else r[::-1]

def shown(faces, own, least=.03):
    """Leaves out faces that the others hide, as walls between two houses are and the undersides of roofs."""
    P, F, of = [], [], []
    for i, (n, u, w, at, rings) in enumerate(faces):
        o = len(P); flat = np.vstack(rings); P += [tuple(p) for p in flat @ np.stack([u, w, n])]
        for t in tessellate_polygon([[V((*p[:2], 0)) for p in r] for r in rings]): F.append(tuple(o + k for k in t)); of.append(i)
    tree = BVHTree.FromPolygons(P, F); ways = [d for d in around(160) if d.y > -.03]; keep = []; T = np.array(P)[np.array(F)]; of = np.array(of); rng = np.random.default_rng(1)
    for i, f in enumerate(faces):
        t = T[of == i]; a = np.linalg.norm(np.cross(t[:, 1] - t[:, 0], t[:, 2] - t[:, 0]), axis=1); k = rng.choice(len(t), 60, p=a / a.sum()); r = rng.random((60, 2)); r = np.where(r.sum(1, keepdims=True) > 1, 1 - r, r); q = t[k, 0] + (t[k, 1] - t[k, 0]) * r[:, :1] + (t[k, 2] - t[k, 0]) * r[:, 1:]; q = q[q[:, 1] > -.6]; n = V(f[0]); front = [d for d in ways if d.dot(n) > .08]
        if len(q) and np.mean([any(tree.ray_cast(V(p) + n * .01, d)[0] is None for d in front) for p in q]) > least: keep.append(i)
    return [faces[i] for i in keep], [own[i] for i in keep]

# ---------- round things ----------
def domes(b, use, most=90):
    """Things that are round in two ways keep their shape with fewer faces and get a picture wrapped round them: (corners, normals, faces, places on it, middle, reach, triangles), and all their triangles."""
    part = parts(b); T = b.P[b.F].astype(np.float64); out, gone = [], np.zeros(len(T), bool)
    for p in np.unique(part[use & ~b.leaf & ~b.wavy]):
        q = part == p; pts = T[q].reshape(-1, 3); wide = np.ptp(pts, 0); n, a = b.n[q], b.area[q]
        if np.sort(wide)[1] < 1.5 or a.sum() < 4 or len(np.unique(np.round(n * 12), axis=0)) < 40: continue
        # a large share looks neither up nor to the side
        lean = (np.abs(n[:, 1]) > .15) & (np.abs(n[:, 1]) < .95); big = np.bincount(np.unique(np.round(n[lean] * 6), axis=0, return_inverse=True)[1].ravel(), a[lean]) if lean.any() else np.zeros(1)
        if a[lean].sum() < .45 * a.sum() or big.max() > .2 * a.sum(): continue
        k, i = np.unique(np.round(pts, 3), axis=0, return_inverse=True); me = bpy.data.meshes.new("d"); me.from_pydata([tuple(x) for x in k], [], [tuple(x) for x in i.reshape(-1, 3).tolist() if len(set(x)) == 3]); ob = bpy.data.objects.new("d", me); bpy.context.scene.collection.objects.link(ob); m = ob.modifiers.new("d", "DECIMATE"); m.ratio = min(1, most / q.sum())
        e = ob.evaluated_get(bpy.context.evaluated_depsgraph_get()).to_mesh(); e.calc_loop_triangles(); P = np.array([v.co[:] for v in e.vertices]); N = np.array([v.normal[:] for v in e.vertices]); F = np.array([t.vertices[:] for t in e.loop_triangles])
        c = np.array([(P[:, 0].min() + P[:, 0].max()) / 2, P[:, 1].min(), (P[:, 2].min() + P[:, 2].max()) / 2]); d = P - c; flat = np.hypot(d[:, 0], d[:, 2]); az, el = np.arctan2(d[:, 2], d[:, 0]) / (2 * math.pi) % 1, np.arctan2(d[:, 1], flat) / (math.pi / 2); at, p2, n2, uv2, f2 = {}, [], [], [], []
        for t in F:
            z = az[t].copy(); pole = flat[t] < .05 * flat.max()
            if np.ptp(z[~pole]) > .5: z[z < .5] += 1        # over the seam
            if pole.any() and not pole.all(): z[pole] = z[~pole].mean()
            for v, zz in zip(t, z):
                k_ = (int(v), round(float(zz), 3))
                if k_ not in at: at[k_] = len(p2); p2.append(P[v]); n2.append(N[v]); uv2.append((zz / 1.5, max(0, el[v])))
                f2.append(at[k_])
        out.append((np.array(p2), np.array(n2), np.array(f2).reshape(-1, 3), np.array(uv2), c, float(np.linalg.norm(d, axis=1).max()), np.flatnonzero(q))); gone |= q
    return out, gone

# ---------- picture ----------
def packed(boxes, side, gap=4):
    """Places for all boxes on shelves and how many dots a metre gets."""
    def lay(k):
        x = y = tall = 0; out = {}
        for i in sorted(range(len(boxes)), key=lambda i: -boxes[i][1]):
            w, h = (int(math.ceil(s * k)) + 2 * gap for s in boxes[i])
            if x + w > side: x, y, tall = 0, y + tall, 0
            if w > side or y + h > side: return None
            out[i] = (x + gap, y + gap, w - 2 * gap, h - 2 * gap); x += w; tall = max(tall, h)
        return out
    lo, hi = 1.0, 60.0
    for _ in range(24): k = (lo + hi) / 2; lo, hi = (k, hi) if lay(k) else (lo, k)
    return lay(lo), lo
def paint(b, faces, own, side, tops=()):
    """The picture of all faces. A ray from in front finds what is painted on each dot; other faces do not count."""
    boxes = []; turn = []
    for n, u, w, at, rings in faces:
        s = np.ptp(rings[0][:, :2], 0); t = s[1] > s[0]; turn.append(t); boxes.append((s[1], s[0]) if t else (s[0], s[1]))
    boxes += [(1.5 * 2 * math.pi * t[5] * .9, t[5] * 1.5) for t in tops]; where, per = packed(boxes, side); C, R, K = np.zeros((side, side, 3), np.float32), np.full((side, side), .9, np.float32), np.zeros((side, side), bool); T = [tuple(p) for p in b.P.tolist()]; F = b.F.tolist(); held = {}
    for i, q in enumerate(own):
        for t in q: held[int(t)] = i
    free = [t for t in range(len(F)) if t not in held]; uvs = []; loose_ = np.array([t not in held for t in range(len(F))])
    lo_, hi_ = b.P[b.F].min(1), b.P[b.F].max(1)
    for i, (n, u, w, at, rings) in enumerate(faces):
        x, y, wide, high = where[i]; lo = rings[0][:, :2].min(0); q = np.unique(np.concatenate([own[i], np.flatnonzero(loose_), np.flatnonzero((np.abs(b.P[b.F] @ n - at).max(1) < DEEP * 1.6) & (b.n @ n > .9))])); tree = BVHTree.FromPolygons(T, [F[t] for t in q]); S = 2; g = (np.stack(np.meshgrid(np.arange(-2 * S, (wide + 2) * S), np.arange(-2 * S, (high + 2) * S)), -1).reshape(-1, 2) + .5) / S / per
        ab = lo + (g[:, ::-1] if turn[i] else g); o = ab @ np.stack([u, w]) + n * at; start = 1.0 if abs(n[1]) < .5 else .5; d = V(-n); hit, pos = np.full(len(o), -1), np.zeros((len(o), 3)); mix = np.zeros((len(o), 5), np.float32)
        wait = np.arange(len(o)); s0 = np.full(len(o), start)
        for _ in range(5):                              # through the gaps between leaves
            tri, p = np.full(len(wait), -1), np.zeros((len(wait), 3))
            for k, z in enumerate(wait):
                h = tree.ray_cast(V(o[z] + n * s0[z]), d, s0[z] + DEEP + .2)
                if h[2] is None: h = tree.ray_cast(V(o[z] + n * s0[z]), d, s0[z] + 1.6)
                if h[2] is not None: tri[k] = q[h[2]]; p[k] = h[0]
            ok = tri >= 0; wait, tri, p = wait[ok], tri[ok], p[ok]
            if not len(wait): break
            back = b.n[tri] @ n < -.05; c, a, r = b.look(tri, p, per * S); a = np.where(back & ~b.leaf[tri], 0, a); k = a > .5; mix[wait[k]] = np.column_stack([c, r, np.ones(len(c))])[k]; s0[wait] = (p @ n) - (o[wait] @ n) - .004; wait = wait[~k]
        h, l = (high + 4) * S, (wide + 4) * S; m = mix.reshape(h, l, 5); m = (m[::2, ::2] + m[1::2, ::2] + m[::2, 1::2] + m[1::2, 1::2]) / 4; full = m[..., 4] > .4
        if not full.any(): full[:] = True; m[..., 4] = 1
        m = m[..., :4] / np.maximum(m[..., 4:], 1e-3); j = ndimage.distance_transform_edt(~full, return_distances=False, return_indices=True); m = m[tuple(j)]
        C[y - 2:y + high + 2, x - 2:x + wide + 2], R[y - 2:y + high + 2, x - 2:x + wide + 2] = m[..., :3], m[..., 3]; K[y - 2:y + high + 2, x - 2:x + wide + 2] = True
        uvs.append(lambda r, lo=lo, x=x, y=y, t=turn[i]: (np.array([x, y]) + ((r - lo)[:, ::-1] if t else (r - lo)) * per) / side)
    spots = []
    for (_, _, _, _, mid, far_, q), (x, y, wide, high) in zip(tops, where_(where, len(faces))):
        S = 2; X, Y = np.meshgrid((np.arange(-2 * S, (wide + 2) * S) + .5) / S / wide, (np.arange(-2 * S, (high + 2) * S) + .5) / S / high); a, e = X.ravel() * 1.5 * 2 * math.pi, np.clip(Y.ravel(), .004, .996) * math.pi / 2; d = np.stack([np.cos(a) * np.cos(e), np.sin(e), np.sin(a) * np.cos(e)], 1); o = mid + d * far_ * 1.5; tree = BVHTree.FromPolygons(T, [F[t] for t in q]); hit = [tree.ray_cast(V(p), V(-w)) for p, w in zip(o, d)]; ok = np.array([h[2] is not None for h in hit]); mix = np.zeros((len(o), 5), np.float32)
        tri, p = q[[h[2] for h in hit if h[2] is not None]], np.array([h[0][:] for h in hit if h[2] is not None]); c, _, r = b.look(tri, p, per * S); mix[ok] = np.column_stack([c, r, np.ones(len(c))]); m = mix.reshape((high + 4) * S, (wide + 4) * S, 5); m = (m[::2, ::2] + m[1::2, ::2] + m[::2, 1::2] + m[1::2, 1::2]) / 4; full = m[..., 4] > .4; m = m[..., :4] / np.maximum(m[..., 4:], 1e-3); j = ndimage.distance_transform_edt(~full, return_distances=False, return_indices=True); m = m[tuple(j)]
        C[y - 2:y + high + 2, x - 2:x + wide + 2], R[y - 2:y + high + 2, x - 2:x + wide + 2] = m[..., :3], m[..., 3]; K[y - 2:y + high + 2, x - 2:x + wide + 2] = True; spots.append((x / side, y / side, wide / side, high / side))
    j = ndimage.distance_transform_edt(~K, return_distances=False, return_indices=True); return C[tuple(j)], R[tuple(j)], uvs, per, spots
def where_(where, n): return [where[i] for i in range(n, len(where))]

# ---------- writing ----------
def bring(j, parts, b):
    """What moves comes over as it is, with its own materials."""
    old = b.j; seen_ = {}
    def one(kind, i):
        if (kind, i) in seen_: return seen_[kind, i]
        x = json.loads(json.dumps(old[kind][i]))
        if kind == "accessors": x["bufferView"] = one("bufferViews", x["bufferView"])
        if kind == "bufferViews": o = x.get("byteOffset", 0); d = b.bin[o:o + x["byteLength"]]; x["byteOffset"] = sum(map(len, parts)); x["buffer"] = 0; parts.append(d + b"\0" * (-len(d) % 4))
        if kind == "textures": x["source"] = one("images", x["source"]); x["sampler"] = 0
        if kind == "materials":
            for t in [x.get("normalTexture"), x.get("emissiveTexture"), x.get("occlusionTexture")] + [x.get("pbrMetallicRoughness", {}).get(k) for k in ("baseColorTexture", "metallicRoughnessTexture")]:
                if t: t["index"] = one("textures", t["index"])
        if kind == "meshes":
            for p in x["primitives"]: p["attributes"] = {k: one("accessors", v) for k, v in p["attributes"].items()}; p["indices"] = one("accessors", p["indices"]); p["material"] = one("materials", p["material"])
        j[kind].append(x); seen_[kind, i] = len(j[kind]) - 1; return seen_[kind, i]
    for x in old["nodes"]:
        if "mesh" in x and x not in b.still: j["nodes"].append(dict(x, mesh=one("meshes", x["mesh"]))); j["scenes"][0]["nodes"].append(len(j["nodes"]) - 1)
    j["extensionsUsed"] = old.get("extensionsUsed", []); j["buffers"][0]["byteLength"] = sum(map(len, parts))
    if not j["extensionsUsed"]: del j["extensionsUsed"]
def write(file, name, faces, uvs, b, tops=(), spots=(), off=0):
    P, N, U, I = [], [], [], []
    for (p, n, f, uv, *_), (x, y, w, h) in zip(tops, spots): I += (f + len(P)).ravel().tolist(); P += p.tolist(); N += n.tolist(); U += (uv * [w, h] + [x, y]).tolist()
    for (n, u, w, at, rings), uv in zip(faces, uvs):
        rings = [r if (size(r) > 0) == (k == 0) else r[::-1] for k, r in enumerate(rings)]; o = len(P); flat = np.vstack(rings); t = uv(flat[:, :2])
        for a, e, c in tessellate_polygon([[V((*p[:2], 0)) for p in r] for r in rings]):
            q = flat[[a, e, c]]; s = size(q)
            if abs(s) > 1e-5: I += [o + a, o + e, o + c] if s > 0 else [o + a, o + c, o + e]
        P += (flat @ np.stack([u, w, n])).tolist(); N += [n.tolist()] * len(flat); U += t.tolist()
    P, N, U, I = np.array(P, "f4"), np.array(N, "f4"), np.array(U, "f4"), np.array(I, "u2"); parts = [q + b"\0" * (-len(q) % 4) for q in (P.tobytes(), N.tobytes(), U.tobytes(), I.tobytes())]; views, o = [], 0
    for k, p in enumerate(parts): views.append(dict(buffer=0, byteOffset=o, byteLength=len(p), target=34963 if k == 3 else 34962)); o += len(p)
    j = dict(asset=dict(version="2.0", generator="fairwhirl tools/village/far.py"), scene=0, scenes=[dict(nodes=[0])], nodes=[dict(mesh=0, name="lod1", **(dict(extras=dict(off=off)) if off else {}))], meshes=[dict(name="lod1", primitives=[dict(attributes=dict(POSITION=0, NORMAL=1, TEXCOORD_0=2), indices=3, material=0)])],
             accessors=[dict(bufferView=0, componentType=5126, count=len(P), type="VEC3", min=P.min(0).tolist(), max=P.max(0).tolist()), dict(bufferView=1, componentType=5126, count=len(N), type="VEC3"), dict(bufferView=2, componentType=5126, count=len(U), type="VEC2"), dict(bufferView=3, componentType=5123, count=len(I), type="SCALAR")],
             materials=[dict(name="painted_" + name, pbrMetallicRoughness=dict(baseColorTexture=dict(index=0), metallicRoughnessTexture=dict(index=1), metallicFactor=0))], samplers=[dict(magFilter=9729, minFilter=9987)], textures=[dict(sampler=0, source=0), dict(sampler=0, source=1)],
             images=[dict(name=f"painted_{name}_{k}", uri=f"tex/painted_{name}_{k}.jpg") for k in "cr"], bufferViews=views, buffers=[dict(byteLength=o)])
    bring(j, parts, b); t = json.dumps(j, separators=(",", ":")).encode(); t += b" " * (-len(t) % 4); d = b"".join(parts); d += b"\0" * (-len(d) % 4)
    open(file, "wb").write(struct.pack("<4sII", b"glTF", 2, 28 + len(t) + len(d)) + struct.pack("<I4s", len(t), b"JSON") + t + struct.pack("<I4s", len(d), b"BIN\0") + d); return len(P), len(I) // 3

ROUND = dict(round_=True)
OWN = dict(lighthouse=ROUND, watchtower=ROUND, church=dict(ROUND, least=.3, tall=.3, most=40), cottages_a=dict(plain=True), cottages_b=dict(plain=True),
           clubhouse_manor=dict(most=36, least=1.2, away=35), clubhouse_links=dict(most=12, least=1.2, away=35))
FAR = "cottages_a cottages_b barn_red covered_bridge gatehouse halt walled_garden mill fountain house_01 house_02 house_03 house_05 house_06 house_07 house_08 house_09 house_10 house_11 house_12 house_13".split()
PLAINEST = ["clubhouse_manor", "clubhouse_links", "clubhouse", "church", "lighthouse"]  # these have a finer far version, and phones want a plainer one
def make(src, out, name, end="_lod1", least=.8, off=.12, most=24, tall=.45, side=SIDE, round_=False, away=0, plain=False):
    b = Building(f"{src}/{name}.glb"); T = [tuple(p) for p in b.P.tolist()]; solid = [t for t, l in zip(b.F.tolist(), b.leaf) if not l]; use = outside(b, BVHTree.FromPolygons(T, solid))
    tops, gone = domes(b, use); use &= ~gone; f, own, done = flats(b, use, least, off); 
    if round_: h, hown, _ = gaps(b, use, f, own, off); f, own = f + h, own + hown
    g, more = loose(b, use, done, most, tall); (faces, own), all_ = shown(f + g, own + more), len(f + g)
    c, r, uvs, per, spots = paint(b, faces, own, side, tops); os.makedirs(out + "/tex", exist_ok=True); Image.fromarray((to_eye(np.clip(c, 0, 1)) * 255 + .5).astype(np.uint8)).save(f"{out}/tex/painted_{name}_c.jpg", quality=88)
    r = np.clip(r, 0, 1); Image.fromarray((np.stack([np.ones_like(r), r, np.zeros_like(r)], -1) * 255 + .5).astype(np.uint8)).resize((side // 2, side // 2), Image.BOX).save(f"{out}/tex/painted_{name}_r.jpg", quality=84)
    n, t = write(f"{out}/{name}{end}.glb", name, faces, uvs, b, tops, spots, away); print("PIECE", name + end, "corners", len(b.P), "->", n, "triangles", len(b.F), "->", t, "faces", all_, "->", len(faces), "loose", len(g), "round", len(tops), "dots a metre %.1f" % per, flush=True)
    if plain:                                           # for half a kilometre and more, on the same picture: no pots, no dormers, but the chimneys
        top = max(f[4][0][:, 1].max() for f in faces if abs(f[0][1]) < .5); stack = lambda f: abs(f[0][1]) < .3 and f[4][0][:, 1].mean() > .68 * top and np.ptp(f[4][0][:, 1]) > 1.2
        q = [i for i, f in enumerate(faces) if (abs(size(f[4][0])) > PLAIN or stack(f)) and not any(own[i] is m for m in more)]; F = [(*faces[i][:4], [r[straight(r[:, :2], .3)] for r in faces[i][4][:1]]) for i in q]
        n, t = write(f"{out}/{name}_lod2.glb", name, F, [uvs[i] for i in q], b, tops, spots, 200); print("PIECE", name + "_lod2", "corners", n, "triangles", t, flush=True)

if __name__ == "__main__":
    a = sys.argv[sys.argv.index("--") + 1:]; src, out, a = a[0], a[1], a[2:]; end = a.pop(0) if a and a[0].startswith("_lod") else "_lod1"; a = a or (FAR if end == "_lod1" else PLAINEST)
    for n in a: make(src, out, n, end, **OWN.get(n, {}))
