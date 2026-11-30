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
