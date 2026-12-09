import kit

kit.tube([(0.0, 0.0, 0.0), (0.0, 0.0, 3.3)], [0.11, 0.05], "bark")
for x in (-0.35, 0.35):
    kit.tube([(x, 0.0, 0.0), (x, 0.0, 1.7)], [0.04, 0.04], "bark_plane", segments=4, cap=True)
# One tall egg-shaped clump with two low shoulders in front.
kit.clumps(
    [(0.0, 0.05, 4.1, 0.88, 0.85, 1.62, 3), (-0.6, -0.35, 3.15, 0.64, 0.6, 0.6), (0.62, -0.3, 3.42, 0.64, 0.6, 0.76)],
    "leaf_young",
)

kit.finish("tree_young")
