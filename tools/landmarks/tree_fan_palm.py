import math

import kit

TOP = (0.15, 0.05, 9.4)
FANS = 13
golden = math.pi * (3.0 - math.sqrt(5.0))

kit.tube([(0.0, 0.0, 0.0), (TOP[0], TOP[1], TOP[2] - 1.6)], [0.38, 0.3], "bark_palm", segments=6)
kit.clumps([(0.0, 0.0, -1.4, 0.95, 0.95, 1.3)], "palm_skirt", x=TOP[0], y=TOP[1], z=TOP[2], frequency=1, wobble=0.1)
kit.clumps([(0.0, 0.0, 0.0, 0.85, 0.85, 0.8)], "fan_palm", x=TOP[0], y=TOP[1], z=TOP[2], frequency=1)
for i in range(FANS):
    b, e = i * golden, math.radians(80 - 120 * (i + 0.5) / FANS)
    d = (math.sin(b) * math.cos(e), math.cos(b) * math.cos(e), math.sin(e))
    hub = tuple(t + 0.75 * c for t, c in zip(TOP, d))
    kit.fan(hub, d, 2.0, 120, "fan_palm", pleat=0.2)

kit.finish("tree_fan_palm")
