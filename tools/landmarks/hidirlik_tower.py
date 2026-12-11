import math

import kit

STONE, SHADE, RUBBLE, VOID = "limestone", "limestone_shade", "travertine", "void"

HALF, BASE, COPING, COPING_OUT = 8.7, 6.2, 6.6, 0.2
R, CORNICE, TOP = 7.4, 11.45, 12.05
PARAPET, PARAPET_T = 14.0, 0.85

HIGH, HIGH_SPAN, HIGH_TOP = 208.0, 44.0, 14.9
SLIT = 298.0
STUBS = [(244.0, 0.7), (258.0, 0.9), (271.0, 0.5), (285.0, 0.8), (299.0, 0.6), (313.0, 0.9), (327.0, 0.55)]


def on_drum(bearing, r=R):
    b = math.radians(bearing)
    return kit.frame(r * math.sin(b), r * math.cos(b), turn=bearing)


def base():
    def body():
        kit.box(-HALF, -HALF, 0.0, HALF, HALF, BASE, STONE)

    def cuts():
        with kit.side((-HALF, HALF), (HALF, HALF)) as length:
            kit.hole(kit.opening(1.4, 0.0, 2.4, 2.4, u=length / 2), 1.2, VOID, VOID)
        with kit.side((-HALF, -HALF), (-HALF, HALF)) as length:
            kit.hole(kit.opening(1.1, 0.0, 2.0, 2.0, u=length / 2), 1.0, VOID, VOID)

    kit.carve(body, cuts)
    c = HALF + COPING_OUT
    kit.box(-c, -c, BASE, c, c, COPING, STONE)


def drum():
    def body():
        kit.lathe(
            [
                (R, COPING),
                (R, CORNICE),
                (R + 0.15, CORNICE),
                (R + 0.38, CORNICE + 0.15),
                (R + 0.42, CORNICE + 0.35),
                (R + 0.35, TOP - 0.07),
                (R + 0.25, TOP, SHADE),
                (0.0, TOP),
            ],
            STONE,
            segments=96,
        )

    def cuts():
        with on_drum(SLIT):
            kit.hole(kit.opening(0.7, 8.0, 9.55, 9.9), 1.0, VOID, VOID)

    kit.carve(body, cuts)


def parapet():
    lo, hi = HIGH - HIGH_SPAN / 2, HIGH + HIGH_SPAN / 2
    kit.wall(kit.Arc(R, hi, lo + 360.0), TOP, PARAPET, PARAPET_T, RUBBLE, step=0.5)

    def body():
        kit.wall(kit.Arc(R, lo, hi), TOP, HIGH_TOP, PARAPET_T, RUBBLE, step=0.5)

    def cuts():
        with on_drum(HIGH):
            kit.hole(kit.opening(0.8, 12.8, 14.2, 14.2), 1.5, SHADE, SHADE)

    kit.carve(body, cuts)
    for bearing, height in STUBS:
        with on_drum(bearing):
            kit.box(-0.6, -PARAPET_T, PARAPET, 0.6, 0.0, PARAPET + height, RUBBLE)


base()
drum()
parapet()

kit.finish("hidirlik_tower")
