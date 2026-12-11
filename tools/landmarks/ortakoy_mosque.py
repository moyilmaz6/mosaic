import math

import kit

STONE, SHADE, VOID, LEAD, GILT, CONE = "marble", "marble_shade", "void", "lead", "gilt", "anthracite"

CX, CY, H = -0.2, 9.75, 10.55
PLINTH = 1.2
STOREY, BAND = 8.8, 9.7
WALL_TOP, CORNICE = 17.3, 18.2
TURRET, TURRET_TOP, TURRET_CORNICE = 1.6, 22.6, 23.0
ARM, RISE, FRAME = H - 2 * TURRET, 2.9, 0.6
DRUM_R, DRUM_TOP = 7.7, 23.3
SHELL_R, SHELL_BASE, CROWN = 7.45, 23.8, 29.0
BAY = 4.4

PAVILION = [(-7.6, -10.2), (-7.7, -20.2), (-17.9, -20.2), (-17.9, -6.7), (-15.2, -6.7), (-15.2, -0.8), (14.8, -0.8), (14.8, -6.7), (17.4, -6.7), (17.4, -20.2), (7.1, -20.2), (7.2, -10.2)]
PAV_TOP, PAV_CORNICE, PAV_RISE = 10.6, 11.1, 1.3

MINARET_X, MINARET_Y = 12.9, -3.75
PEDESTAL, PEDESTAL_TOP = 1.5, 12.2
SHAFT = [(1.2, 12.7), (1.2, 13.0), (1.05, 13.3), (0.95, 13.6), (0.88, 31.6), (0.98, 32.3), (1.2, 33.0), (1.5, 33.6), (1.8, 34.0), (1.8, 34.5)]
UPPER = [(0.8, 34.5), (0.8, 42.6), (1.0, 42.7), (1.0, 43.3), (0.75, 43.3, CONE), (0.55, 44.6, CONE), (0.33, 46.0, CONE), (0.12, 47.2, CONE), (0.0, 47.7)]
RAIL = (1.5, 34.5, 35.6)


def corners():
    return [(CX - H, CY - H), (CX + H, CY - H), (CX + H, CY + H), (CX - H, CY + H)]


def faces():
    c = corners()
    return [(c[i], c[i - 1]) for i in range(4)]


def arc(mid, half, z, rise):
    return kit.segmental(mid - half, mid + half, z, rise, steps=16)


def hall():
    kit.box(CX - H, CY - H, 0.0, CX + H, CY + H, CORNICE, STONE)
    kit.prism(arc(CX, ARM, CORNICE, RISE), CY - H, CY + H, LEAD, axis="y", cap=STONE, base=STONE, smooth=True)
    kit.prism(arc(CY, ARM, CORNICE, RISE), CX - H, CX + H, LEAD, axis="x", cap=STONE, base=STONE, smooth=True)


def hall_cuts():
    for a, b in faces():
        with kit.side(a, b) as length:
            mid = length / 2
            kit.hole(arc(mid, ARM - 0.4, CORNICE, RISE - 0.35), 0.6, SHADE, STONE)
            for u in (mid - BAY, mid, mid + BAY):
                kit.hole(kit.opening(2.35, 2.1, 6.1, 7.3, u=u), 0.7, SHADE, VOID)
                kit.hole(kit.opening(2.3, 10.3, 14.65, 15.8, u=u), 0.8, SHADE, VOID)


def hall_dress():
    kit.box(CX - H - 0.35, CY - H - 0.35, 0.0, CX + H + 0.35, CY + H + 0.35, PLINTH, STONE)
    kit.box(CX - H - 0.45, CY - H - 0.45, WALL_TOP, CX + H + 0.45, CY + H + 0.45, CORNICE, STONE, top=LEAD)
    for a, b in faces():
        with kit.side(a, b) as length:
            mid = length / 2
            band = arc(mid, ARM + FRAME, CORNICE, RISE + FRAME) + arc(mid, ARM, CORNICE, RISE)[::-1]
            kit.prism(band, -0.3, 0.45, STONE, axis="y")
            for u0, u1 in ((0.0, 2 * TURRET), (length - 2 * TURRET, length)):
                kit.relief(u0, u1, PLINTH, WALL_TOP, 0.4, STONE)
            kit.relief(2 * TURRET, length - 2 * TURRET, STOREY, BAND, 0.35, STONE, bottom=True)
            for u in (mid - 1.5 * BAY, mid - BAY / 2, mid + BAY / 2, mid + 1.5 * BAY):
                for z0, z1 in ((PLINTH, STOREY), (BAND, WALL_TOP)):
                    kit.relief(u - 0.45, u + 0.45, z0, z1 - 0.9, 0.45, STONE)
                    kit.relief(u - 0.65, u + 0.65, z1 - 0.9, z1, 0.6, STONE, bottom=True)
    for sx in (-1, 1):
        for sy in (-1, 1):
            x, y = CX + sx * (H - TURRET), CY + sy * (H - TURRET)
            square = kit.Loop([(x - TURRET, y - TURRET), (x + TURRET, y - TURRET), (x + TURRET, y + TURRET), (x - TURRET, y + TURRET)])
            kit.openings(square, 4, CORNICE, TURRET_TOP, 1.2, CORNICE + 0.6, TURRET_TOP - 0.6, STONE, SHADE, depth=0.35, back=1.0, arch=True)
            c = TURRET + 0.3
            kit.box(x - c, y - c, TURRET_TOP, x + c, y + c, TURRET_CORNICE, STONE)
            kit.domed(x, y, TURRET_CORNICE, 0.85, 1.0, 0.5, STONE, LEAD, finial=1.3, segments=16)


