import contextlib
import itertools
import math

from mathutils import Vector

import kit

SEAT, RISER, STONE, STONE_SHADE, DARK = "travertine", "marble_shade", "travertine", "travertine_shade", "void"

OUTLINE = [
    (-70.7, 46.3), (-71.9, 42.0), (-73.0, 37.5), (-73.7, 32.9), (-74.1, 29.4), (-74.3, 24.9), (-74.2, 19.7),
    (-73.9, 15.5), (-73.3, 11.1), (-72.5, 7.0), (-71.3, 2.1), (-69.9, -2.1), (-68.4, -5.8), (-66.2, -10.6),
    (-63.8, -14.8), (-61.1, -19.1), (-58.6, -22.4), (-55.4, -26.3), (-51.8, -30.0), (-48.4, -33.1), (-43.5, -37.0),
    (-40.3, -39.2), (-35.6, -42.0), (-31.7, -44.0), (-26.6, -46.1), (-23.2, -47.3), (-18.2, -48.8), (-12.0, -50.1),
    (-6.9, -50.7), (-2.7, -51.0), (1.4, -51.0), (6.2, -50.8), (10.6, -50.2), (14.6, -49.6), (18.3, -48.7),
    (22.8, -47.4), (27.4, -45.8), (31.7, -43.9), (35.6, -41.9), (39.9, -39.4), (43.4, -37.0), (47.0, -34.3),
    (50.5, -31.2), (53.6, -28.1), (56.6, -24.8), (59.4, -21.3), (62.0, -17.6), (64.3, -13.8), (66.4, -9.9),
    (68.3, -5.8), (69.9, -1.6), (71.3, 2.6), (72.4, 6.9), (73.2, 11.2), (73.8, 15.6), (74.2, 20.0), (74.2, 24.4),
    (74.0, 28.8), (73.6, 33.2), (72.8, 37.6), (71.9, 41.9), (36.5, 32.0), (36.4, 43.7), (29.0, 43.6), (28.9, 50.8),
    (-24.2, 50.3), (-24.1, 34.4), (-24.0, 31.5),
]
SLAB = 0.2

CY, R = 23.24, 74.27
START, END = 76.0, 288.5
ORCHESTRA = 12.3
PODIUM, PROEDRIA = 2.0, 1.3
WALK, WALL = 2.6, 1.6
# rows, tread depth, rise, wedges between the stairways, samples per wedge
TIERS = [(19, 0.90, 0.40, 11, 4), (20, 0.90, 0.43, 21, 2), (23, 0.90, 0.47, 21, 2)]
STAIR_W, BROAD = 1.3, 5.0
BANDS = (20.0, 12.0, 6.0, 2.5, 0.0)

FRONT = 27.8
PAVING = 10.8
PILLARS, PILLAR_X, PILLAR_W, PILLAR_H = 23, (-22.0, 26.0), 0.8, 2.9
SKENE = (-24.0, 29.0, 33.0, 50.5)
MASS = 9.0


def point(r, t, z):
    t = math.radians(t)
    return Vector((r * math.sin(t), CY + r * math.cos(t), z))


def radial(t):
    t = math.radians(t)
    return Vector((math.sin(t), math.cos(t), 0.0))


def tangent(t):
    t = math.radians(t)
    return Vector((math.cos(t), -math.sin(t), 0.0))


# Sweeps a section of (r, z, colour) points round the cavea's centre through bearings ts; each band faces away from the solid below it.
def revolve(section, ts, weld=True):
    with kit.welded() if weld else contextlib.nullcontext():
        for (r0, z0, colour), (r1, z1, _) in itertools.pairwise(section):
            for ta, tb in itertools.pairwise(ts):
                n = radial((ta + tb) / 2)
                toward = (-(z1 - z0) * n.x, -(z1 - z0) * n.y, r1 - r0)
                quad = [point(r0, ta, z0), point(r0, tb, z0), point(r1, tb, z1), point(r1, ta, z1)]
                kit.face(quad, toward, colour, smooth=abs(z1 - z0) > 1e-6)


