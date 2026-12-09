import kit

TOP = (4.6, 0.0, 13.8)

kit.tube(
    [(0.0, 0.0, 0.0), (0.6, 0.0, 4.0), (1.8, 0.0, 8.0), (3.4, 0.0, 11.5), TOP],
    [0.3, 0.24, 0.2, 0.19, 0.18],
    "bark_palm",
)
kit.crown([(0.0, 0.0, 0.0, 0.5, 0.5, 0.45)], "bark_palm", x=TOP[0], y=TOP[1], z=TOP[2] - 0.4, frequency=1)
for i in range(10):
    kit.blade(kit.arch(TOP, 36 * i + 8, 38 if i % 2 else 22, 5.2, 85), [0.1, 0.5, 0.4, 0.0], "coconut_palm", fold=0.45)

kit.finish("tree_coconut_palm")
