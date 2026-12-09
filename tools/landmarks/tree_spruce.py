import kit

TIERS = [(3.6, 1.6), (3.1, 4.6), (2.6, 7.5), (2.1, 10.3), (1.6, 13.0), (1.1, 15.6)]

profile = [(0.0, 1.9)]
for (r, z), (_, above) in zip(TIERS, TIERS[1:] + [(0.0, 0.0)]):
    profile.append((r, z))
    if above:
        profile.append((0.45 * r, above + 0.5))
profile.append((0.0, 21.0))

kit.tube([(0.0, 0.0, 0.0), (0.0, 0.0, 2.0)], [0.34, 0.3], "bark")
kit.lathe(profile, "spruce", segments=9)

kit.finish("tree_spruce")
