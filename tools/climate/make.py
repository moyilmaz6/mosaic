#!/usr/bin/env python3
# Köppen–Geiger 1991–2020 at 0.1° (Beck et al. 2023) to the bake's grid: python3 -I tools/climate/make.py <zip>
import struct
import sys
import zipfile
import zlib
from pathlib import Path

ROOT = Path(__file__).resolve().parent.parent.parent
OUT = ROOT / "crates/kiln_bake/data/climate.png"
TIFF = "1991_2020/koppen_geiger_0p1.tif"
LEGEND = "legend.txt"
WIDTH, HEIGHT, TILE = 3600, 1800, 256
MOST_BYTES = 250_000

KOPPEN = [
    "Af", "Am", "Aw", "BWh", "BWk", "BSh", "BSk", "Csa", "Csb", "Csc",
    "Cwa", "Cwb", "Cwc", "Cfa", "Cfb", "Cfc", "Dsa", "Dsb", "Dsc", "Dsd",
    "Dwa", "Dwb", "Dwc", "Dwd", "Dfa", "Dfb", "Dfc", "Dfd", "ET", "EF",
]

PROBES = [
    ("Rome", 12.4964, 41.9028, "Csa"),
    ("Ostia", 12.2858, 41.7350, "Csa"),
    ("Valletta", 14.5146, 35.8989, "Csa"),
    ("Lisbon", -9.1393, 38.7223, "Csb"),
    ("San Francisco", -122.4194, 37.7749, "Csb"),
    ("Venice", 12.3155, 45.4408, "Cfa"),
    ("Amsterdam", 4.9041, 52.3676, "Cfb"),
    ("Helsinki", 24.9384, 60.1699, "Dfb"),
    ("Singapore", 103.8198, 1.3521, "Af"),
    ("Reykjavik", -21.9426, 64.1466, "Cfc"),
    ("open sea", -30.0, 0.0, None),
]

TYPE_SIZE = {1: 1, 2: 1, 3: 2, 4: 4, 5: 8, 7: 1, 11: 4, 12: 8, 16: 8}


def fail(message):
    sys.exit(f"make.py: {message}")


def tags(data):
    if data[:4] != b"II*\x00":
        fail("not a little-endian classic TIFF")
    (ifd,) = struct.unpack_from("<I", data, 4)
    (count,) = struct.unpack_from("<H", data, ifd)
    out = {}
    for i in range(count):
        tag, kind, n, field = struct.unpack_from("<HHI4s", data, ifd + 2 + 12 * i)
        size = TYPE_SIZE.get(kind)
        if size is None:
            continue
        raw = field if size * n <= 4 else data[struct.unpack("<I", field)[0]:][: size * n]
        if kind == 2:
            out[tag] = raw[:n].rstrip(b"\x00").decode("ascii")
        else:
            code = {1: "B", 3: "H", 4: "I", 7: "B", 11: "f", 12: "d", 16: "Q"}[kind]
            out[tag] = struct.unpack(f"<{n}{code}", raw[: size * n])
    return out


