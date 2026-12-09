import kit

FORK = (0.3, 0.1, 7.2)

kit.tube([(0.0, 0.0, 0.0), FORK], [0.52, 0.4], "bark_pale")
for end in ((-2.4, 1.0, 15.0), (2.6, -0.7, 15.5), (0.5, 0.9, 17.0)):
    kit.tube([FORK, end], [0.28, 0.1], "bark_pale", segments=4)
kit.clumps(
    [
        (-1.6, 0.9, 16.6, 3.2, 3.0, 2.4),
        (2.0, -0.6, 17.6, 3.2, 3.0, 2.5),
        (0.4, 0.8, 18.7, 2.4, 2.2, 1.9),
    ],
    "eucalyptus",
    wobble=0.1,
)

kit.finish("tree_eucalyptus")
