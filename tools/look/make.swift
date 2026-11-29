import CoreGraphics
import Foundation
import ImageIO

func fail(_ message: String) -> Never {
    FileHandle.standardError.write(Data((message + "\n").utf8))
    exit(2)
}

let outDir = URL(fileURLWithPath: #filePath).deletingLastPathComponent()
    .deletingLastPathComponent().deletingLastPathComponent()
    .appendingPathComponent("examples/look/icons")
let fm = FileManager.default
try? fm.removeItem(at: outDir)
do { try fm.createDirectory(at: outDir, withIntermediateDirectories: true) } catch { fail("cannot create \(outDir.path)") }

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

let shieldW = 28.0, shieldH = 20.0

// Straight top and bottom between the ends, so the middle column is a plain slice.
func shieldPath(_ c: CGContext, pointed: Bool, radius: Double) {
    let l = 1.0, r = shieldW - 1, t = 1.0, b = shieldH - 1, mid = shieldH / 2
    if pointed {
        c.move(to: CGPoint(x: l + 7, y: t))
        c.addLine(to: CGPoint(x: r - 7, y: t))
        c.addLine(to: CGPoint(x: r, y: mid))
        c.addLine(to: CGPoint(x: r - 7, y: b))
        c.addLine(to: CGPoint(x: l + 7, y: b))
        c.addLine(to: CGPoint(x: l, y: mid))
        c.closePath()
    } else {
        c.addPath(CGPath(roundedRect: CGRect(x: l, y: t, width: r - l, height: b - t), cornerWidth: radius, cornerHeight: radius, transform: nil))
    }
}

func drawShield(_ c: CGContext, fill: CGColor, pointed: Bool, radius: Double) {
    shieldPath(c, pointed: pointed, radius: radius)
    c.setFillColor(fill)
    c.setStrokeColor(white)
    c.setLineWidth(1.5)
    c.drawPath(using: .fillStroke)
}

// A ring, drawn white so the style's tint gives its colour; the map shows through its middle.
func drawTintRing(_ c: CGContext, diameter: Double, stroke: Double) {
    c.setStrokeColor(white)
    c.setLineWidth(CGFloat(stroke))
    let inset = 1 + stroke / 2
    c.strokeEllipse(in: CGRect(x: inset, y: inset, width: diameter - stroke, height: diameter - stroke))
}

// A coloured disc of the given diameter with a 1 point margin; the glyph is drawn white around the centre.
func drawBadge(_ c: CGContext, diameter: Double, fill: CGColor, ring: Double = 0, glyph: (CGContext) -> Void) {
    c.setFillColor(fill)
    c.fillEllipse(in: CGRect(x: 1, y: 1, width: diameter, height: diameter))
    if ring > 0 {
        c.setStrokeColor(white)
        c.setLineWidth(CGFloat(ring))
        let inset = 1 + ring / 2
        c.strokeEllipse(in: CGRect(x: inset, y: inset, width: diameter - ring, height: diameter - ring))
    }
    c.saveGState()
    c.translateBy(x: 1 + diameter / 2, y: 1 + diameter / 2)
    c.setFillColor(white)
    glyph(c)
    c.restoreGState()
}

func glyphTree(_ c: CGContext) {
    for (top, bottom, half) in [(-5.0, -0.8, 3.0), (-2.8, 2.6, 4.2)] {
        c.move(to: CGPoint(x: 0, y: top))
        c.addLine(to: CGPoint(x: half, y: bottom))
        c.addLine(to: CGPoint(x: -half, y: bottom))
        c.closePath()
        c.fillPath()
    }
    c.fill(CGRect(x: -0.8, y: 2.6, width: 1.6, height: 2.2))
}

func glyphPeak(_ c: CGContext) {
    c.move(to: CGPoint(x: -5, y: 3.5))
    c.addLine(to: CGPoint(x: -1.2, y: -3.8))
    c.addLine(to: CGPoint(x: 1.2, y: 0))
    c.addLine(to: CGPoint(x: 2.4, y: -1.6))
    c.addLine(to: CGPoint(x: 5, y: 3.5))
    c.closePath()
    c.fillPath()
}

func glyphTemple(_ c: CGContext) {
    c.move(to: CGPoint(x: -5, y: -2.2))
    c.addLine(to: CGPoint(x: 0, y: -5))
    c.addLine(to: CGPoint(x: 5, y: -2.2))
    c.closePath()
    c.fillPath()
    c.fill(CGRect(x: -4.6, y: -1.7, width: 9.2, height: 0.9))
    for x in [-3.9, -1.7, 0.5, 2.7] { c.fill(CGRect(x: x, y: -0.4, width: 1.2, height: 3.6)) }
    c.fill(CGRect(x: -5, y: 3.5, width: 10, height: 1.3))
}

func glyphCamera(_ c: CGContext) {
    c.addPath(CGPath(roundedRect: CGRect(x: -5, y: -2.6, width: 10, height: 7), cornerWidth: 1.4, cornerHeight: 1.4, transform: nil))
    c.addEllipse(in: CGRect(x: -2.5, y: -1.4, width: 5, height: 5))
    c.fillPath(using: .evenOdd)
    c.fill(CGRect(x: -2, y: -4.2, width: 4, height: 1.8))
    c.fillEllipse(in: CGRect(x: -1.2, y: -0.1, width: 2.4, height: 2.4))
}

func glyphFrame(_ c: CGContext) {
    c.addRect(CGRect(x: -4.6, y: -3.8, width: 9.2, height: 7.6))
    c.addRect(CGRect(x: -3.2, y: -2.4, width: 6.4, height: 4.8))
    c.fillPath(using: .evenOdd)
    c.fill(CGRect(x: -1.6, y: -0.8, width: 3.2, height: 1.6))
}

func glyphMask(_ c: CGContext) {
    c.move(to: CGPoint(x: -4.6, y: -4))
    c.addLine(to: CGPoint(x: 4.6, y: -4))
    c.addLine(to: CGPoint(x: 4.6, y: 0.5))
    c.addQuadCurve(to: CGPoint(x: 0, y: 4.6), control: CGPoint(x: 4.6, y: 4.6))
    c.addQuadCurve(to: CGPoint(x: -4.6, y: 0.5), control: CGPoint(x: -4.6, y: 4.6))
    c.closePath()
    c.addEllipse(in: CGRect(x: -3.1, y: -2.1, width: 2.3, height: 1.5))
    c.addEllipse(in: CGRect(x: 0.8, y: -2.1, width: 2.3, height: 1.5))
    c.addEllipse(in: CGRect(x: -1.9, y: 1.2, width: 3.8, height: 1.5))
    c.fillPath(using: .evenOdd)
}

// A domed church: cross, dome on a drum, and a wide body with an arched door.
func glyphDome(_ c: CGContext) {
    c.fill(CGRect(x: -0.45, y: -5.6, width: 0.9, height: 2.2))
    c.fill(CGRect(x: -1.2, y: -5, width: 2.4, height: 0.8))
    c.move(to: CGPoint(x: -3, y: -0.6))
    c.addArc(center: CGPoint(x: 0, y: -0.6), radius: 3, startAngle: .pi, endAngle: 0, clockwise: false)
    c.closePath()
    c.fillPath()
    c.fill(CGRect(x: -3.4, y: -0.4, width: 6.8, height: 0.9))
    c.addRect(CGRect(x: -4.8, y: 0.8, width: 9.6, height: 4))
    c.move(to: CGPoint(x: -1, y: 4.8))
    c.addLine(to: CGPoint(x: -1, y: 3))
    c.addArc(center: CGPoint(x: 0, y: 3), radius: 1, startAngle: .pi, endAngle: 0, clockwise: false)
    c.addLine(to: CGPoint(x: 1, y: 4.8))
    c.closePath()
    c.fillPath(using: .evenOdd)
}

func glyphTrain(_ c: CGContext) {
    c.addPath(CGPath(roundedRect: CGRect(x: -3.4, y: -4.8, width: 6.8, height: 8.2), cornerWidth: 1.6, cornerHeight: 1.6, transform: nil))
    c.addRect(CGRect(x: -2.4, y: -3.6, width: 4.8, height: 3))
    c.addEllipse(in: CGRect(x: -2.3, y: 0.9, width: 1.4, height: 1.4))
    c.addEllipse(in: CGRect(x: 0.9, y: 0.9, width: 1.4, height: 1.4))
    c.fillPath(using: .evenOdd)
    c.fill(CGRect(x: -3.6, y: 3.6, width: 1.2, height: 1.4))
    c.fill(CGRect(x: 2.4, y: 3.6, width: 1.2, height: 1.4))
}

func glyphPlane(_ c: CGContext) {
    let points: [(Double, Double)] = [(0, -5.2), (0.9, -4.2), (0.9, -1.2), (5, 1.4), (5, 2.6), (0.9, 1.2), (0.7, 3.4), (2, 4.4), (2, 5), (0, 4.6), (-2, 5), (-2, 4.4), (-0.7, 3.4), (-0.9, 1.2), (-5, 2.6), (-5, 1.4), (-0.9, -1.2), (-0.9, -4.2)]
    for (i, p) in points.enumerated() {
        if i == 0 { c.move(to: CGPoint(x: p.0, y: p.1)) } else { c.addLine(to: CGPoint(x: p.0, y: p.1)) }
    }
    c.closePath()
    c.fillPath()
}

func glyphCross(_ c: CGContext) {
    c.fill(CGRect(x: -1.5, y: -4.8, width: 3, height: 9.6))
    c.fill(CGRect(x: -4.8, y: -1.5, width: 9.6, height: 3))
}

func glyphCap(_ c: CGContext) {
    c.move(to: CGPoint(x: 0, y: -4.4))
    c.addLine(to: CGPoint(x: 5.6, y: -1.4))
    c.addLine(to: CGPoint(x: 0, y: 1.6))
    c.addLine(to: CGPoint(x: -5.6, y: -1.4))
    c.closePath()
    c.fillPath()
    c.move(to: CGPoint(x: -3.2, y: 0.4))
    c.addLine(to: CGPoint(x: -3.2, y: 3))
    c.addQuadCurve(to: CGPoint(x: 3.2, y: 3), control: CGPoint(x: 0, y: 5.2))
    c.addLine(to: CGPoint(x: 3.2, y: 0.4))
    c.addLine(to: CGPoint(x: 0, y: 2.2))
    c.closePath()
    c.fillPath()
}

// A ring with a dot in its middle, drawn white for the style's tint.
func drawCapital(_ c: CGContext) {
    drawTintRing(c, diameter: 8, stroke: 1.4)
    c.setFillColor(white)
    c.fillEllipse(in: CGRect(x: 3.6, y: 3.6, width: 2.8, height: 2.8))
}

func hex(_ v: Int) -> CGColor { color(Double(v >> 16 & 0xFF) / 255, Double(v >> 8 & 0xFF) / 255, Double(v & 0xFF) / 255) }

let icons: [(name: String, w: Int, h: Int, draw: (CGContext) -> Void)] = [
    ("dot_1", 9, 9, { drawTintRing($0, diameter: 6.5, stroke: 1.5) }),
    ("dot_2", 8, 8, { drawTintRing($0, diameter: 5.5, stroke: 1.35) }),
    ("dot_3", 7, 7, { drawTintRing($0, diameter: 4.6, stroke: 1.2) }),
    ("park", 16, 16, { drawBadge($0, diameter: 14, fill: hex(0x4E9A5A), glyph: glyphTree) }),
    ("peak", 16, 16, { drawBadge($0, diameter: 14, fill: hex(0x8A7158), glyph: glyphPeak) }),
    ("landmark", 18, 18, { drawBadge($0, diameter: 16, fill: hex(0x535A6B), ring: 1.5, glyph: glyphTemple) }),
    ("poi_sight", 16, 16, { drawBadge($0, diameter: 14, fill: hex(0x8F7B69), glyph: glyphCamera) }),
    ("poi_museum", 16, 16, { drawBadge($0, diameter: 14, fill: hex(0xC9468A), glyph: glyphFrame) }),
    ("poi_theatre", 16, 16, { drawBadge($0, diameter: 14, fill: hex(0xC9468A), glyph: glyphMask) }),
    ("poi_worship", 16, 16, { drawBadge($0, diameter: 14, fill: hex(0x7A7884), glyph: glyphDome) }),
    ("poi_transit", 16, 16, { drawBadge($0, diameter: 14, fill: hex(0x2F74DD), glyph: glyphTrain) }),
    ("poi_airport", 16, 16, { drawBadge($0, diameter: 14, fill: hex(0x2F74DD), glyph: glyphPlane) }),
    ("poi_hospital", 16, 16, { drawBadge($0, diameter: 14, fill: hex(0xD9473F), glyph: glyphCross) }),
    ("poi_university", 16, 16, { drawBadge($0, diameter: 14, fill: hex(0xA87342), glyph: glyphCap) }),
    ("capital", 10, 10, drawCapital),
    ("shield_motorway", 28, 20, { drawShield($0, fill: color(0.07, 0.48, 0.29), pointed: false, radius: 7) }),
    ("shield_trunk", 28, 20, { drawShield($0, fill: color(0.12, 0.36, 0.72), pointed: true, radius: 0) }),
    ("shield_primary", 28, 20, { drawShield($0, fill: color(0.20, 0.45, 0.62), pointed: false, radius: 4) }),
]

for icon in icons {
    for n in [1, 2, 3] {
        writePNG(outDir.appendingPathComponent("\(icon.name)@\(n)x.png"), pxW: icon.w * n, pxH: icon.h * n, scale: n, icon.draw)
    }
}