def dome():
    kit.cylinder(DRUM_R - 0.3, CORNICE, CORNICE + RISE + FRAME, STONE, CX, CY, segments=48)
    kit.openings(kit.Arc(DRUM_R, x=CX, y=CY), 16, CORNICE + RISE + FRAME - 0.1, DRUM_TOP, 1.0, CORNICE + RISE + FRAME + 0.1, DRUM_TOP - 0.2, STONE, SHADE, depth=0.3, back=0.6, arch=True)
    kit.ring(DRUM_R - 0.6, DRUM_R + 0.35, DRUM_TOP, SHELL_BASE, STONE, x=CX, y=CY, segments=48)
    rise = CROWN - SHELL_BASE
    kit.dome(SHELL_R, SHELL_BASE, rise, LEAD, x=CX, y=CY, segments=48, steps=12)
    profile = [(SHELL_R * math.cos(math.pi / 2 * i / 10), SHELL_BASE + rise * math.sin(math.pi / 2 * i / 10)) for i in range(9)]
    kit.ribs(profile, 32, 0.22, 0.1, LEAD, x=CX, y=CY)
    kit.alem(CX, CY, CROWN - 0.15, 3.6, GILT)


def pavilion():
    kit.prism(PAVILION, 0.0, PAV_TOP, STONE)


def pavilion_cuts():
    for i, a in enumerate(PAVILION):
        b = PAVILION[(i + 1) % len(PAVILION)]
        if i == 5:
            continue
        with kit.side(a, b) as length:
            if i in (4, 6):
                kit.hole([(0.6, 0.0), (length - 0.6, 0.0), (length - 0.6, 4.8), (0.6, 4.8)], 1.8, SHADE, VOID)
                kit.hole(kit.opening(1.3, 6.6, 8.75, 9.4, u=length / 2), 0.5, SHADE, VOID)
                continue
            if i == 11:
                for k in range(3):
                    u = length * (k + 0.5) / 3
                    kit.hole(kit.opening(3.4, 0.0, 4.2, 5.9, u=u), 1.2, SHADE, VOID)
                    kit.hole(kit.opening(1.3, 6.6, 8.75, 9.4, u=u), 0.5, SHADE, VOID)
                continue
            count = max(1, round(length / 2.4))
            for k in range(count):
                u = length * (k + 0.5) / count
                kit.hole(kit.opening(1.3, 1.6, 3.95, 4.6, u=u), 0.5, SHADE, VOID)
                kit.hole(kit.opening(1.3, 6.6, 8.75, 9.4, u=u), 0.5, SHADE, VOID)


def pavilion_top():
    for i in (4, 6):
        with kit.side(PAVILION[i], PAVILION[i + 1]) as length:
            for k in range(1, 3):
                kit.box(length * k / 3 - 0.3, -0.7, 0.0, length * k / 3 + 0.3, -0.1, 4.8, STONE)
    kit.prism(kit.offset(PAVILION, 0.35), PAV_TOP, PAV_CORNICE, STONE, cap=STONE)
    kit.wall(kit.Loop(PAVILION), PAV_CORNICE, PAV_CORNICE + 0.8, 0.4, STONE)
    for x0, x1 in ((-17.9, -7.7), (7.1, 17.4)):
        kit.hip(x0 + 0.4, x1 - 0.4, -19.8, -7.1, PAV_CORNICE, PAV_RISE, LEAD)
    kit.hip(-14.8, 14.4, -9.8, -0.8, PAV_CORNICE, PAV_RISE, LEAD)


# A column minaret on (x, y): square pedestal, column shaft, capital carrying the one balcony, slimmer upper shaft, needle cone.
def column_minaret(x, y):
    kit.box(x - PEDESTAL, y - PEDESTAL, 0.0, x + PEDESTAL, y + PEDESTAL, PEDESTAL_TOP, STONE)
    kit.box(x - PEDESTAL - 0.25, y - PEDESTAL - 0.25, PEDESTAL_TOP, x + PEDESTAL + 0.25, y + PEDESTAL + 0.25, SHAFT[0][1], STONE)
    kit.lathe(SHAFT + UPPER, STONE, x, y, segments=20)
    kit.ring(RAIL[0], SHAFT[-1][0], RAIL[1], RAIL[2], STONE, x, y, segments=24)
    kit.alem(x, y, UPPER[-1][1] - 0.3, 1.2)


kit.carve(hall, hall_cuts)
hall_dress()
dome()
kit.carve(pavilion, pavilion_cuts)
pavilion_top()
for s in (-1, 1):
    column_minaret(CX + s * MINARET_X, MINARET_Y)

kit.finish("ortakoy_mosque")
