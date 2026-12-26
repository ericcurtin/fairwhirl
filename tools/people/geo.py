# SPDX-License-Identifier: Apache-2.0
"""Mesh sheets in numpy: subdivide, cut along a field, thicken, sweep. A Sheet carries a matrix back to the base mesh."""
import numpy as np
import scipy.sparse as sp
from scipy.spatial import cKDTree


def tris(F):
    return np.array([(f[0], f[i], f[i + 1]) for f in F for i in range(1, len(f) - 1)])


def vnormals(v, F):
    T = tris(F)
    n = np.cross(v[T[:, 1]] - v[T[:, 0]], v[T[:, 2]] - v[T[:, 0]])
    r = np.zeros_like(v)
    for k in range(3):
        np.add.at(r, T[:, k], n)
    return r / np.maximum(np.linalg.norm(r, axis=1, keepdims=True), 1e-12)


def edges(F):
    e = np.array([(f[i], f[(i + 1) % len(f)]) for f in F for i in range(len(f))])
    return e


def lap(F, n):
    """Neighbour average matrix."""
    e = edges(F)
    e = np.concatenate([e, e[:, ::-1]])
    A = sp.csr_matrix((np.ones(len(e)), (e[:, 0], e[:, 1])), (n, n))
    A.data[:] = 1
    d = np.asarray(A.sum(1)).ravel()
    return sp.diags(1 / np.maximum(d, 1)) @ A


def relax(x, F, it=5, k=.5, hold=None):
    L = lap(F, len(x))
    x = x.copy()
    for _ in range(it):
        y = x + k * (L @ x - x)
        if hold is not None:
            y[hold] = x[hold]
        x = y
    return x


def fair(x, F, it=30, hold=None):
    """Smooths without shrinking."""
    for _ in range(it):
        x = relax(x, F, 1, .5, hold); x = relax(x, F, 1, -.52, hold)
    return x


def boundary(F):
    """Open edges as ordered loops of vertex ids."""
    e = {}
    for f in F:
        for i in range(len(f)):
            a, b = f[i], f[(i + 1) % len(f)]
            e[(a, b)] = 1
    nx = {}
    for a, b in e:
        if (b, a) not in e:
            nx.setdefault(a, []).append(b)
    loops = []
    while nx:
        s = next(iter(nx)); l = [s]; c = s
        while c in nx:
            t = nx[c].pop()
            if not nx[c]: del nx[c]
            if t == s: break
            l.append(t); c = t
        loops.append(l)
    return loops


