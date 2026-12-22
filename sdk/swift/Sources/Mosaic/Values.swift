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
    // A second text right under the title; none is drawn without a title.
    public var detail: String?
    // Draws the title and the detail in the look's quiet colours.
    public var quiet: Bool
    public var importance: Double
    public var accessibilityLabel: String?
    // Drawn this many times its picture's size, about its anchor; a change animates on the feel's pin curve.
    public var scale: Double
    // False keeps it out of bubbles and crowding: it is always drawn on its own, with `image`.
    public var groups: Bool
    // Names of smaller images, largest first, for when there are no bubbles and `image` has no room; with none of them free the pin hides.
    public var smaller: [String]

    public init(
        id: String, lon: Double, lat: Double, image: String, picture: String? = nil, title: String? = nil,
        detail: String? = nil, quiet: Bool = false, importance: Double, accessibilityLabel: String? = nil,
        scale: Double = 1, groups: Bool = true, smaller: [String] = []
    ) {
        self.id = id
        self.lon = lon
        self.lat = lat
        self.image = image
        self.picture = picture
        self.title = title
        self.detail = detail
        self.quiet = quiet
        self.importance = importance
        self.accessibilityLabel = accessibilityLabel
        self.scale = scale
        self.groups = groups
        self.smaller = smaller
    }
}

// A cubic Bezier from (0, 0) to (1, 1), or a spring of mass 1 that takes its own time and ignores a duration.
public enum Curve: Equatable, Sendable {
    case bezier(x1: Double, y1: Double, x2: Double, y2: Double)
    case spring(stiffness: Double, damping: Double)

    // Smoothstep, exactly.
    public static let smooth = Curve.bezier(x1: 1.0 / 3.0, y1: 0, x2: 2.0 / 3.0, y2: 1)

    var numbers: [Double] {
        switch self {
        case let .bezier(x1, y1, x2, y2): [0, x1, y1, x2, y2]
        case let .spring(stiffness, damping): [1, stiffness, damping, 0, 0]
        }
    }
}

// The most tilt at a zoom; between stops it runs straight, and past the ends it holds.
public struct TiltStop: Equatable, Sendable {
    public var zoom: Double
    public var degrees: Double

    public init(zoom: Double, degrees: Double) {
        self.zoom = zoom
        self.degrees = degrees
    }
}

// Every gesture, inertia, camera-move and transition value, set whole; points, seconds, degrees and zoom levels. 0 turns off what is new.
public struct Feel: Equatable, Sendable {
    public var tapTime: Double = 0.3
    public var tapSlop: Double = 8
    public var doubleTapTime: Double = 0.3
    public var doubleTapReach: Double = 24
    public var doubleTapZoom: Double = 1
    public var doubleTapZoomTime: Double = 0.25
    public var tapTarget: Double = 44
    public var panDeceleration: Double = 0.998
    public var flingFrom: Double = 100
    public var flingTo: Double = 10
    public var flingWindow: Double = 0.05
    public var tiltSlop: Double = 8
    public var tiltWait: Double = 0.12
    public var tiltRate: Double = 0.3
    public var turnSlop: Double = 15
    public var maxTilt: [TiltStop] = [
        TiltStop(zoom: 4, degrees: 0), TiltStop(zoom: 10, degrees: 40), TiltStop(zoom: 16, degrees: 60),
    ]
    public var wheelZoomRate: Double = 1.0 / 450.0
    public var trackpadZoomRate: Double = 1.0 / 100.0
    public var flySpeed: Double = 1.2
    public var flyCurvature: Double = 2.0.squareRoot()
    public var longestMove: Double = 4
    public var moveCurve: Curve = .smooth
    public var labelFade: Double = 0.25
    public var bubbleSlide: Double = 0.25
    public var bubbleHysteresis: Double = 0.6
    public var markerGlide: Double = 1
    public var markerGrow: Double = 0
    public var pinGrow: Double = 0
    public var glowFade: Double = 0.25
    public var transitionCurve: Curve = .smooth
    public var pinCurve: Curve = .smooth

    public init() {}

    // In the order the core reads.
    var numbers: [Double] {
        var out = [
            tapTime, tapSlop, doubleTapTime, doubleTapReach, doubleTapZoom, doubleTapZoomTime, tapTarget,
            panDeceleration, flingFrom, flingTo, flingWindow, tiltSlop, tiltWait, tiltRate, turnSlop,
            Double(maxTilt.count),
        ]
        out += maxTilt.flatMap { [$0.zoom, $0.degrees] }
        out += [wheelZoomRate, trackpadZoomRate, flySpeed, flyCurvature, longestMove]
        out += moveCurve.numbers
        out += [labelFade, bubbleSlide, bubbleHysteresis, markerGlide, markerGrow, pinGrow, glowFade]
        out += transitionCurve.numbers
        out += pinCurve.numbers
        return out
    }
}

public struct PinImage {
    public var image: UIImage
    public var anchorX: Double
    public var anchorY: Double
    // Drawn, as a shadow or a glow, but takes no room.
    public var margin: Padding
    // Its width in points, drawn from however many pixels it holds; nil: a screen pixel for each.
    public var size: Double?

    public init(image: UIImage, anchorX: Double, anchorY: Double, margin: Padding = Padding(), size: Double? = nil) {
        self.image = image
        self.anchorX = anchorX
        self.anchorY = anchorY
        self.margin = margin
        self.size = size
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
    case tiles, look, view, languages, camera, pins, markers, glows, gpu, map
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

// `size`: width of an image or widest side of a model in `unit`, nil: its own (metres lie on the ground, points face the screen); `heading` degrees clockwise from north, nil: it turns with the camera, so an image in points stays upright; `glides`: a glide of the feel's marker glide to a new place.
public struct Marker: Equatable, Sendable {
    public var id: String
    public var lon: Double
    public var lat: Double
    public var shape: MarkerShape
    public var size: Double?
    public var unit: MarkerUnit
    public var heading: Double?
    public var glides: Bool
    public var accessibilityLabel: String?

    public init(
        id: String, lon: Double, lat: Double, shape: MarkerShape, size: Double? = nil, unit: MarkerUnit = .points,
        heading: Double? = nil, glides: Bool = false, accessibilityLabel: String? = nil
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

// A small point of light that faces the screen; where glows overlap they are stronger. `size`: its width in points, times the map's glow scale; `brightness`: 0 to 1, a change fades over the feel's glow fade.
public struct Glow: Equatable, Sendable {
    public var id: String
    public var lon: Double
    public var lat: Double
    public var colour: UIColor
    public var size: Double
    public var brightness: Double

    public init(id: String, lon: Double, lat: Double, colour: UIColor, size: Double, brightness: Double = 1) {
        self.id = id
        self.lon = lon
        self.lat = lat
        self.colour = colour
        self.size = size
        self.brightness = brightness
    }
}

// Times a glow's size at a camera zoom; between stops it runs straight, and past the ends it holds.
public struct GlowStop: Equatable, Sendable {
    public var zoom: Double
    public var scale: Double

    public init(zoom: Double, scale: Double) {
        self.zoom = zoom
        self.scale = scale
    }
}

// One source's credit, from the archive: its text and an https link.
public struct Credit: Equatable, Sendable {
    public var text: String
    public var link: String
}
