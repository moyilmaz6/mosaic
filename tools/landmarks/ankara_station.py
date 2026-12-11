import kit

STONE, PALE, GLASS, SIGN, SKY = "porphyry", "travertine", "glass", "girder_red", "glass_pale"
ROOF = "concrete"

# Ankara Garı (Şekip Akalın, 1937) in the frame of turn 35: +y north-east onto the square, -y the tracks.
FRONT = 23.0
HALL = (-17.6, 28.5, -12.0, 20.0)
HALL_TOP, ATTIC, SLAB = 15.5, 12.4, 11.2
REAR = (-7.4, 17.1, -23.0, -12.0)
REAR_TOP = 8.0

TOWER_R = 3.65
TOWERS = ((-17.6, -10.3, -1), (21.2, 28.5, 1))
TOWER_BACK, TOWER_TOP = 11.0, 20.5
YC = FRONT - TOWER_R

COLONNADE = (-10.3, 21.2)
PITCH = (COLONNADE[1] - COLONNADE[0]) / 7
COLUMNS = [COLONNADE[0] + PITCH * k for k in range(1, 7)]
BAYS = [c + PITCH / 2 for c in COLUMNS[:-1]]
COLUMN_Y, COLUMN_R, STEP = 22.55, 0.55, 0.45

WING_TOP = 12.4
WINGS = [(-41.2, -17.6, -12.0, 13.0), (-75.0, -41.2, -12.0, 7.7), (28.5, 50.5, -12.0, 14.3), (50.5, 74.3, -12.0, 8.0)]
ROWS = [(1.0, 3.6, 1.8), (5.1, 7.4, 1.6), (8.7, 10.9, 1.6)]
WINDOW_PITCH = 3.4


def faces(x0, x1, y0, y1):
    return {"-x": ((x0, y0), (x0, y1)), "+y": ((x0, y1), (x1, y1)), "+x": ((x1, y1), (x1, y0)), "-y": ((x1, y0), (x0, y0))}


def centres(length, pitch, margin=1.2):
    n = max(1, round((length - 2 * margin) / pitch))
    step = (length - 2 * margin) / n
    return [margin + step * (k + 0.5) for k in range(n)]


def wing_faces():
    w1, w2, e1, e2 = WINGS
    out = []
    for x0, x1, y0, y1 in WINGS:
        f = faces(x0, x1, y0, y1)
        out += [f["+y"], f["-y"]]
    out += [faces(*w2)["-x"], ((w1[0], w2[3]), (w1[0], w1[3])), faces(*e2)["+x"], ((e1[1], e1[3]), (e1[1], e2[3]))]
    return out


def tower_mass(x0, x1, z0, z1, grow=0.0, y0=TOWER_BACK, colour=STONE):
    xc = (x0 + x1) / 2
    kit.box(x0 - grow, y0 - grow, z0, x1 + grow, YC, z1, colour)
    kit.cylinder(TOWER_R + grow, z0, z1, colour, xc, YC, segments=36)


def body():
    x0, x1, y0, y1 = HALL
    kit.box(x0, y0, 0.0, x1, y1, HALL_TOP, STONE, top=ROOF)
    kit.box(-13.95, y1 - 0.5, ATTIC, 24.85, FRONT, HALL_TOP, STONE, top=ROOF)
    x0, x1, y0, y1 = REAR
    kit.box(x0, y0, 0.0, x1, y1 + 0.5, REAR_TOP, STONE, top=ROOF)
    for x0, x1, y0, y1 in WINGS:
        kit.box(x0, y0, 0.0, x1, y1, WING_TOP, STONE, top=ROOF)
    for x0, x1, _ in TOWERS:
        tower_mass(x0, x1, 0.0, TOWER_TOP)


def window(u, sill, head, width, depth=0.45):
    kit.hole(kit.opening(width, sill, head, head, u=u), depth, STONE, GLASS)


# A cut through a tower's round, `bearing` degrees from the front toward its outer side.
def radial(xc, s, bearing, width, z0, z1, depth=0.45):
    with kit.frame(x=xc, y=YC, turn=s * bearing):
        kit.prism([(-width / 2, z0), (width / 2, z0), (width / 2, z1), (-width / 2, z1)], TOWER_R - depth, TOWER_R + 1.0, STONE, axis="y", base=GLASS)


