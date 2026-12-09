import kit

kit.cylinder(0.34, 0.0, 4.2, "bark", segments=6, top=0.22)
for x, y, z, r, rise, turn in [
    (0.0, 0.0, 5.8, 2.7, 2.2, 0),
    (1.5, 0.6, 5.2, 1.9, 1.6, 20),
    (-1.3, 1.0, 5.5, 1.8, 1.6, 40),
    (-0.5, -1.5, 5.3, 1.8, 1.5, 10),
    (0.4, 0.3, 7.3, 1.7, 1.4, 30),
]:
    with kit.frame(turn=turn):
        kit.blob(r, rise, "leaf", x, y, z, segments=7)

kit.finish("tree_broadleaf")