# A vertical panel in the radial plane at bearing t from z = low up to the edge (r0, z0)..(r1, z1), cut level a metre under its top and at the bands, so its baked shading stays even.
def pane(t, sign, r0, z0, r1, z1, colour, low=0.0):
    under = min(z0, z1) - 1.0
    levels = sorted({low, *(h for h in BANDS if low < h < under), *([under] if under > low else [])})
    for a, b in itertools.pairwise(levels):
        kit.face([point(r0, t, a), point(r1, t, a), point(r1, t, b), point(r0, t, b)], tangent(t) * sign, colour)
    a = levels[-1]
    kit.face([point(r0, t, a), point(r1, t, a), point(r1, t, z1), point(r0, t, z0)], tangent(t) * sign, colour)


def end(section, t, sign, colour):
    with kit.welded():
        for (r0, z0, _), (r1, z1, _) in itertools.pairwise(section):
            if r1 - r0 > 1e-6:
                pane(t, sign, r0, z0, r1, z1, colour)


# Each tier's section, its wedges, samples per wedge and its row noses.
def tiers():
    out = []
    r, z = ORCHESTRA, 0.0
    for i, (rows, depth, rise, wedges, samples) in enumerate(TIERS):
        if i == 0:
            head = [(r, z, STONE), (r, PODIUM, SEAT), (r + PROEDRIA, PODIUM, RISER)]
            r, z, first = r + PROEDRIA, PODIUM, rise
        else:
            head, first = [(r, z, SEAT)], WALL
        seats, noses = list(head), []
        for k in range(rows):
            z += first if k == 0 else rise
            seats.append((r, z, SEAT))
            noses.append((r, z))
            if k < rows - 1:
                r += depth
                seats.append((r, z, RISER))
        r = r + WALK if i < len(TIERS) - 1 else R
        tail = [(r, z, STONE)] + ([(r, h, STONE) for h in BANDS] if i == len(TIERS) - 1 else [])
        out.append((seats + tail, wedges, samples, noses))
    return out


def stair(t, noses, width, shift=0.0):
    (ra, za), (rb, zb) = noses[0], noses[-1]
    d, s = radial(t), tangent(t) * (width / 2)
    lift = Vector((0.0, 0.0, 0.08)) + tangent(t) * shift
    top = [point(ra, t, za) - s + lift, point(ra, t, za) + s + lift, point(rb, t, zb) + s + lift, point(rb, t, zb) - s + lift]
    low = [p - Vector((0.0, 0.0, 0.9)) for p in top]
    kit.face(top, Vector((-(zb - za) * d.x, -(zb - za) * d.y, rb - ra)), SEAT)
    centre = sum(top + low, Vector()) / 8
    for i in range(4):
        j = (i + 1) % 4
        quad = [low[i], low[j], top[j], top[i]]
        kit.face(quad, sum(quad, Vector()) / 4 - centre, SEAT)


def cavea(sections):
    for i, (section, wedges, samples, noses) in enumerate(sections):
        step = (END - START) / wedges
        for k in range(wedges):
            t0 = START + step * k
            revolve(section, [t0 + step * j / samples for j in range(samples + 1)])
        end(section, START, -1, STONE)
        end(section, END, 1, STONE)
        for k in range(wedges + 1):
            width = BROAD if (i, k) == (1, wedges) else STAIR_W
            stair(START + step * k, noses, width, width / 2 * (1 if k == 0 else -1 if k == wedges else 0))


