package mosaic

import android.graphics.Bitmap

data class Camera(val lon: Double, val lat: Double, val zoom: Double, val bearing: Double, val tilt: Double = 0.0)

data class Pin(
    val id: String,
    val lon: Double,
    val lat: Double,
    val image: String,
    val picture: String? = null,
    val title: String? = null,
    val importance: Double,
    val accessibilityLabel: String? = null,
)

class PinImage(val image: Bitmap, val anchorX: Double, val anchorY: Double)

data class Bubble(val image: String, val digits: List<String>)

enum class ReportKind { TILES, LOOK, VIEW, LANGUAGES, CAMERA, PINS, MARKERS, GPU, MAP }

// Degrees; `west` past `east` crosses the date line.
data class Bounds(val west: Double, val south: Double, val east: Double, val north: Double)

// A box covering what is on screen, and whether the whole globe shows; a pole in view reaches ±90 all round.
data class Region(val bounds: Bounds, val whole: Boolean)

enum class Cause { PERSON, APP }

data class CameraMove(val camera: Camera, val region: Region, val cause: Cause, val settled: Boolean)

data class Place(val lon: Double, val lat: Double)

data class ScreenPoint(val x: Double, val y: Double)

data class Padding(val top: Double = 0.0, val left: Double = 0.0, val bottom: Double = 0.0, val right: Double = 0.0)

// Colours are "#rrggbb" or "#rrggbbaa"; a circle's radius is in metres and its outline width in points.
sealed interface MarkerShape {
    data class Image(val name: String) : MarkerShape

    data class Model(val name: String) : MarkerShape

    data class Circle(val radius: Double, val fill: String, val outline: String, val outlineWidth: Double) : MarkerShape
}

enum class MarkerUnit { POINTS, METRES }

// `size`: an image's width or a model's widest side in `unit`, or its own size when null; `heading` in degrees
// clockwise from north; `glides`: a new place is reached in a short glide, otherwise at once.
data class Marker(
    val id: String,
    val lon: Double,
    val lat: Double,
    val shape: MarkerShape,
    val size: Double? = null,
    val unit: MarkerUnit = MarkerUnit.POINTS,
    val heading: Double = 0.0,
    val glides: Boolean = false,
    val accessibilityLabel: String? = null,
)

// One source's credit, from the archive: its text and an https link.
data class Credit(val text: String, val link: String)
