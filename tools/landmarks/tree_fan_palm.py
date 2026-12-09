import math

import kit

TOP = (0.1, 0.0, 8.2)

kit.tube([(0.0, 0.0, 0.0), (0.0, 0.0, 4.0), (0.1, 0.0, 7.6)], [0.42, 0.38, 0.35], "bark_palm")
kit.tube([(0.1, 0.0, 8.0), (0.1, 0.0, 4.8)], [1.25, 0.55], "bark_palm", segments=6, cap=True)
kit.clumps([(0.0, 0.0, 0.0, 1.9, 1.9, 1.7)], "fan_palm", x=TOP[0], y=TOP[1], z=TOP[2], wobble=0.12)
golden = math.pi * (3.0 - math.sqrt(5.0))
for i in range(6):
    rise = 60 - 80 * (i + 0.5) / 6
    kit.blade(kit.arch(TOP, math.degrees(i * golden), rise, 2.9, 15), [0.1, 0.8, 0.95, 0.0], "fan_palm", fold=0.12)

kit.finish("tree_fan_palm")