def cuts():
    for a, b in wing_faces():
        with kit.side(a, b) as n:
            for u in centres(n, WINDOW_PITCH):
                for sill, head, width in ROWS:
                    window(u, sill, head, width)
    with kit.side((COLONNADE[0], HALL[3]), (COLONNADE[1], HALL[3])):
        for x in BAYS:
            kit.hole(kit.opening(3.3, -0.5, 10.0, 10.0, u=x - COLONNADE[0]), 0.6, STONE, GLASS)
    x0, x1, y0, _ = HALL
    for a, b in (((REAR[0], y0), (x0, y0)), ((x1, y0), (REAR[1], y0))):
        with kit.side(a, b) as n:
            for u in centres(n, WINDOW_PITCH):
                for sill, head, width in ROWS:
                    window(u, sill, head, width)
    with kit.side((REAR[1], y0), (REAR[0], y0)) as n:
        for u in centres(n, 4.8, 0.8):
            window(u, 9.0, 14.4, 2.6, 0.6)
    rx0, rx1, ry0, ry1 = REAR
    with kit.side((rx1, ry0), (rx0, ry0)) as n:
        for u in centres(n, 4.8, 0.8):
            kit.hole(kit.opening(3.0, -0.5, 6.4, 6.4, u=u), 0.6, STONE, GLASS)
    for a, b in (((rx0, ry0), (rx0, ry1)), ((rx1, ry1), (rx1, ry0))):
        with kit.side(a, b) as n:
            for u in centres(n, 3.4):
                window(u, 1.0, 6.4, 1.8)
    for x0, x1, s in TOWERS:
        xc = (x0 + x1) / 2
        for bearing in (55.0, 20.0, -15.0):
            radial(xc, s, bearing, 1.1, 2.8, 14.6)
        for bearing in (-60.0, -30.0, 0.0, 30.0, 60.0, 90.0):
            radial(xc, s, bearing, 0.9, 17.9, 19.0, 0.35)
        a, b = ((x0, 13.0), (x0, YC)) if s < 0 else ((x1, YC), (x1, 13.0))
        with kit.side(a, b) as n:
            for u in (n * 0.3, n * 0.7):
                window(u, 17.9, 19.0, 0.9, 0.35)


def wing_bands():
    for a, b in wing_faces():
        with kit.side(a, b) as n:
            kit.relief(0.0, n, 0.0, 0.8, 0.12, STONE)
            kit.relief(-0.2, n + 0.2, 4.6, 4.85, 0.14, STONE, bottom=True)
            kit.relief(-0.2, n + 0.2, 8.2, 8.45, 0.14, STONE, bottom=True)
            kit.relief(-0.35, n + 0.35, WING_TOP - 0.5, WING_TOP, 0.35, STONE, bottom=True)


def hall_bands():
    x0, x1, y0, y1 = HALL
    for a, b in (((REAR[1], y0), (REAR[0], y0)), ((REAR[0], y0), (x0, y0)), ((x1, y0), (REAR[1], y0))):
        with kit.side(a, b) as n:
            kit.relief(-0.3, n + 0.3, HALL_TOP - 0.5, HALL_TOP, 0.3, STONE, bottom=True)
    for a, b in (((x0, y0), (x0, 13.0)), ((x1, 14.3), (x1, y0))):
        with kit.side(a, b) as n:
            kit.relief(0.0, n, HALL_TOP - 0.5, HALL_TOP, 0.3, STONE, bottom=True)
    rx0, rx1, ry0, ry1 = REAR
    kit.box(rx0 - 0.3, ry0 - 0.3, REAR_TOP - 0.45, rx1 + 0.3, ry1, REAR_TOP, STONE, top=ROOF)


def portico():
    c0, c1 = COLONNADE
    kit.box(c0, HALL[3] - 0.5, 0.0, c1, FRONT + 1.4, STEP / 2, PALE)
    kit.box(c0, HALL[3] - 0.5, STEP / 2, c1, FRONT + 0.6, STEP, PALE)
    for x in COLUMNS:
        kit.column(x, COLUMN_Y, STEP, SLAB - STEP, COLUMN_R, PALE, segments=14, base=False)
    kit.box(-13.95, HALL[3], SLAB, 24.85, FRONT + 0.35, ATTIC, STONE)
    kit.box(-13.95, FRONT - 0.2, HALL_TOP - 0.45, 24.85, FRONT + 0.3, HALL_TOP + 0.05, STONE)


def towers():
    for x0, x1, _ in TOWERS:
        tower_mass(x0, x1, 0.0, 2.4, 0.18, 13.0)
        tower_mass(x0, x1, 17.1, 17.5, 0.2)
        tower_mass(x0, x1, TOWER_TOP - 0.4, TOWER_TOP, 0.3)
        tower_mass(x0, x1, TOWER_TOP, TOWER_TOP + 0.05, -0.15, colour=ROOF)


def roof():
    kit.box(0.0, -2.0, HALL_TOP, 11.0, 10.0, HALL_TOP + 0.5, STONE)
    kit.hip(0.3, 10.7, -1.7, 9.7, HALL_TOP + 0.5, 0.8, SKY)
    xc = (COLONNADE[0] + COLONNADE[1]) / 2
    sign = [(xc - 8.3, HALL_TOP - 0.3), (xc + 8.3, HALL_TOP - 0.3), (xc + 9.2, HALL_TOP + 2.4), (xc - 9.2, HALL_TOP + 2.4)]
    kit.prism(sign, 20.3, 20.9, SIGN, axis="y")
    kit.cylinder(0.2, HALL_TOP, HALL_TOP + 6.5, PALE, -1.3, 18.5, segments=6, smooth=False)
    kit.box(-1.1, 18.4, HALL_TOP + 4.9, 0.9, 18.6, HALL_TOP + 6.2, SIGN)


kit.carve(body, cuts)
wing_bands()
hall_bands()
portico()
towers()
roof()

kit.finish("ankara_station")
