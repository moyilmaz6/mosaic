import kit

kit.cylinder(0.24, 0.0, 1.2, "bark", segments=5)
kit.lathe(
    [(0.0, 0.8), (0.9, 1.3), (1.25, 3.4), (1.2, 6.2), (0.9, 9.0), (0.45, 11.2), (0.0, 12.4)], "cypress", segments=8
)

kit.finish("tree_cypress")
