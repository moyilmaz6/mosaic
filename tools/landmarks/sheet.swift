// swift sheet.swift <out.png> <columns> <image>...: a captioned contact sheet at most 2400 px wide, each caption the file's name.
import AppKit

let args = CommandLine.arguments
guard args.count >= 4, let columns = Int(args[2]), columns > 0 else {
    FileHandle.standardError.write(Data("usage: sheet.swift <out.png> <columns> <image>...\n".utf8))
    exit(2)
}
let files = Array(args[3...])
let images = files.map { file -> NSImage in
    guard let image = NSImage(contentsOfFile: file) else {
        FileHandle.standardError.write(Data("cannot read \(file)\n".utf8))
        exit(1)
    }
    return image
}
let cellWidth = min(800, 2400 / columns)
let cellHeight = cellWidth * 5 / 8
let caption = 26
let rows = (images.count + columns - 1) / columns
let width = cellWidth * columns
let height = (cellHeight + caption) * rows
let sheet = NSBitmapImageRep(
    bitmapDataPlanes: nil, pixelsWide: width, pixelsHigh: height, bitsPerSample: 8, samplesPerPixel: 4,
    hasAlpha: true, isPlanar: false, colorSpaceName: .deviceRGB, bytesPerRow: 0, bitsPerPixel: 0)!
NSGraphicsContext.current = NSGraphicsContext(bitmapImageRep: sheet)
NSColor(white: 0.12, alpha: 1).setFill()
NSRect(x: 0, y: 0, width: width, height: height).fill()
for (i, image) in images.enumerated() {
    let x = (i % columns) * cellWidth
    let y = height - (i / columns + 1) * (cellHeight + caption)
    let scale = min(Double(cellWidth) / image.size.width, Double(cellHeight) / image.size.height)
    let w = image.size.width * scale
    let h = image.size.height * scale
    image.draw(in: NSRect(x: Double(x) + (Double(cellWidth) - w) / 2, y: Double(y) + (Double(cellHeight) - h) / 2, width: w, height: h))
    let name = URL(fileURLWithPath: files[i]).deletingPathExtension().lastPathComponent
    (name as NSString).draw(
        at: NSPoint(x: x + 8, y: y + cellHeight + 5),
        withAttributes: [.foregroundColor: NSColor.white, .font: NSFont.systemFont(ofSize: 15)])
}
try! sheet.representation(using: .png, properties: [:])!.write(to: URL(fileURLWithPath: args[1]))
