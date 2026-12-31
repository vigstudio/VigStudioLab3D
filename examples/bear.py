#!/usr/bin/env python3
"""Writes bear.obj, the coloured sample used in the README. Needs numpy only."""
import os
import numpy as np

STEP = 0.9  # mm
lo, hi = np.array([-34.0, -24, -1]), np.array([34.0, 24, 92])
n = np.ceil((hi - lo) / STEP).astype(int) + 1
P = np.stack(np.meshgrid(*[lo[i] + STEP * np.arange(n[i]) for i in range(3)], indexing="ij"), -1)


def ball(p, c, r):
    r = np.broadcast_to(np.asarray(r, float), 3)
    q = (p - c) / r
    k = np.linalg.norm(q, axis=-1)
    return (k - 1) * r.min()


def limb(p, a, b, r):
    a, b = np.array(a, float), np.array(b, float)
    t = np.clip((p - a) @ (b - a) / ((b - a) @ (b - a)), 0, 1)
    return np.linalg.norm(p - a - t[..., None] * (b - a), axis=-1) - r


def blend(a, b, k):
    h = np.clip(0.5 + 0.5 * (b - a) / k, 0, 1)
    return b + (a - b) * h - k * h * (1 - h)


def body(p):
    d = blend(ball(p, (0, 0, 27), (17, 14, 20)), ball(p, (0, 0, 64), (19, 16.5, 17)), 4)
    for s in (-1, 1):
        d = blend(d, limb(p, (s * 14, 0, 38), (s * 27, -3, 24), 5.2), 2.5)
        d = blend(d, limb(p, (s * 9, 0, 12), (s * 10, -3, 5), 7), 2.5)
        d = blend(d, ball(p, (s * 14, 1, 78), (6.5, 4, 6.5)), 1.5)
    d = blend(d, ball(p, (0, -14, 60), (8, 6, 6)), 1.5)
    d = np.minimum(d, ball(p, (0, -20, 62.5), (2.8, 1.8, 2)))
    for s in (-1, 1):
        d = np.minimum(d, ball(p, (s * 7, -14.6, 68), 2.1))
    scarf = np.maximum(np.abs(np.hypot(p[..., 0], p[..., 1] * 1.1) - 11.5) - 3.4, np.abs(p[..., 2] - 46.5) - 3)
    d = np.minimum(d, scarf)
    d = np.minimum(d, np.maximum(limb(p, (6, -13.5, 45), (9, -15.5, 31), 3.4), -(p[..., 2] - 30)))
    return np.maximum(d, -p[..., 2])


def colour(p):
    x, y, z = p.T
    c = np.full((len(p), 3), (0.72, 0.47, 0.27))
    light = (ball(p, (0, -14, 60), (8.3, 6.3, 6.3)) < 0.35) | (ball(p, (0, -13, 27), (10, 6, 13)) < 0)
    for s in (-1, 1):
        light |= ball(p, (s * 14, -3.4, 78), (4.2, 3, 4.2)) < 0
    c[light] = (0.96, 0.88, 0.74)
    red = (np.abs(z - 46.5) < 3.3) & (np.hypot(x, y * 1.1) > 11.7) & (np.hypot(x, y * 1.1) < 15.6)
    red |= limb(p, (6, -13.5, 45), (9, -15.5, 31), 3.6) < 0
    c[red] = (0.84, 0.17, 0.16)
    dark = ball(p, (0, -20, 62.5), (3.1, 2.1, 2.3)) < 0
    for s in (-1, 1):
        dark |= ball(p, (s * 7, -14.6, 68), 2.4) < 0
    c[dark] = (0.12, 0.12, 0.14)
    return c


# Surface nets: one vertex per crossed cell, one quad per crossed edge.
D = body(P)
D[0], D[-1], D[:, 0], D[:, -1], D[..., 0], D[..., -1] = (1,) * 6
inside = D < 0
corners = [(i, j, k) for i in (0, 1) for j in (0, 1) for k in (0, 1)]
cut = lambda a, o: a[tuple(slice(v, a.shape[i] - 1 + v) for i, v in enumerate(o))]
count = sum(cut(inside, o).astype(int) for o in corners)
cells = np.argwhere((count > 0) & (count < 8))
index = np.full(count.shape, -1)
index[tuple(cells.T)] = np.arange(len(cells))
total, hits = np.zeros((len(cells), 3)), np.zeros(len(cells))
for a in corners:
    for axis in range(3):
        if a[axis]:
            continue
        b = tuple(v + (i == axis) for i, v in enumerate(a))
        da, db = D[tuple((cells + a).T)], D[tuple((cells + b).T)]
        on = (da < 0) != (db < 0)
        t = np.where(on, da / np.where(on, da - db, 1), 0)
        total[on] += (np.array(a) + t[:, None] * (np.array(b) - a))[on]
        hits += on
V = lo + STEP * (cells + total / hits[:, None])
F = []
for axis in range(3):
    u, v = (axis + 1) % 3, (axis + 2) % 3
    a = inside[tuple(slice(0, -1) if i == axis else slice(1, -1) for i in range(3))]
    b = inside[tuple(slice(1, None) if i == axis else slice(1, -1) for i in range(3))]
    for flip in (False, True):
        e = np.argwhere(a & ~b if not flip else ~a & b)
        e[:, u] += 1
        e[:, v] += 1
        def at(i, j):
            q = e.copy(); q[:, u] -= i; q[:, v] -= j
            return index[tuple(q.T)]
        quad = [at(1, 1), at(0, 1), at(0, 0), at(1, 0)]
        if flip:
            quad.reverse()
        F += [np.stack([quad[0], quad[1], quad[2]], 1), np.stack([quad[0], quad[2], quad[3]], 1)]
F = np.concatenate(F)
V[:, 2] -= V[:, 2].min()
C = colour(V)
with open(os.path.join(os.path.dirname(os.path.abspath(__file__)), "bear.obj"), "w") as f:
    f.write("# VigStudio Lab sample, made by bear.py\n")
    # OBJ files are Y up.
    f.writelines("v %.3f %.3f %.3f %.3f %.3f %.3f\n" % (x, z, -y, *c) for (x, y, z), c in zip(V, C))
    f.writelines("f %d %d %d\n" % tuple(t + 1) for t in F)
print(len(V), "vertices", len(F), "faces")
