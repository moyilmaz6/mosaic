import kit

# Ring heights and radii of the stout trunk, flared at the foot.
TRUNK = [(0.0, 1.5), (0.5, 1.15), (1.4, 0.95), (3.0, 0.88), (4.4, 0.92), (5.4, 0.75)]
# The three strong limbs under the crown.
LIMBS = [(-4.4, -0.6, 7.9), (4.3, -0.5, 7.8), (0.3, 2.0, 8.8)]
# Two-tone bark, band by band from the foot, side by side from the front: which of each quad's two triangles take
# the patch colour (B both, L lower, U upper).
PATCHES = ["BBBBBB", "BBU.LB", "....U.", ".U.LB.", "LB...."]


def paint(i, j):
    part = PATCHES[i][j]
    return ("plane_patch" if part in "BL" else "bark_pale", "plane_patch" if part in "BU" else "bark_pale")


kit.tube([(0.0, 0.0, z) for z, _ in TRUNK], [r for _, r in TRUNK], "bark_pale", segments=6, cap=True, paint=paint)
for end in LIMBS:
    mid = (0.5 * end[0], 0.5 * end[1], 4.4 + 0.55 * (end[2] - 4.4))
    kit.tube([(0.0, 0.0, 4.2), mid, end], [0.6, 0.48, 0.36], "bark_pale", segments=5)
# Five big clumps in two tiers, two-lobed on top, round a hidden core.
kit.clumps(
    [
        (-2.6, 2.7, 14.9, 4.6, 4.0, 3.4),
        (3.5, 2.9, 15.2, 3.7, 3.7, 3.0),
        (-5.6, -0.2, 10.9, 3.7, 4.2, 3.6),
        (5.6, 0.2, 11.1, 3.7, 4.2, 3.6),
        (0.3, -3.7, 11.2, 5.0, 4.0, 3.3),
        (0.0, 0.5, 12.6, 4.2, 4.2, 3.6),
    ],
    "plane",
    wobble=0.05,
)

kit.finish("tree_plane")
