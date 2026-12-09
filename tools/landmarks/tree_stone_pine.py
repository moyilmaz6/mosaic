import kit

kit.cylinder(0.38, 0.0, 8.4, "bark", segments=6, top=0.24)
with kit.frame(x=0.7, y=0.3):
    kit.lathe([(0.0, 8.0), (3.0, 8.3), (3.8, 8.9), (3.4, 9.6), (1.9, 10.3), (0.0, 10.5)], "pine", segments=10)
with kit.frame(x=-1.6, y=-1.4, turn=18):
    kit.lathe([(0.0, 7.8), (1.9, 8.0), (2.3, 8.5), (2.0, 9.1), (0.0, 9.5)], "pine", segments=8)

kit.finish("tree_pine")
