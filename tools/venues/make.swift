import CoreText
import CoreGraphics
import Foundation
import ImageIO

let pinW = 32, pinH = 40
let bubbleSize = 36
let digitW = 14, digitH = 20
let scales = [1, 2, 3]

struct SplitMix {
    var state: UInt64
    mutating func next() -> UInt64 {
        state &+= 0x9E37_79B9_7F4A_7C15
        var z = state
        z = (z ^ (z >> 30)) &* 0xBF58_476D_1CE4_E5B9
        z = (z ^ (z >> 27)) &* 0x94D0_49BB_1331_11EB
        return z ^ (z >> 31)
    }
    mutating func unit() -> Double { Double(next() >> 11) / 9_007_199_254_740_992.0 }
    mutating func gauss() -> Double {
        let u = max(unit(), 1e-12), v = unit()
        return (-2 * log(u)).squareRoot() * cos(2 * Double.pi * v)
    }
    mutating func below(_ n: Int) -> Int { Int(next() % UInt64(n)) }
}

func fail(_ message: String) -> Never {
    FileHandle.standardError.write(Data((message + "\n").utf8))
    exit(2)
}

var worldCount = 18_000
var args = CommandLine.arguments.dropFirst()
while let arg = args.popFirst() {
    guard arg == "--count", let value = args.popFirst(), let n = Int(value), n >= 0 else {
        fail("usage: swift tools/venues/make.swift [--count <world venues>]")
    }
    worldCount = n
}