class Sheet:
    """F: faces. M: sparse matrix from base vertices to sheet vertices. v: positions."""

    def __init__(s, F, M, v):
        s.F, s.M, s.v = [list(map(int, f)) for f in F], M.tocsr(), v

    @staticmethod
    def take(F, base_v):
        ids = np.unique(np.concatenate([np.asarray(f) for f in F]))
        m = -np.ones(len(base_v), int); m[ids] = np.arange(len(ids))
        M = sp.csr_matrix((np.ones(len(ids)), (np.arange(len(ids)), ids)), (len(ids), len(base_v)))
        return Sheet([[m[i] for i in f] for f in F], M, base_v[ids])

    def keep(s, mask):
        F = [f for f, k in zip(s.F, mask) if k]
        ids = np.unique(np.concatenate([np.asarray(f) for f in F]))
        m = -np.ones(len(s.v), int); m[ids] = np.arange(len(ids))
        return Sheet([[m[i] for i in f] for f in F], s.M[ids], s.v[ids])

    def main(s):
        """Only the largest connected piece."""
        from scipy.sparse.csgraph import connected_components
        e = edges(s.F); n = len(s.v)
        k = connected_components(sp.csr_matrix((np.ones(len(e)), (e[:, 0], e[:, 1])), (n, n)), False)[1]
        b = np.bincount(k).argmax()
        return s.keep([k[f[0]] == b for f in s.F])

    def _apply(s, X, F):
        return Sheet(F, X @ s.M, X @ s.v)

    def subdiv(s, smooth=True):
        """Catmull-Clark for quads and triangles, borders kept on their curve."""
        n, F = len(s.v), s.F
        E, ef = {}, {}
        for fi, f in enumerate(F):
            for i in range(len(f)):
                k = tuple(sorted((f[i], f[(i + 1) % len(f)])))
                E.setdefault(k, len(E)); ef.setdefault(k, []).append(fi)
        ne, nf = len(E), len(F)
        r, c, d = [], [], []
        add = lambda a, b, w: (r.append(a), c.append(b), d.append(w))
        for fi, f in enumerate(F):
            for i in f: add(n + ne + fi, i, 1 / len(f))
        bn, val, fn, en = {}, np.zeros(n), {}, {}
        for (a, b), k in E.items():
            fs = ef[(a, b)]
            if len(fs) == 1 or not smooth:
                add(n + k, a, .5); add(n + k, b, .5)
                if len(fs) == 1:
                    bn.setdefault(a, []).append(b); bn.setdefault(b, []).append(a)
            else:
                for i in (a, b): add(n + k, i, .25)
                for fi in fs[:2]:
                    for i in F[fi]: add(n + k, i, .25 / len(F[fi]))
            en.setdefault(a, []).append(b); en.setdefault(b, []).append(a)
        for fi, f in enumerate(F):
            for i in f: fn.setdefault(i, []).append(fi)
        for i in range(n):
            if not smooth or i not in fn:
                add(i, i, 1); continue
            if i in bn:
                if len(bn[i]) == 2:
                    add(i, i, .75)
                    for q in bn[i]: add(i, q, .125)
                else: add(i, i, 1)
                continue
            N = len(fn[i])
            add(i, i, (N - 3) / N + 1 / N)
            for q in en[i]: add(i, q, 1 / N / N)
            for fi in fn[i]:
                for q in F[fi]: add(i, q, 1 / N / N / len(F[fi]))
        X = sp.csr_matrix((d, (r, c)), (n + ne + nf, n))
        G = []
        for fi, f in enumerate(F):
            L = len(f)
            ek = [n + E[tuple(sorted((f[i], f[(i + 1) % L])))] for i in range(L)]
            for i in range(L):
                G.append([f[i], ek[i], n + ne + fi, ek[i - 1]])
        return s._apply(X, G)

    def cut(s, fld, snap=.3):
        """Keep where fld > 0. The edge follows the zero line exactly."""
        fld = np.asarray(fld, float).copy()
        n = len(s.v)
        X = sp.lil_matrix((n, n)); X.setdiag(1)
        # move near vertices onto the line first, so no slivers are made
        best = {}
        for f in s.F:
            for i in range(len(f)):
                a, b = f[i], f[(i + 1) % len(f)]
                if fld[a] * fld[b] < 0:
                    t = fld[a] / (fld[a] - fld[b])
                    if t < snap and t < best.get(a, (1,))[0]: best[a] = (t, b)
                    if 1 - t < snap and 1 - t < best.get(b, (1,))[0]: best[b] = (1 - t, a)
        for a, (t, b) in best.items():
            if b in best and best[b][1] == a and b < a:
                continue
            X[a, a] = 1 - t; X[a, b] = t; fld[a] = 0
        nr, new, F = [], {}, []

        def mid(a, b):
            k = (min(a, b), max(a, b))
            if k not in new:
                t = fld[k[0]] / (fld[k[0]] - fld[k[1]])
                new[k] = n + len(nr); nr.append((k[0], k[1], t))
            return new[k]
        for f in s.F:
            q = []
            for i in range(len(f)):
                a, b = f[i], f[(i + 1) % len(f)]
                if fld[a] >= 0: q.append(a)
                if fld[a] * fld[b] < 0: q.append(mid(a, b))
            if len(q) >= 3 and max(fld[i] for i in f) > 0:
                if len(q) == 5:
                    F += [q[:4], [q[0], q[3], q[4]]]
                elif len(q) > 5:
                    F += [[q[0], q[i], q[i + 1]] for i in range(1, len(q) - 1)]
                else: F.append(q)
        X = X.tocsr()
        if nr:
            r = np.arange(len(nr)); a = np.array([q[0] for q in nr]); b = np.array([q[1] for q in nr]); t = np.array([q[2] for q in nr])
            Y = sp.csr_matrix((np.r_[1 - t, t], (np.r_[r, r], np.r_[a, b])), (len(nr), n)) @ X
            X = sp.vstack([X, Y])
        return s._apply(X.tocsr(), F).keep(np.ones(len(F), bool))

    def normals(s):
        return vnormals(s.v, s.F)

    def rim(s, depth, inward, loops=None, rows=1):
        """Folds open edges inwards so the cloth shows a thickness. depth: along the surface, inward: towards the body."""
        N = s.normals()
        v, F, rr = [s.v], list(s.F), []
        n = len(s.v)
        cnt = np.zeros(n); inn = np.zeros((n, 3))
        for f in s.F:
            c = s.v[f].mean(0)
            for i in f: inn[i] += c - s.v[i]; cnt[i] += 1
        for l in (loops or boundary(s.F)):
            if len(l) < 3: continue
            d = relax_loop(np.array([inn[i] / max(np.linalg.norm(inn[i]), 1e-9) for i in l]), 4)
            m = len(l)
            prev = l
            for k in range(2):
                p = s.v[l] - N[l] * inward * (1 if k else .8) + (d * depth if k else -d * .0005)
                v.append(p); rr += l
                cur = list(range(n, n + m)); n += m
                for i in range(m):
                    j = (i + 1) % m
                    F.append([prev[j], prev[i], cur[i], cur[j]])
                prev = cur
        if rr:
            X = sp.vstack([sp.identity(len(s.v), format="csr"),
                           sp.csr_matrix((np.ones(len(rr)), (np.arange(len(rr)), rr)), (len(rr), len(s.v)))])
            return Sheet(F, X @ s.M, np.concatenate(v))
        return s


