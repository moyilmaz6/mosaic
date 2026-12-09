import math

import kit

FORK = 6.4
# Hanging clumps under arching boughs: bearing, reach, top height, radius, length, swing out.
DROPS = [(268, 2.8, 8.6, 1.15, 5.3, 0.6), (58, 2.7, 8.3, 1.05, 4.9, 0.5), (155, 2.6, 8.1, 1.0, 4.7, 0.4)]

kit.tube([(0.0, 0.0, 0.0), (0.05, 0.02, 5.0), (0.08, 0.04, 10.5)], [0.2, 0.15, 0.0], "bark_pale", segments=4)
lumps = []
for bearing, reach, top, radius, length, swing in DROPS:
    east, north = math.sin(math.radians(bearing)), math.cos(math.radians(bearing))
    bough = [(0.0, FORK), (0.4, FORK + 1.2), (0.9, FORK + 2.0), (0.7 * reach, top + 0.4), (reach, top - 0.15)]
    kit.tube([(r * east, r * north, z) for r, z in bough], [0.12, 0.1, 0.08, 0.06, 0.05], "bark_pale", segments=4)
    kit.drop(reach * east, reach * north, top, radius, length, "birch", turn=bearing, lean=(swing * east, swing * north))
    lumps.append((1.2 * east, 1.2 * north, top + 1.2, 1.3, 1.3, 1.6))
kit.clumps(
    [(0.0, 0.0, 10.6, 2.2, 2.1, 3.2), *lumps, (0.35, 0.0, 14.1, 1.3, 1.2, 1.1)],
    "birch",
    wobble=0.06,
    seed=2.0,
)

kit.finish("tree_birch")
