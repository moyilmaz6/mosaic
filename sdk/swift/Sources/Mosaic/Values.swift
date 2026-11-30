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

    public init(
        id: String, lon: Double, lat: Double, image: String, picture: String? = nil, title: String? = nil,
        importance: Double
    ) {
        self.id = id
        self.lon = lon
        self.lat = lat
        self.image = image
        self.picture = picture
        self.title = title
        self.importance = importance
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

public struct Bubble: Equatable, Sendable {
    public var image: String
    public var digits: [String]

    public init(image: String, digits: [String]) {
        self.image = image
        self.digits = digits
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
    case tiles, look, view, languages, camera, pins, gpu, map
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
