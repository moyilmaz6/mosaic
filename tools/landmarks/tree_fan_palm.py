import math

import kit

HUB = (0.1, 0.05, 8.3)
# Tiers of fans: count, turn, elevation, length, spread, droop; raised on top, the outer ones rising and curling down.
TIERS = [(3, 20, 70, 3.8, 52, 20), (5, 36, 44, 3.4, 60, 50), (6, 0, 16, 3.3, 62, 80)]

kit.tube([(0.0, 0.0, 0.0), (HUB[0], HUB[1], HUB[2] - 0.6)], [0.3, 0.25], "bark_palm", segments=6)
kit.skirt(HUB[0], HUB[1], 6.8, 8.4, 0.75, 0.7, 8, "palm_skirt", notch=0.55, crease=0.35)
for count, turn, elevation, length, spread, droop in TIERS:
    e = math.radians(elevation)
    for k in range(count):
        b = math.radians(turn + 360 * k / count)
        d = (math.sin(b) * math.cos(e), math.cos(b) * math.cos(e), math.sin(e))
        hub = tuple(t + 0.25 * c for t, c in zip(HUB, d))
        kit.fan(hub, d, length, spread, "fan_palm", droop=droop)

kit.finish("tree_fan_palm")