let outDir = URL(fileURLWithPath: #filePath).deletingLastPathComponent().appendingPathComponent("out")
let fm = FileManager.default
try? fm.removeItem(at: outDir)
for sub in ["images", "pictures"] {
    try fm.createDirectory(at: outDir.appendingPathComponent(sub), withIntermediateDirectories: true)
}

// MARK: PNG

let crcTable: [UInt32] = (0..<256).map { n in
    var c = UInt32(n)
    for _ in 0..<8 { c = c & 1 == 1 ? 0xEDB8_8320 ^ (c >> 1) : c >> 1 }
    return c
}

func crc32(_ bytes: [UInt8]) -> UInt32 {
    var c: UInt32 = 0xFFFF_FFFF
    for b in bytes { c = crcTable[Int((c ^ UInt32(b)) & 0xFF)] ^ (c >> 8) }
    return c ^ 0xFFFF_FFFF
}

func chunk(_ type: String, _ body: [UInt8]) -> [UInt8] {
    var out = withUnsafeBytes(of: UInt32(body.count).bigEndian) { Array($0) }
    let typed = Array(type.utf8) + body
    out += typed
    out += withUnsafeBytes(of: crc32(typed).bigEndian) { Array($0) }
    return out
}

// ImageIO's PNG is re-wrapped as IHDR, sRGB, IDAT, IEND so the core's reader meets nothing else.
func cleanPNG(_ data: Data) -> Data {
    let bytes = [UInt8](data)
    var pos = 8
    var header: [UInt8] = []
    var idat: [UInt8] = []
    while pos + 8 <= bytes.count {
        let length = Int(bytes[pos]) << 24 | Int(bytes[pos + 1]) << 16 | Int(bytes[pos + 2]) << 8 | Int(bytes[pos + 3])
        let type = String(decoding: bytes[pos + 4..<pos + 8], as: UTF8.self)
        let body = Array(bytes[pos + 8..<pos + 8 + length])
        if type == "IHDR" { header = body }
        if type == "IDAT" { idat += body }
        pos += 12 + length
    }
    guard header.count == 13, header[8] == 8, header[9] == 6, header[12] == 0 else {
        fail("ImageIO did not write an 8-bit RGBA non-interlaced PNG")
    }
    var out: [UInt8] = [0x89, 0x50, 0x4E, 0x47, 0x0D, 0x0A, 0x1A, 0x0A]
    out += chunk("IHDR", header) + chunk("sRGB", [0]) + chunk("IDAT", idat) + chunk("IEND", [])
    return Data(out)
}

let rgb = CGColorSpace(name: CGColorSpace.sRGB)!

func color(_ r: Double, _ g: Double, _ b: Double, _ a: Double = 1) -> CGColor {
    CGColor(colorSpace: rgb, components: [CGFloat(r), CGFloat(g), CGFloat(b), CGFloat(a)])!
}

let white = color(1, 1, 1)

func hsv(_ h: Double, _ s: Double, _ v: Double) -> CGColor {
    let i = Int(h * 6) % 6, f = h * 6 - Double(Int(h * 6))
    let p = v * (1 - s), q = v * (1 - f * s), t = v * (1 - (1 - f) * s)
    let c: [(Double, Double, Double)] = [(v, t, p), (q, v, p), (p, v, t), (p, q, v), (t, p, v), (v, p, q)]
    return color(c[i].0, c[i].1, c[i].2)
}

// Draws in points, origin top left; the canvas is pxW by pxH device pixels.
func writePNG(_ url: URL, pxW: Int, pxH: Int, scale: Int, offsetX: Double = 0, _ draw: (CGContext) -> Void) {
    guard let ctx = CGContext(
        data: nil, width: pxW, height: pxH, bitsPerComponent: 8, bytesPerRow: 0, space: rgb,
        bitmapInfo: CGImageAlphaInfo.premultipliedLast.rawValue)
    else { fail("no bitmap context") }
    ctx.translateBy(x: CGFloat(offsetX), y: CGFloat(pxH))
    ctx.scaleBy(x: CGFloat(scale), y: -CGFloat(scale))
    ctx.setLineCap(.round)
    ctx.setLineJoin(.round)
    draw(ctx)
    guard let image = ctx.makeImage() else { fail("no image") }
    let data = NSMutableData()
    guard let dest = CGImageDestinationCreateWithData(data, "public.png" as CFString, 1, nil) else { fail("no PNG destination") }
    CGImageDestinationAddImage(dest, image, nil)
    guard CGImageDestinationFinalize(dest) else { fail("PNG encoding failed") }
    do { try cleanPNG(data as Data).write(to: url) } catch { fail("cannot write \(url.path)") }
}

// MARK: Art

func line(_ c: CGContext, _ x1: Double, _ y1: Double, _ x2: Double, _ y2: Double, _ w: Double, _ col: CGColor) {
    c.setStrokeColor(col)
    c.setLineWidth(CGFloat(w))
    c.move(to: CGPoint(x: x1, y: y1))
    c.addLine(to: CGPoint(x: x2, y: y2))
    c.strokePath()
}

func dot(_ c: CGContext, _ x: Double, _ y: Double, _ r: Double, _ col: CGColor) {
    c.setFillColor(col)
    c.fillEllipse(in: CGRect(x: x - r, y: y - r, width: 2 * r, height: 2 * r))
}

let headX = 16.0, headY = 15.0, headR = 13.0, tipY = 39.5

func drawPinBody(_ c: CGContext, _ fill: CGColor) {
    let d = tipY - headY
    let theta = acos(headR / d)
    let start = atan2(cos(theta), sin(theta))
    let end = -Double.pi - start
    let steps = 96
    c.move(to: CGPoint(x: headX, y: tipY))
    for i in 0...steps {
        let a = start + (end - start) * Double(i) / Double(steps)
        c.addLine(to: CGPoint(x: headX + headR * cos(a), y: headY + headR * sin(a)))
    }
    c.closePath()
    c.setFillColor(fill)
    c.setStrokeColor(white)
    c.setLineWidth(1.5)
    c.drawPath(using: .fillStroke)
}

enum Kind: String, CaseIterable {
    case cafe, restaurant, bar

    var fill: CGColor {
        switch self {
        case .cafe: color(0.60, 0.36, 0.18)
        case .restaurant: color(0.80, 0.18, 0.20)
        case .bar: color(0.42, 0.24, 0.66)
        }
    }

    func glyph(_ c: CGContext) {
        switch self {
        case .cafe:
            c.setFillColor(white)
            c.addPath(CGPath(roundedRect: CGRect(x: 9.5, y: 10, width: 10, height: 10), cornerWidth: 2.5, cornerHeight: 2.5, transform: nil))
            c.fillPath()
            c.setStrokeColor(white)
            c.setLineWidth(1.6)
            c.strokeEllipse(in: CGRect(x: 18.2, y: 11.5, width: 5, height: 5))
            line(c, 8.5, 22, 20.5, 22, 1.6, white)
        case .restaurant:
            line(c, 12.5, 13, 12.5, 22, 1.8, white)
            line(c, 10.2, 8.5, 10.2, 13, 1.6, white)
            line(c, 14.8, 8.5, 14.8, 13, 1.6, white)
            line(c, 10.2, 13, 14.8, 13, 1.6, white)
            c.setFillColor(white)
            c.addPath(CGPath(roundedRect: CGRect(x: 18, y: 8.5, width: 3.4, height: 13.5), cornerWidth: 1.7, cornerHeight: 1.7, transform: nil))
            c.fillPath()
        case .bar:
            c.setFillColor(white)
            c.move(to: CGPoint(x: 9.5, y: 9)); c.addLine(to: CGPoint(x: 22.5, y: 9)); c.addLine(to: CGPoint(x: 16, y: 16.5))
            c.closePath()
            c.fillPath()
            line(c, 16, 16, 16, 21.5, 1.8, white)
            line(c, 12, 22, 20, 22, 1.8, white)
        }
    }
}

func drawKind(_ c: CGContext, _ kind: Kind) {
    drawPinBody(c, kind.fill)
    kind.glyph(c)
}

func drawMark(_ c: CGContext, id: Int) {
    let scrambled = UInt32(truncatingIfNeeded: UInt64(id) &* 2_654_435_761 & 0xFFFF_FFFF)
    let bits = Int(scrambled & 0x7FFF)
    let hue = Double((scrambled >> 15) & 0xF) / 16
    drawPinBody(c, hsv(hue, 0.65, 0.78))
    let cell = 2.6
    let originX = headX - 2.5 * cell, originY = headY - 2.5 * cell
    c.setFillColor(white)
    for row in 0..<5 {
        for col in 0..<3 where bits >> (row * 3 + col) & 1 == 1 {
            for x in Set([col, 4 - col]) {
                c.fill(CGRect(x: originX + Double(x) * cell, y: originY + Double(row) * cell, width: cell, height: cell))
            }
        }
    }
}

func drawChain(_ c: CGContext, _ name: String) {
    switch name {
    case "chain-slow":
        drawPinBody(c, color(0.30, 0.45, 0.62))
        c.setStrokeColor(white)
        c.setLineWidth(1.8)
        c.strokeEllipse(in: CGRect(x: headX - 6.5, y: headY - 6.5, width: 13, height: 13))
        line(c, headX, headY, headX, headY - 4.5, 1.8, white)
        line(c, headX, headY, headX + 3.5, headY, 1.8, white)
    case "chain-wrong":
        drawPinBody(c, color(0.15, 0.15, 0.15))
        c.setFillColor(white)
        c.fill(CGRect(x: headX - 5, y: headY - 5, width: 10, height: 10))
    default:
        let n = Int(name.dropFirst("chain-".count))!
        let hues = [0.0, 0.17, 0.33, 0.50, 0.83]
        drawPinBody(c, hsv(hues[n - 1], 0.70, 0.72))
        for i in 0..<n {
            let a = -Double.pi / 2 + 2 * Double.pi * Double(i) / Double(n)
            dot(c, headX + 5.5 * cos(a), headY + 5.5 * sin(a), 2.1, white)
        }
    }
}

func drawBubble(_ c: CGContext) {
    c.setFillColor(color(0.12, 0.30, 0.55))
    c.setStrokeColor(white)
    c.setLineWidth(2)
    let rect = CGRect(x: 1.5, y: 1.5, width: Double(bubbleSize) - 3, height: Double(bubbleSize) - 3)
    c.addEllipse(in: rect)
    c.drawPath(using: .fillStroke)
}

let digitFont: CTFont = {
    let url = URL(fileURLWithPath: #filePath).deletingLastPathComponent().deletingLastPathComponent()
        .deletingLastPathComponent().appendingPathComponent("examples/look/fonts/NotoSans-Bold.ttf")
    guard let descriptors = CTFontManagerCreateFontDescriptorsFromURL(url as CFURL) as? [CTFontDescriptor],
        let descriptor = descriptors.first
    else { fail("cannot load \(url.path)") }
    return CTFontCreateWithFontDescriptor(descriptor, 18, nil)
}()

// Centred on the cell: across by the digit's advance, so every digit sits alike; down by its ink.
func drawDigit(_ c: CGContext, _ d: Int) {
    var glyph = CGGlyph()
    var unit = UniChar(48 + d)
    guard CTFontGetGlyphsForCharacters(digitFont, &unit, &glyph, 1) else { fail("no digit glyph") }
    var advance = CGSize.zero
    CTFontGetAdvancesForGlyphs(digitFont, .horizontal, &glyph, &advance, 1)
    let ink = CTFontGetBoundingRectsForGlyphs(digitFont, .horizontal, &glyph, nil, 1)
    let origin = CGPoint(x: (Double(digitW) - advance.width) / 2, y: Double(digitH) / 2 + (ink.minY + ink.maxY) / 2)
    c.saveGState()
    c.translateBy(x: origin.x, y: origin.y)
    c.scaleBy(x: 1, y: -1)
    c.setFillColor(white)
    var at = CGPoint.zero
    CTFontDrawGlyphs(digitFont, &glyph, &at, 1, c)
    c.restoreGState()
}

// MARK: Images

let imagesDir = outDir.appendingPathComponent("images")
let picturesDir = outDir.appendingPathComponent("pictures")

for n in scales {
    for kind in Kind.allCases {
        writePNG(imagesDir.appendingPathComponent("\(kind.rawValue)@\(n)x.png"), pxW: pinW * n, pxH: pinH * n, scale: n) { drawKind($0, kind) }
    }
    writePNG(imagesDir.appendingPathComponent("bubble@\(n)x.png"), pxW: bubbleSize * n, pxH: bubbleSize * n, scale: n, drawBubble)
    for d in 0...9 {
        writePNG(imagesDir.appendingPathComponent("\(d)@\(n)x.png"), pxW: digitW * n, pxH: digitH * n, scale: n) { drawDigit($0, d) }
    }
    for name in ["chain-1", "chain-2", "chain-3", "chain-4", "chain-5", "chain-slow"] {
        writePNG(picturesDir.appendingPathComponent("\(name)@\(n)x.png"), pxW: pinW * n, pxH: pinH * n, scale: n) { drawChain($0, name) }
    }
    writePNG(picturesDir.appendingPathComponent("chain-wrong@\(n)x.png"), pxW: pinW * n + 4, pxH: pinH * n, scale: n, offsetX: 2) { drawChain($0, "chain-wrong") }
}

// MARK: Venues

let cities: [(Double, Double)] = [
    (-74.01, 40.71), (-118.24, 34.05), (-87.63, 41.88), (-95.37, 29.76), (-75.17, 39.95), (-112.07, 33.45),
    (-122.42, 37.77), (-122.33, 47.61), (-71.06, 42.36), (-77.04, 38.91), (-80.19, 25.76), (-84.39, 33.75),
    (-104.99, 39.74), (-97.74, 30.27), (-96.80, 32.78), (-115.14, 36.17), (-117.16, 32.72), (-93.27, 44.98),
    (-83.05, 42.33), (-79.38, 43.65), (-73.57, 45.50), (-123.12, 49.28), (-114.07, 51.05), (-99.13, 19.43),
    (-103.35, 20.67), (-100.31, 25.69), (-66.90, 10.48), (-74.07, 4.71), (-75.57, 6.25), (-77.04, -12.05),
    (-78.47, -0.18), (-70.65, -33.45), (-58.38, -34.60), (-56.19, -34.90), (-46.63, -23.55), (-43.17, -22.91),
    (-38.52, -12.97), (-47.88, -15.79), (-68.12, -16.50), (-57.64, -25.26), (-0.13, 51.51), (2.35, 48.86),
    (13.40, 52.52), (11.58, 48.14), (9.99, 53.55), (8.68, 50.11), (6.96, 50.94), (4.90, 52.37), (4.35, 50.85),
    (8.54, 47.38), (6.14, 46.20), (16.37, 48.21), (14.42, 50.09), (21.01, 52.23), (19.94, 50.06), (19.04, 47.50),
    (23.73, 37.98), (12.50, 41.90), (9.19, 45.46), (14.27, 40.85), (11.26, 43.77), (-3.70, 40.42), (2.17, 41.39),
    (-0.38, 39.47), (-9.14, 38.72), (-8.61, 41.15), (-6.26, 53.35), (-3.19, 55.95), (-2.24, 53.48), (-1.90, 52.49),
    (-4.25, 55.86), (18.07, 59.33), (10.75, 59.91), (12.57, 55.68), (24.94, 60.17), (30.52, 50.45), (37.62, 55.76),
    (30.32, 59.93), (26.10, 44.43), (23.32, 42.70), (20.46, 44.79), (28.98, 41.01), (32.86, 39.93), (27.14, 38.42),
    (35.50, 33.89), (35.22, 31.77), (34.78, 32.09), (31.24, 30.04), (3.06, 36.75), (-7.59, 33.57), (10.18, 36.81),
    (3.38, 6.52), (-0.19, 5.60), (-17.44, 14.69), (36.82, -1.29), (32.58, 0.35), (39.27, -6.80), (28.05, -26.20),
    (18.42, -33.92), (31.03, -29.86), (15.28, -4.32), (13.23, -8.84), (32.53, 15.50), (38.76, 9.03), (46.68, 24.71),
    (39.83, 21.42), (55.27, 25.20), (51.39, 35.69), (44.37, 33.31), (69.17, 41.31), (71.43, 51.17), (67.00, 24.86),
    (74.34, 31.52), (77.21, 28.61), (72.88, 19.08), (77.59, 12.97), (80.27, 13.08), (88.36, 22.57), (90.41, 23.81),
    (79.86, 6.93), (85.32, 27.72), (100.50, 13.76), (106.85, -6.21), (112.75, -7.25), (101.69, 3.14), (103.82, 1.35),
    (106.66, 10.82), (105.83, 21.03), (121.00, 14.60), (114.17, 22.32), (113.26, 23.13), (121.47, 31.23),
    (116.41, 39.90), (104.07, 30.66), (114.31, 30.59), (108.94, 34.34), (126.98, 37.57), (129.08, 35.18),
    (139.69, 35.69), (135.50, 34.69), (136.91, 35.18), (130.40, 33.59), (141.35, 43.06), (121.56, 25.04),
    (151.21, -33.87), (144.96, -37.81), (153.03, -27.47), (115.86, -31.95), (174.76, -36.85), (-157.86, 21.31),
]

let kinds: [(Kind, Double)] = [(.cafe, 0.40), (.restaurant, 0.35), (.bar, 0.25)]

func pickKind(_ rng: inout SplitMix) -> Kind {
    var u = rng.unit()
    for (k, w) in kinds { if u < w { return k }; u -= w }
    return .bar
}

func pickChain(_ rng: inout SplitMix) -> String? {
    guard rng.unit() < 0.2 else { return nil }
    let u = rng.unit()
    if u < 0.08 { return "chain-slow" }
    if u < 0.16 { return "chain-wrong" }
    if u < 0.24 { return "chain-none" }
    return "chain-\(rng.below(5) + 1)"
}

struct Venue {
    var id: String, lon: Double, lat: Double, image: Kind, picture: String?, title: String, importance: Double
}

let romeWords: [Kind: [String]] = [
    .cafe: ["Caffè", "Torrefazione", "Pasticceria", "Caffetteria"],
    .restaurant: ["Trattoria", "Osteria", "Ristorante", "Pizzeria"],
    .bar: ["Bar", "Enoteca", "Vineria", "Bottega"],
]
let romeNames = [
    "Aurora", "del Corso", "da Mario", "Luna", "al Pantheon", "Trastevere", "San Pietro", "Rossi", "da Gigi",
    "Bella Vista", "Navona", "Monti", "Testaccio", "Sant'Eustachio", "dei Fiori", "La Pergola", "Gianicolo",
    "Campo", "da Enzo", "Il Sole",
]
let worldWords: [Kind: [String]] = [
    .cafe: ["Café", "Coffee House", "Espresso Bar", "Bakery"],
    .restaurant: ["Kitchen", "Bistro", "Grill", "Table"],
    .bar: ["Bar", "Tavern", "Lounge", "Taproom"],
]
let worldNames = [
    "Harbor", "Juniper", "Corner", "Linden", "Copper", "Saffron", "Willow", "Marigold", "North Star", "Oak",
    "Blue Door", "Lantern", "Fig", "Old Town", "Clover", "Ember", "Parkside", "Union", "Maple", "Riverside",
]

// A plausible venue name from its own stream, so the venues themselves do not change.
func title(_ number: Int, _ kind: Kind, rome: Bool) -> String {
    var r = SplitMix(state: 0x5469_746C_6500_0000 ^ UInt64(number))
    let words = (rome ? romeWords : worldWords)[kind]!
    let names = rome ? romeNames : worldNames
    let word = words[r.below(words.count)], name = names[r.below(names.count)]
    return rome ? "\(word) \(name)" : "\(name) \(word)"
}

var rng = SplitMix(state: 0x4D6F_7361_6963_0001)
var venues: [Venue] = []
venues.reserveCapacity(2000 + worldCount)
var ownIds: [Int] = []

func add(_ lon: Double, _ lat: Double, rome: Bool) {
    let number = venues.count + 1
    let id = String(format: "v%05d", number)
    let kind = pickKind(&rng)
    var picture: String?
    if kind != .restaurant { picture = pickChain(&rng) }
    if rome && kind == .restaurant {
        picture = id
        ownIds.append(number)
    }
    venues.append(Venue(
        id: id, lon: lon, lat: lat, image: kind, picture: picture, title: title(number, kind, rome: rome),
        importance: rng.unit()))
}

for _ in 0..<2000 {
    var lon: Double, lat: Double
    if rng.unit() < 0.6 {
        lon = min(max(12.4964 + rng.gauss() * 0.04, 12.35), 12.65)
        lat = min(max(41.9028 + rng.gauss() * 0.03, 41.78), 42.00)
    } else {
        lon = 12.35 + rng.unit() * 0.30
        lat = 41.78 + rng.unit() * 0.22
    }
    add(lon, lat, rome: true)
}

for _ in 0..<worldCount {
    let city = cities[rng.below(cities.count)]
    let lat = min(max(city.1 + rng.gauss() * 0.06, -85), 85)
    var lon = city.0 + rng.gauss() * 0.06 / max(cos(city.1 * Double.pi / 180), 0.2)
    if lon > 180 { lon -= 360 } else if lon < -180 { lon += 360 }
    add(lon, lat, rome: false)
}

for n in scales {
    for number in ownIds {
        writePNG(picturesDir.appendingPathComponent(String(format: "v%05d@\(n)x.png", number)), pxW: pinW * n, pxH: pinH * n, scale: n) { drawMark($0, id: number) }
    }
}

var json = "{\n  \"images\": {\n"
var entries: [String] = []
for kind in Kind.allCases { entries.append("    \"\(kind.rawValue)\": { \"anchor\": [0.5, 1.0] }") }
entries.append("    \"bubble\": { \"anchor\": [0.5, 0.5] }")
for d in 0...9 { entries.append("    \"\(d)\": { \"anchor\": [0.5, 0.5] }") }
json += entries.joined(separator: ",\n")
json += "\n  },\n  \"bubble\": { \"image\": \"bubble\", \"digits\": [" + (0...9).map { "\"\($0)\"" }.joined(separator: ", ") + "] },\n  \"pins\": [\n"
json += venues.map { v in
    let picture = v.picture.map { ", \"picture\": \"\($0)\"" } ?? ""
    return String(format: "    { \"id\": \"%@\", \"lon\": %.6f, \"lat\": %.6f, \"image\": \"%@\"%@, \"title\": \"%@\", \"importance\": %.4f }",
                  v.id, v.lon, v.lat, v.image.rawValue, picture, v.title, v.importance)
}.joined(separator: ",\n")
json += "\n  ]\n}\n"
do { try json.write(to: outDir.appendingPathComponent("venues.json"), atomically: true, encoding: .utf8) } catch { fail("cannot write venues.json") }
