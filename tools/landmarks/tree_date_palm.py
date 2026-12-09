import kit

TOP = (0.2, 0.1, 14.3)

kit.tube([(0.0, 0.0, 0.0), (0.1, 0.0, 7.0), TOP], [0.42, 0.36, 0.34], "bark_palm")
for i in range(5):
    kit.blade(kit.arch(TOP, 72 * i + 20, 58, 4.6, 30), [0.12, 0.5, 0.4, 0.0], "date_palm", fold=0.35)
for i in range(7):
    kit.blade(kit.arch(TOP, 360 / 7 * i, 20, 5.2, 70), [0.12, 0.52, 0.42, 0.0], "date_palm", fold=0.35)

kit.finish("tree_date_palm")
