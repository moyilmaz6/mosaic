import math

import kit

WHITE, RED, PIPE, GLASS, HALL = "marble", "girder_red", "lead", "glass", "concrete"

FOOT = 49.3
HALF = 8.25
CORNER = HALF * math.sqrt(2.0)

CHORD, STRUT, BRACE, LEG_CHORD = 0.85, 0.55, 0.5, 1.0

# The two technical levels round the prism: the lower an octagon (z0, z1, apothem, skirt's foot apothem, windows z0..z1), the upper round (z0, z1, radius, windows).
LOWER = (86.0, 100.5, 14.0, 11.0, (91.0, 95.6))
UPPER = (211.5, 225.5, 13.6, (215.0, 220.8))

# The prism's horizontal levels below, between and above the technical levels; the walkway rings.
PRISM_LEVELS = [
    [50.0, 59.0, 68.0, 77.0, LOWER[0]],
    [LOWER[1], 108.8, 117.1, 125.4, 133.7, 142.0, 145.0, 154.0, 163.0, 172.0, 181.0, 190.5, 200.0, 205.5, UPPER[0]],
]
RINGS = [50.0, 142.0, 145.0, 181.0, 200.0, 205.5, 209.5]
RING_IN, RING_OUT, RING_DEEP = 10.6, 12.9, 0.7

TOP_HALF, TOP_LEVELS = 6.0, [UPPER[1], 234.0, 242.7, 251.4, 260.0]
CAP = (260.0, 263.0, 8.4)

PIPE_R = 2.0

LEG_TOP, LEG_R, LEG_W, LEG_D = LOWER[0] + 3.5, 12.6, 8.0, 5.5
LEG_PANELS = 10
TIE_Z = 50.0
PAD = (2.4, 1.2)

HALL_R, HALL_Z, HALL_WINDOWS = 17.5, 6.8, (2.2, 4.8)

# The mast from the cap: (z0, z1, radius) shafts, a gallery (radius, corbel depth) at the top of each but the last.
MAST = [(CAP[1], 293.0, 2.2), (293.0, 325.0, 1.9), (325.0, 349.0, 1.5), (349.0, 364.0, 1.1), (364.0, 383.0, 0.6)]
GALLERIES = [(4.4, 4.0), (3.3, 2.0), (3.0, 2.0), (2.4, 2.0)]
TIP, TIP_R = 385.0, 0.3
BANDS = 15


def lerp(p, q, t):
    return tuple(a + (b - a) * t for a, b in zip(p, q))


def square(half, z):
    return [(half, half, z), (half, -half, z), (-half, -half, z), (-half, half, z)]


# A square lattice from the levels' first to last: corner chords, a strut round each level, an X in each face of each panel.
def lattice(half, levels):
    for corner in range(4):
        p, q = square(half, levels[0])[corner], square(half, levels[-1])[corner]
        kit.bar(p, q, CHORD, WHITE)
        a, b = square(half, levels[0]), square(half, levels[-1])
        j = (corner + 1) % 4
        kit.bar(lerp(a[corner], a[j], 0.5), lerp(b[corner], b[j], 0.5), STRUT, WHITE, capped=False)
    for z in levels:
        ring = square(half, z)
        for a, b in zip(ring, ring[1:] + ring[:1]):
            kit.bar(a, b, STRUT, WHITE, capped=False)
    for z0, z1 in zip(levels, levels[1:]):
        lo, hi = square(half, z0), square(half, z1)
        for k in range(4):
            j = (k + 1) % 4
            kit.bar(lo[k], hi[j], BRACE, WHITE, capped=False)
            kit.bar(lo[j], hi[k], BRACE, WHITE, capped=False)


def octagon(apothem):
    return kit.Polygon(apothem / math.cos(math.radians(22.5)), 8, start=22.5)


# The lower level: an octagon on a flared skirt, red walls with a row of windows, an overhanging rim.
def lower(z0, z1, apothem, foot, windows):
    w0, w1 = windows
    band = (w0 - 1.2, w1 + 1.2)
    kit.loft([(z0, kit.trace(octagon(foot))), (band[0], kit.trace(octagon(apothem)))], RED, base=RED, smooth=False)
    kit.openings(octagon(apothem), 24, band[0], band[1], 2.0, w0, w1, RED, GLASS, depth=0.4, back=0.6)
    rim = [(band[1], apothem), (z1 - 1.0, apothem), (z1 - 1.0, apothem + 0.5), (z1, apothem + 0.5)]
    kit.loft([(z, kit.trace(octagon(a))) for z, a in rim], RED, cap=RED, smooth=False)


