import kit

kit.tube([(0.0, 0.0, 0.0), (0.0, 0.0, 1.4)], [0.24, 0.2], "bark")
kit.crown(
    [
        (0.0, 0.0, -3.0, 1.25, 1.25, 4.4),
        (0.0, 0.0, 1.2, 1.1, 1.1, 4.4),
        (0.0, 0.0, 4.4, 0.6, 0.6, 3.2),
    ],
    "cypress",
    z=7.5,
    stretch=5.0,
    wobble=0.06,
)

kit.finish("tree_cypress")
