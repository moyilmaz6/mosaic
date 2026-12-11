import math

import kit

STONE, SHADE, VOID, BRICK, LEAD, GILT, IRON = "travertine", "travertine_shade", "void", "brick_red", "anthracite", "gilt", "anthracite"

R0, SHAFT_TOP, R1 = 8.22, 32.6, 7.45
BANDS = ((13.2, 0.25), (17.17, 0.25), (31.85, 0.45))
CORBEL_TOP, CORBEL_R = 33.9, 8.15
GALLERY_R, GALLERY_TOP = 7.65, 39.4
TERRACE_R, TERRACE = 8.2, 40.04
RAIL_R, RAIL = 8.1, 1.1
DRUM_R, DRUM_TOP, CORNICE_R, CORNICE = 7.15, 43.9, 7.35, 44.25
CONE_R, CONE_BASE, TIP = 5.0, 44.8, 59.1
FLARE = [(CONE_R + 0.05, CONE_BASE - 0.05), (4.25, 46.0), (3.65, 47.3), (3.2, 48.5), (2.83, 49.8)]
DORMER_R, DORMER, DORMER_TOP = 3.6, 48.3, 49.9
FINIAL = 65.3

BAYS = 14
DOOR = 180.0
SLITS = [(b, z) for z, start in ((4.5, 10.0), (9.5, 35.0), (15.0, 18.0), (20.5, 42.0)) for b in (start + 72.0 * k for k in range(5))]


def radius(z):
    return R0 + (R1 - R0) * z / SHAFT_TOP


def on_drum(bearing, r):
    b = math.radians(bearing)
    return kit.frame(r * math.sin(b), r * math.cos(b), turn=bearing)


def bay(k, half=True):
    return 360.0 * (k + (0.5 if half else 0.0)) / BAYS


def shaft():
    def body():
        profile = [(R0, 0.0)]
        for z, h in BANDS:
            profile += [(radius(z), z, BRICK), (radius(z + h), z + h)]
        profile += [
            (R1, SHAFT_TOP),
            (R1 + 0.1, SHAFT_TOP + 0.3),
            (R1 + 0.3, SHAFT_TOP + 0.6),
            (CORBEL_R - 0.2, CORBEL_TOP - 0.4),
            (CORBEL_R, CORBEL_TOP - 0.25),
            (CORBEL_R, CORBEL_TOP),
            (GALLERY_R, CORBEL_TOP),
            (GALLERY_R, GALLERY_TOP),
            (GALLERY_R + 0.2, GALLERY_TOP + 0.1),
            (TERRACE_R - 0.15, TERRACE - 0.3),
            (TERRACE_R, TERRACE - 0.15),
            (TERRACE_R, TERRACE),
            (DRUM_R, TERRACE, SHADE),
            (0.0, TERRACE),
        ]
        kit.lathe(profile, STONE, segments=112)

    def cuts():
        for k in range(BAYS):
            with on_drum(bay(k), GALLERY_R):
                kit.hole(kit.opening(2.2, CORBEL_TOP, 37.6, 38.7), 1.1, SHADE, BRICK)
                kit.hole(kit.opening(1.3, 34.6, 36.9, 37.55), 1.7, SHADE, VOID, proud=-0.9)
            with on_drum(bay(k), radius(29.0)):
                kit.hole(kit.opening(0.9, 29.2, 30.4, 30.85), 0.8, SHADE, VOID)
        for k in range(BAYS // 2):
            with on_drum(bay(2 * k, False), radius(26.0)):
                kit.hole(kit.opening(1.2, 25.4, 26.8, 27.4), 0.9, SHADE, VOID)
            with on_drum(bay(2 * k + 1, False), radius(26.4)):
                kit.hole(kit.trace(kit.Polygon(0.4, 10, x=0.0, y=26.4)), 0.6, VOID, VOID)
        for bearing, z in SLITS:
            with on_drum(bearing, radius(z)):
                kit.hole(kit.opening(0.6, z, z + 1.2, z + 1.2), 0.6, VOID, VOID)
        with on_drum(DOOR, radius(2.0)):
            kit.hole(kit.opening(1.8, 1.2, 3.6, 4.5), 1.2, SHADE, VOID)

    kit.carve(body, cuts)


def drum():
    def body():
        kit.lathe([(DRUM_R, TERRACE - 0.1), (DRUM_R, DRUM_TOP), (CORNICE_R, DRUM_TOP + 0.1, LEAD), (CORNICE_R, CORNICE, LEAD), (CONE_R, CONE_BASE), (0.0, CONE_BASE)], STONE, segments=112)

    def cuts():
        for k in range(BAYS):
            with on_drum(bay(k), DRUM_R):
                kit.hole(kit.opening(1.6, 40.5, 42.6, 43.4), 0.8, SHADE, VOID)

    kit.carve(body, cuts)
    kit.ring(RAIL_R - 0.25, RAIL_R, TERRACE, TERRACE + RAIL, IRON, segments=112)
    for k in range(BAYS):
        with on_drum(bay(k), RAIL_R - 0.12):
            kit.box(-0.25, -0.25, TERRACE, 0.25, 0.25, TERRACE + RAIL + 0.2, STONE)


def roof():
    kit.lathe(FLARE + [(0.0, TIP)], LEAD, segments=64)
    for k in range(4):
        with on_drum(90.0 * k, DORMER_R):
            kit.box(-0.45, -1.4, DORMER, 0.45, 0.25, DORMER_TOP, LEAD)
            kit.box(-0.3, 0.25, DORMER + 0.2, 0.3, 0.32, DORMER_TOP - 0.3, VOID)
            kit.prism([(-0.55, DORMER_TOP), (0.55, DORMER_TOP), (0.0, DORMER_TOP + 0.65)], -1.4, 0.35, LEAD, axis="y")
    kit.lathe(
        [(0.18, TIP - 0.4), (0.18, TIP + 0.6), (0.38, TIP + 0.75), (0.45, TIP + 1.1), (0.38, TIP + 1.45), (0.18, TIP + 1.6), (0.3, TIP + 2.6), (0.18, TIP + 4.0), (0.15, FINIAL - 0.6), (0.0, FINIAL)],
        GILT,
        segments=12,
    )


shaft()
drum()
roof()

kit.finish("galata_tower")
