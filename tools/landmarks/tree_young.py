import kit

kit.tube([(0.0, 0.0, 0.0), (0.0, 0.0, 3.2)], [0.11, 0.08], "bark")
for x in (-0.35, 0.35):
    kit.tube([(x, 0.0, 0.0), (x, 0.0, 1.7)], [0.04, 0.04], "bark_plane", segments=4, cap=True)
kit.clumps([(0.0, 0.0, 0.3, 1.05, 1.05, 1.35), (0.3, 0.2, -0.6, 0.85, 0.8, 0.9)], "leaf_young", z=4.1)

kit.finish("tree_young")