# A ruined analemma at the cavea's end `edge` (sign: +1 at END, -1 at START): a rubble mass over the upper tier's last wedge, a vaulted passage in its end at the upper walkway.
def analemma(sections, edge, sign):
    r0, z0, _ = sections[2][0][0]
    top = max(z for _, z, _ in sections[2][0])
    t0 = edge - sign * MASS
    rm = (r0 + R) / 2
    profile = [(r0, 0.0), (r0, z0 + 2.0), (r0 + 5.0, top - 1.5), (rm, top + 3.0), (R - 5.0, top + 1.5), (R, top - 1.5)]
    profile += [(R, z) for z in BANDS]
    revolve([(r, z, STONE) for r, z in profile], sorted(t0 + (edge - t0) * j / 4 for j in range(5)))
    end([(r, z, STONE) for r, z in profile], t0, -sign, STONE)

    def h(r):
        for (ra, za), (rb, zb) in itertools.pairwise(profile[1:6]):
            if ra <= r <= rb and rb > ra:
                return za + (zb - za) * (r - ra) / (rb - ra)
        return profile[5][1]

    rc, half, low, high = r0 + 9.0, 3.5, z0 - 1.5, z0 + 8.0
    cuts = sorted({r for r, _ in profile[1:6]} | {rc - half, rc + half})
    out = tangent(edge) * sign
    with kit.welded():
        for ra, rb in itertools.pairwise(cuts):
            if rc - half <= ra < rc + half:
                kit.face([point(ra, edge, 0.0), point(rb, edge, 0.0), point(rb, edge, low), point(ra, edge, low)], out, STONE)
                pane(edge, sign, ra, h(ra), rb, h(rb), STONE, low=high)
            else:
                pane(edge, sign, ra, h(ra), rb, h(rb), STONE)
    a, b = point(rc + half, edge, 0.0).xy, point(rc - half, edge, 0.0).xy
    passage = kit.Line(a, b) if sign > 0 else kit.Line(b, a)
    kit.openings(passage, 1, low, high, 4.2, z0, z0 + 6.3, STONE, DARK, depth=3.0, back=0.4, arch=True)


def floor():
    kit.prism(OUTLINE, 0.0, SLAB, STONE_SHADE)
    disc = [(PAVING * math.sin(2 * math.pi * k / 48), CY + PAVING * math.cos(2 * math.pi * k / 48)) for k in range(48)]
    kit.prism(kit.clip(disc, (1.0, FRONT - 0.6), (-1.0, FRONT - 0.6)), SLAB, SLAB + 0.12, SEAT)


def proskenion():
    x0, x1 = PILLAR_X
    kit.box(x0 - 1.0, FRONT, SLAB, x1 + 1.0, FRONT + 1.6, SLAB + 0.35, SEAT)
    for k in range(PILLARS):
        x = x0 + (x1 - x0) * k / (PILLARS - 1)
        y = FRONT + 0.8
        kit.box(x - PILLAR_W / 2, y - PILLAR_W / 2, SLAB + 0.35, x + PILLAR_W / 2, y + PILLAR_W / 2, SLAB + 0.35 + PILLAR_H, SEAT)


def skene():
    x0, x1, y0, y1 = SKENE
    doors = [(-11.5, 2.4), (-5.8, 2.4), (0.0, 3.6), (5.8, 2.4), (11.5, 2.4)]
    gaps = [(x - w / 2, x + w / 2) for x, w in doors]
    for a, b in kit.spans(x0, x1, gaps):
        kit.box(a, y0, SLAB, b, y0 + 1.4, 4.6, STONE)
    for x, w in doors:
        kit.box(x - w / 2, y0, 3.4, x + w / 2, y0 + 1.4, 4.6, STONE)
    back = [(-2.0, 2.2)]
    for a, b in kit.spans(x0, x1, [(x - w / 2, x + w / 2) for x, w in back]):
        kit.box(a, y1 - 1.4, SLAB, b, y1, 4.5, STONE)
    for x, w in back:
        kit.box(x - w / 2, y1 - 1.4, 3.6, x + w / 2, y1, 4.5, STONE)
    for x in (x0, x1 - 1.4):
        kit.box(x, y0 + 1.4, SLAB, x + 1.4, y1 - 1.4, 4.6, STONE)
    kit.box(x0 + 1.4, 41.0, SLAB, x1 - 1.4, 42.0, 3.4, STONE)
    for x in (-17.0, -8.6, 8.6, 17.0):
        kit.box(x - 0.5, y0 + 1.4, SLAB, x + 0.5, 41.0, 3.0, STONE)
    for x, y, h in ((-7.0, 34.8, 8.5), (7.5, 34.8, 7.2), (16.0, 41.5, 9.0)):
        kit.box(x - 1.2, y - 1.0, SLAB, x + 1.2, y + 1.0, h, STONE)


sections = tiers()
floor()
cavea(sections)
analemma(sections, END, 1)
analemma(sections, START, -1)
proskenion()
skene()
kit.finish("ephesus_theatre")
