import Foundation

func fail(_ message: String) -> Never {
    FileHandle.standardError.write(Data((message + "\n").utf8))
    exit(2)
}

let outFile = URL(fileURLWithPath: #filePath).deletingLastPathComponent()
    .deletingLastPathComponent().deletingLastPathComponent()
    .appendingPathComponent("examples/look/models/tree.glb")
do {
    try FileManager.default.createDirectory(at: outFile.deletingLastPathComponent(), withIntermediateDirectories: true)
} catch { fail("cannot create \(outFile.deletingLastPathComponent().path)") }

typealias Vec = (x: Float, y: Float, z: Float)

func sub(_ a: Vec, _ b: Vec) -> Vec { (a.x - b.x, a.y - b.y, a.z - b.z) }
func cross(_ a: Vec, _ b: Vec) -> Vec { (a.y * b.z - a.z * b.y, a.z * b.x - a.x * b.z, a.x * b.y - a.y * b.x) }
func dot(_ a: Vec, _ b: Vec) -> Float { a.x * b.x + a.y * b.y + a.z * b.z }
func unit(_ a: Vec) -> Vec {
    let n = dot(a, a).squareRoot()
    return (a.x / n, a.y / n, a.z / n)
}

struct Mesh {
    var positions: [Vec] = []
    var normals: [Vec] = []

    // A triangle with its own flat normal, wound counter-clockwise seen from away from `inside`.
    mutating func triangle(_ a: Vec, _ b: Vec, _ c: Vec, awayFrom inside: Vec) {
        var (b, c) = (b, c)
        var n = cross(sub(b, a), sub(c, a))
        let middle: Vec = ((a.x + b.x + c.x) / 3, (a.y + b.y + c.y) / 3, (a.z + b.z + c.z) / 3)
        if dot(n, sub(middle, inside)) < 0 {
            swap(&b, &c)
            n = (-n.x, -n.y, -n.z)
        }
        let flat = unit(n)
        positions += [a, b, c]
        normals += [flat, flat, flat]
    }
}

// MARK: Trunk, a hexagonal prism of radius 0.3 m from 0 to 2.5 m

var trunk = Mesh()
do {
    let radius: Float = 0.3
    let ring: [(Float, Float)] = (0..<6).map { i in
        let angle = Float(i) * Float.pi / 3
        return (radius * cos(angle), radius * sin(angle))
    }
    for i in 0..<6 {
        let (x0, z0) = ring[i]
        let (x1, z1) = ring[(i + 1) % 6]
        let a: Vec = (x0, 0, z0), b: Vec = (x1, 0, z1), c: Vec = (x1, 2.5, z1), d: Vec = (x0, 2.5, z0)
        let axis: Vec = (0, 1.25, 0)
        trunk.triangle(a, b, c, awayFrom: axis)
        trunk.triangle(a, c, d, awayFrom: axis)
    }
}

// MARK: Crown, an icosahedron of radius 2.6 m centred 5.0 m up

var crown = Mesh()
do {
    let phi = (1 + Float(5).squareRoot()) / 2
    let raw: [Vec] = [
        (-1, phi, 0), (1, phi, 0), (-1, -phi, 0), (1, -phi, 0),
        (0, -1, phi), (0, 1, phi), (0, -1, -phi), (0, 1, -phi),
        (phi, 0, -1), (phi, 0, 1), (-phi, 0, -1), (-phi, 0, 1),
    ]
    let radius: Float = 2.6
    let centre: Vec = (0, 5.0, 0)
    let corners = raw.map { v -> Vec in
        let u = unit(v)
        return (u.x * radius + centre.x, u.y * radius + centre.y, u.z * radius + centre.z)
    }
    let faces: [(Int, Int, Int)] = [
        (0, 11, 5), (0, 5, 1), (0, 1, 7), (0, 7, 10), (0, 10, 11),
        (1, 5, 9), (5, 11, 4), (11, 10, 2), (10, 7, 6), (7, 1, 8),
        (3, 9, 4), (3, 4, 2), (3, 2, 6), (3, 6, 8), (3, 8, 9),
        (4, 9, 5), (2, 4, 11), (6, 2, 10), (8, 6, 7), (9, 8, 1),
    ]
    for (a, b, c) in faces { crown.triangle(corners[a], corners[b], corners[c], awayFrom: centre) }
}

// MARK: glTF

func le<T: FixedWidthInteger>(_ v: T) -> [UInt8] { withUnsafeBytes(of: v.littleEndian) { Array($0) } }
func le(_ v: Float) -> [UInt8] { le(v.bitPattern) }

func padded(_ bytes: [UInt8], with pad: UInt8) -> [UInt8] {
    bytes + [UInt8](repeating: pad, count: (4 - bytes.count % 4) % 4)
}

let primitives: [(mesh: Mesh, colour: (Float, Float, Float))] = [
    (trunk, (0.20, 0.12, 0.06)),
    (crown, (0.10, 0.30, 0.08)),
]

var bin: [UInt8] = []
var views: [String] = []
var accessors: [String] = []
var primitiveJSON: [String] = []
var materials: [String] = []

for (index, item) in primitives.enumerated() {
    let count = item.mesh.positions.count
    let lo = (item.mesh.positions.map(\.x).min()!, item.mesh.positions.map(\.y).min()!, item.mesh.positions.map(\.z).min()!)
    let hi = (item.mesh.positions.map(\.x).max()!, item.mesh.positions.map(\.y).max()!, item.mesh.positions.map(\.z).max()!)
    let firstView = views.count

    let positions = item.mesh.positions.flatMap { le($0.x) + le($0.y) + le($0.z) }
    let normals = item.mesh.normals.flatMap { le($0.x) + le($0.y) + le($0.z) }
    let indices = padded((0..<count).flatMap { le(UInt16($0)) }, with: 0)
    let parts: [(bytes: [UInt8], length: Int, target: Int)] = [
        (positions, positions.count, 34962),
        (normals, normals.count, 34962),
        (indices, count * 2, 34963),
    ]
    for part in parts {
        views.append(#"{"buffer":0,"byteOffset":\#(bin.count),"byteLength":\#(part.length),"target":\#(part.target)}"#)
        bin += part.bytes
    }
    accessors.append(#"{"bufferView":\#(firstView),"componentType":5126,"count":\#(count),"type":"VEC3","min":[\#(lo.0),\#(lo.1),\#(lo.2)],"max":[\#(hi.0),\#(hi.1),\#(hi.2)]}"#)
    accessors.append(#"{"bufferView":\#(firstView + 1),"componentType":5126,"count":\#(count),"type":"VEC3"}"#)
    accessors.append(#"{"bufferView":\#(firstView + 2),"componentType":5123,"count":\#(count),"type":"SCALAR"}"#)
    let base = index * 3
    primitiveJSON.append(#"{"attributes":{"POSITION":\#(base),"NORMAL":\#(base + 1)},"indices":\#(base + 2),"material":\#(index),"mode":4}"#)
    materials.append(#"{"pbrMetallicRoughness":{"baseColorFactor":[\#(item.colour.0),\#(item.colour.1),\#(item.colour.2),1.0],"metallicFactor":0.0,"roughnessFactor":1.0}}"#)
}

let json = """
{"asset":{"version":"2.0","generator":"tools/look/tree.swift"},"scene":0,"scenes":[{"nodes":[0]}],\
"nodes":[{"mesh":0,"name":"tree"}],"meshes":[{"primitives":[\(primitiveJSON.joined(separator: ","))]}],\
"materials":[\(materials.joined(separator: ","))],"accessors":[\(accessors.joined(separator: ","))],\
"bufferViews":[\(views.joined(separator: ","))],"buffers":[{"byteLength":\(bin.count)}]}
"""
let jsonChunk = padded(Array(json.utf8), with: 0x20)
let binChunk = padded(bin, with: 0)
let total = 12 + 8 + jsonChunk.count + 8 + binChunk.count

var glb: [UInt8] = le(UInt32(0x4654_6C67)) + le(UInt32(2)) + le(UInt32(total))
glb += le(UInt32(jsonChunk.count)) + le(UInt32(0x4E4F_534A)) + jsonChunk
glb += le(UInt32(binChunk.count)) + le(UInt32(0x004E_4942)) + binChunk

do { try Data(glb).write(to: outFile) } catch { fail("cannot write \(outFile.path)") }
