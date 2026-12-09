import kit

kit.tube([(0.0, 0.0, 0.0), (0.3, 0.1, 7.0), (-0.2, 0.3, 13.0), (0.4, 0.2, 19.0)], [0.5, 0.4, 0.28, 0.14], "bark_pale")
kit.tube([(-0.2, 0.3, 13.0), (-3.0, 0.9, 16.4)], [0.18, 0.09], "bark_pale", segments=4)
kit.tube([(0.1, 0.25, 15.5), (3.0, -0.6, 18.0)], [0.16, 0.08], "bark_pale", segments=4)
kit.crown(
    [(0.0, 0.0, 0.0, 4.2, 3.8, 2.6), (-1.4, 0.9, 0.8, 2.6, 2.4, 1.8), (1.6, -0.8, -0.3, 2.4, 2.2, 1.6)],
    "eucalyptus",
    x=0.4,
    y=0.2,
    z=20.6,
    frequency=2,
    wobble=0.12,
)
kit.crown(
    [(0.0, 0.0, 0.0, 3.2, 3.0, 1.9), (0.9, 0.7, 0.3, 2.0, 1.8, 1.2)],
    "eucalyptus",
    x=-3.4,
    y=1.0,
    z=16.8,
    frequency=2,
    wobble=0.12,
    seed=2.0,
)
kit.crown([(0.0, 0.0, 0.0, 2.4, 2.2, 1.5)], "eucalyptus", x=3.3, y=-0.7, z=18.6, frequency=1)

kit.finish("tree_eucalyptus")