def even_edges(v, F, it=12, k=.5):
    """Smooths open borders along themselves, so cut edges run clean."""
    v = v.copy()
    for l in boundary(F):
        p = v[l]
        for _ in range(it): p = (1 - k) * p + k / 2 * (np.roll(p, 1, 0) + np.roll(p, -1, 0))
        v[l] = p
    return v


def relax_loop(x, it=3):
    for _ in range(it):
        x = .5 * x + .25 * (np.roll(x, 1, 0) + np.roll(x, -1, 0))
    return x


def frames(P, up):
    """Tangent, side and normal along a path, with the normal close to the given up vectors."""
    T = np.gradient(P, axis=0); T /= np.maximum(np.linalg.norm(T, axis=1, keepdims=True), 1e-9)
    S = np.cross(up, T); S /= np.maximum(np.linalg.norm(S, axis=1, keepdims=True), 1e-9)
    return T, S, np.cross(T, S)


def grid(n, m, wrap=False, base=0):
    """Quads for n rows by m columns."""
    F = []
    for i in range(n - 1):
        for j in range(m if wrap else m - 1):
            k = (j + 1) % m
            F.append([base + i * m + j, base + i * m + k, base + (i + 1) * m + k, base + (i + 1) * m + j])
    return F


def rim(v, F, wide, neck=.035):
    """1 for the points on the edges of cloth no further than `wide` from the middle, and for all points near its neck. 0 for all others."""
    T = np.array([(f[0], f[k], f[k + 1]) for f in F for k in range(1, len(f) - 1)]); n = np.cross(v[T[:, 1]] - v[T[:, 0]], v[T[:, 2]] - v[T[:, 0]]); n /= np.maximum(np.linalg.norm(n, axis=1, keepdims=True), 1e-12)
    N = vnormals(v, F); bend = np.zeros(len(v))
    for k in range(3): np.maximum.at(bend, T[:, k], 1 - (n * N[T[:, k]]).sum(1))
    edge = bend > .25; near = cKDTree(v[edge & (np.abs(v[:, 0]) < .10) & (v[:, 1] > v[:, 1].max() - .16)]).query(v)[0]
    return ((edge & (np.abs(v[:, 0]) < wide)) | (near < neck)).astype(float)
