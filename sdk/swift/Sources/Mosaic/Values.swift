import MosaicCore
import UIKit

public struct Camera: Equatable, Sendable {
    public var lon: Double
    public var lat: Double
    public var zoom: Double
    public var bearing: Double
    public var tilt: Double = 0

    public init(lon: Double, lat: Double, zoom: Double, bearing: Double, tilt: Double = 0) {
        self.lon = lon
        self.lat = lat
        self.zoom = zoom
        self.bearing = bearing
        self.tilt = tilt
    }
}

public struct Pin: Equatable, Sendable {
    public var id: String
    public var lon: Double
    public var lat: Double
    public var image: String
    public var picture: String?
    public var title: String?
    public var importance: Double
    public var accessibilityLabel: String?

    public init(
        id: String, lon: Double, lat: Double, image: String, picture: String? = nil, title: String? = nil,
        importance: Double, accessibilityLabel: String? = nil
    ) {
        self.id = id
        self.lon = lon
        self.lat = lat
        self.image = image
        self.picture = picture
        self.title = title
        self.importance = importance
        self.accessibilityLabel = accessibilityLabel
    }
}

public struct PinImage {
    public var image: UIImage
    public var anchorX: Double
    public var anchorY: Double

    public init(image: UIImage, anchorX: Double, anchorY: Double) {
        self.image = image
        self.anchorX = anchorX
        self.anchorY = anchorY
    }
}

// `accessibilityLabel` is what assistive technology reads for a bubble, `{count}` replaced by its count; nil: the count.
public struct Bubble: Equatable, Sendable {
    public var image: String
    public var digits: [String]
    public var accessibilityLabel: String?

    public init(image: String, digits: [String], accessibilityLabel: String? = nil) {
        self.image = image
        self.digits = digits
        self.accessibilityLabel = accessibilityLabel
    }
}

extension Camera {
    init(_ c: MosaicCamera) {
        self.init(lon: c.lon, lat: c.lat, zoom: c.zoom, bearing: c.bearing, tilt: c.tilt)
    }

    var core: MosaicCamera {
        MosaicCamera(lon: lon, lat: lat, zoom: zoom, bearing: bearing, tilt: tilt)
    }
}

public enum ReportKind: String, Sendable {
    case tiles, look, view, languages, camera, pins, markers, gpu, map
}

// Degrees; `west` past `east` crosses the date line.
public struct Bounds: Equatable, Sendable {
    public var west: Double
    public var south: Double
    public var east: Double
    public var north: Double

    public init(west: Double, south: Double, east: Double, north: Double) {
        self.west = west
        self.south = south
        self.east = east
        self.north = north
    }
}

// A box covering what is on screen, and whether the whole globe shows; a pole in view reaches ±90 all round.
public struct Region: Equatable, Sendable {
    public var bounds: Bounds
    public var whole: Bool
}

public enum Cause: Sendable {
    case person, app
}

public struct CameraMove: Equatable, Sendable {
    public var camera: Camera
    public var region: Region
    public var cause: Cause
    public var settled: Bool
}

public struct Place: Equatable, Sendable {
    public var lon: Double
    public var lat: Double

    public init(lon: Double, lat: Double) {
        self.lon = lon
        self.lat = lat
    }
}

public struct ScreenPoint: Equatable, Sendable {
    public var x: Double
    public var y: Double
}

public struct Padding: Equatable, Sendable {
    public var top: Double
    public var left: Double
    public var bottom: Double
    public var right: Double

    public init(top: Double = 0, left: Double = 0, bottom: Double = 0, right: Double = 0) {
        self.top = top
        self.left = left
        self.bottom = bottom
        self.right = right
    }
}

// A circle's radius is in metres and its outline width in points; its colours keep their alpha.
public enum MarkerShape: Equatable, Sendable {
    case image(String)
    case model(String)
    case circle(radius: Double, fill: UIColor, outline: UIColor, outlineWidth: Double)
}

public enum MarkerUnit: Sendable {
    case points, metres
}

// `size`: an image's width or a model's widest side in `unit`, or its own size when nil; in metres it lies on the
// ground, in points it faces the screen. `heading` in degrees clockwise from north; `glides`: a new place is reached
// in a one-second glide, otherwise at once.
public struct Marker: Equatable, Sendable {
    public var id: String
    public var lon: Double
    public var lat: Double
    public var shape: MarkerShape
    public var size: Double?
    public var unit: MarkerUnit
    public var heading: Double
    public var glides: Bool
    public var accessibilityLabel: String?

    public init(
        id: String, lon: Double, lat: Double, shape: MarkerShape, size: Double? = nil, unit: MarkerUnit = .points,
        heading: Double = 0, glides: Bool = false, accessibilityLabel: String? = nil
    ) {
        self.id = id
        self.lon = lon
        self.lat = lat
        self.shape = shape
        self.size = size
        self.unit = unit
        self.heading = heading
        self.glides = glides
        self.accessibilityLabel = accessibilityLabel
    }
}

// One source's credit, from the archive: its text and an https link.
public struct Credit: Equatable, Sendable {
    public var text: String
    public var link: String
}
