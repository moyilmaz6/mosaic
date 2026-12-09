import math

import kit

BASE = 29.6
HEIGHT = 36.4
COURSES = 42
LAP = 0.16


def corner(z):
    return BASE / 2 * (1 - z / HEIGHT) * math.sqrt(2)


lap = LAP * math.sqrt(2)
step = HEIGHT / COURSES
profile = [(corner(0.0), 0.0)]
for k in range(1, COURSES):
    z = k * step
    profile += [(corner(z) - lap, z), (corner(z), z)]
profile.append((0.0, HEIGHT))

with kit.frame(turn=45.0):
    kit.lathe(profile, "marble", segments=4, smooth=False)

kit.finish("pyramid_of_cestius")