def check(t):
    want = {
        256: (WIDTH,), 257: (HEIGHT,), 258: (8,), 259: (5,), 262: (3,), 277: (1,), 284: (1,),
        322: (TILE,), 323: (TILE,),
    }
    for tag, value in want.items():
        if t.get(tag) != value:
            fail(f"TIFF tag {tag} is {t.get(tag)}, expected {value}")
    if t.get(317, (1,)) != (1,):
        fail(f"TIFF predictor {t[317]}, expected none")
    if t.get(339, (1,)) != (1,):
        fail(f"TIFF sample format {t[339]}, expected unsigned")
    scale, tie = t.get(33550), t.get(33922)
    if scale is None or tie is None:
        fail("TIFF has no georeference")
    if any(abs(a - b) > 1e-9 for a, b in zip(scale[:2], (0.1, 0.1))):
        fail(f"TIFF pixel size {scale[:2]}, expected 0.1 degree")
    if any(abs(a - b) > 1e-9 for a, b in zip(tie[:5], (0, 0, 0, -180, 90))):
        fail(f"TIFF origin {tie[3:5]} at pixel {tie[:2]}, expected -180, 90 at 0, 0")
    if t.get(42113) != "0":
        fail(f"TIFF nodata {t.get(42113)!r}, expected '0'")
    tiles = ((WIDTH + TILE - 1) // TILE) * ((HEIGHT + TILE - 1) // TILE)
    if len(t[324]) != tiles or len(t[325]) != tiles:
        fail(f"TIFF has {len(t[324])} tiles, expected {tiles}")


def check_legend(text):
    symbols = []
    for line in text.splitlines():
        parts = line.split()
        if len(parts) >= 2 and parts[0].endswith(":") and parts[0][:-1].isdigit():
            if int(parts[0][:-1]) != len(symbols) + 1:
                fail(f"legend line {line.strip()!r} is out of order")
            symbols.append(parts[1])
    if symbols != KOPPEN:
        fail(f"legend symbols {symbols} differ from {KOPPEN}")


def lzw(data, size):
    data = data + b"\x00\x00\x00"
    out = bytearray()
    bits, end = 0, (len(data) - 3) * 8
    width, table, prev = 9, None, None
    while bits + width <= end:
        at = bits >> 3
        word = (data[at] << 16) | (data[at + 1] << 8) | data[at + 2]
        code = (word >> (24 - (bits & 7) - width)) & ((1 << width) - 1)
        bits += width
        if code == 256:
            table = [bytes([i]) for i in range(256)] + [b"", b""]
            width, prev = 9, None
            continue
        if code == 257:
            break
        if table is None:
            fail("LZW data does not start with a clear code")
        if prev is None:
            entry = table[code]
        else:
            entry = table[code] if code < len(table) else prev + prev[:1]
            table.append(prev + entry[:1])
        out += entry
        prev = entry
        if len(table) >= (1 << width) - 1 and width < 12:
            width += 1
    if len(out) != size:
        fail(f"an LZW tile holds {len(out)} bytes, expected {size}")
    return out


def read_grid(data):
    t = tags(data)
    check(t)
    grid = bytearray(WIDTH * HEIGHT)
    across = (WIDTH + TILE - 1) // TILE
    for i, (offset, length) in enumerate(zip(t[324], t[325])):
        tile = lzw(data[offset : offset + length], TILE * TILE)
        x0, y0 = (i % across) * TILE, (i // across) * TILE
        w = min(TILE, WIDTH - x0)
        for row in range(min(TILE, HEIGHT - y0)):
            at = (y0 + row) * WIDTH + x0
            grid[at : at + w] = tile[row * TILE : row * TILE + w]
    if max(grid) > len(KOPPEN):
        fail(f"a cell holds class {max(grid)}, past the legend's {len(KOPPEN)}")
    return grid


def fill(grid):
    frontier = [i for i, v in enumerate(grid) if v]
    while frontier:
        nxt = []
        for i in frontier:
            v = grid[i]
            y, x = divmod(i, WIDTH)
            row = y * WIDTH
            for j in (
                i - WIDTH if y > 0 else -1,
                i + WIDTH if y < HEIGHT - 1 else -1,
                row + (x - 1) % WIDTH,
                row + (x + 1) % WIDTH,
            ):
                if j >= 0 and not grid[j]:
                    grid[j] = v
                    nxt.append(j)
        frontier = nxt


def png(grid):
    def chunk(kind, body):
        return struct.pack(">I", len(body)) + kind + body + struct.pack(">I", zlib.crc32(kind + body))

    rows = b"".join(b"\x00" + bytes(grid[y * WIDTH : (y + 1) * WIDTH]) for y in range(HEIGHT))
    head = struct.pack(">IIBBBBB", WIDTH, HEIGHT, 8, 0, 0, 0, 0)
    return (
        b"\x89PNG\r\n\x1a\n"
        + chunk(b"IHDR", head)
        + chunk(b"IDAT", zlib.compress(rows, 9))
        + chunk(b"IEND", b"")
    )


def cell(lon, lat):
    x = min(max(int((lon + 180.0) * 10.0), 0), WIDTH - 1)
    y = min(max(int((90.0 - lat) * 10.0), 0), HEIGHT - 1)
    return y * WIDTH + x


def main():
    if len(sys.argv) != 2:
        fail("usage: make.py <koppen_geiger_tif.zip>")
    with zipfile.ZipFile(sys.argv[1]) as z:
        check_legend(z.read(LEGEND).decode("utf-8"))
        grid = read_grid(z.read(TIFF))
    empty = grid.count(0)
    fill(grid)
    if grid.count(0):
        fail("cells are still empty after the fill")
    out = png(grid)
    if len(out) > MOST_BYTES:
        fail(f"the grid is {len(out)} bytes, over {MOST_BYTES}")
    OUT.parent.mkdir(parents=True, exist_ok=True)
    OUT.write_bytes(out)
    print(f"{OUT.relative_to(ROOT)}: {WIDTH}x{HEIGHT}, {len(out)} bytes, {empty} empty cells filled")
    counts = [0] * (len(KOPPEN) + 1)
    for v in grid:
        counts[v] += 1
    for k, symbol in enumerate(KOPPEN, 1):
        print(f"  {k:2} {symbol:<4} {counts[k]:8} {100.0 * counts[k] / len(grid):6.2f}%")
    wrong = []
    for name, lon, lat, want in PROBES:
        got = KOPPEN[grid[cell(lon, lat)] - 1]
        ok = want is None or got == want
        print(f"  {name}: {got}" + ("" if ok else f", expected {want}"))
        if not ok:
            wrong.append(name)
    if wrong:
        fail(f"probes differ: {', '.join(wrong)}")


if __name__ == "__main__":
    main()