# The upper level: round, a flared red foot, a light band of windows, a red rim.
def upper(z0, z1, r, windows):
    w0, w1 = windows
    kit.lathe([(r - 2.4, z0, RED), (r, w0 - 1.0), (r, w0 - 0.6), (0.0, w0 - 0.6)], RED, segments=48)
    kit.openings(kit.Arc(r), 40, w0 - 0.6, w1 + 0.6, 1.3, w0, w1, WHITE, GLASS, depth=0.5, back=0.6)
    kit.lathe([(r, w1 + 0.6, RED), (r + 0.3, z1 - 0.4), (r + 0.3, z1), (0.0, z1)], RED, segments=48)


def walkway(z):
    kit.ring(RING_IN, RING_OUT, z - RING_DEEP, z, RED, segments=8, smooth=False)


# Leg k on the diagonal at bearing 45 + 90k: three chords from a pin at the foot to the underside of the lower level, braced in each face, tied to the prism's corner.
def leg(k):
    with kit.frame(turn=45.0 + 90.0 * k):
        foot = (0.0, FOOT, PAD[1])
        tops = [(-LEG_W / 2, LEG_R, LEG_TOP), (LEG_W / 2, LEG_R, LEG_TOP), (0.0, LEG_R - LEG_D, LEG_TOP)]
        kit.box(-PAD[0], FOOT - PAD[0], 0.0, PAD[0], FOOT + PAD[0], PAD[1], HALL)
        for top in tops:
            kit.bar(foot, top, LEG_CHORD, WHITE)
        stations = [[lerp(foot, top, (i + 1) / LEG_PANELS) for top in tops] for i in range(LEG_PANELS)]
        for i, ring in enumerate(stations[:-1]):
            for a in range(3):
                b = (a + 1) % 3
                kit.bar(ring[a], ring[b], STRUT, WHITE, capped=False)
                nxt = stations[i + 1]
                if i % 2:
                    kit.bar(ring[a], nxt[b], BRACE, WHITE, capped=False)
                else:
                    kit.bar(ring[b], nxt[a], BRACE, WHITE, capped=False)
        t = TIE_Z / LEG_TOP
        kit.bar(lerp(foot, tops[2], t), (0.0, CORNER, TIE_Z), STRUT, WHITE, capped=False)


def hall():
    w0, w1 = HALL_WINDOWS
    kit.lathe([(HALL_R, 0.0, HALL), (HALL_R, w0)], HALL, segments=64, closed=False)
    kit.openings(kit.Arc(HALL_R), 48, w0, w1, 1.6, w0, w1, HALL, GLASS, depth=0.5, back=0.8)
    kit.lathe([(HALL_R, w1, HALL), (HALL_R + 0.3, HALL_Z - 0.5), (HALL_R + 0.3, HALL_Z), (0.0, HALL_Z)], HALL, segments=64)


def mast():
    z0, z1, r = CAP
    kit.lathe([(r - 0.4, z0, RED), (r, z0 + 0.4), (r, z1), (0.0, z1)], RED, segments=32)
    span = (TIP - CAP[1]) / BANDS
    for a, b, radius in MAST:
        cuts = [a] + [CAP[1] + span * i for i in range(BANDS + 1) if a < CAP[1] + span * i < b] + [b]
        profile = [(radius, z, RED if int((z - CAP[1] + 1e-6) / span) % 2 == 0 else WHITE) for z in cuts]
        kit.lathe(profile + [(0.0, b)], RED, segments=16)
    for (_, z, shaft), (radius, depth) in zip(MAST, GALLERIES):
        kit.lathe([(shaft, z - depth), (radius - 0.6, z - 0.3), (radius, z), (radius, z + 1.2), (0.0, z + 1.2)], RED, segments=24)
    kit.lathe([(TIP_R, MAST[-1][1]), (0.08, TIP)], RED, segments=8)


hall()
kit.cylinder(PIPE_R, 0.0, CAP[0], PIPE, segments=20)
for k in range(4):
    leg(k)
for levels in PRISM_LEVELS:
    lattice(HALF, levels)
lattice(TOP_HALF, TOP_LEVELS)
lower(*LOWER)
upper(*UPPER)
for z in RINGS:
    walkway(z)
mast()

kit.finish("kyiv_tv_tower")
