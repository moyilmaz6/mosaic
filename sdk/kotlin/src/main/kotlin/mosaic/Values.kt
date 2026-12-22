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
    // A second text right under the title; none is drawn without a title.
    val detail: String? = null,
    // Draws the title and the detail in the look's quiet colours.
    val quiet: Boolean = false,
    val importance: Double,
    val accessibilityLabel: String? = null,
    // Drawn this many times its picture's size, about its anchor; a change animates on the feel's pin curve.
    val scale: Double = 1.0,
    // False keeps it out of bubbles and crowding: it is always drawn on its own, with `image`.
    val groups: Boolean = true,
    // Names of smaller images, largest first, for when there are no bubbles and `image` has no room; with none of them free the pin hides.
    val smaller: List<String> = emptyList(),
)

// A cubic Bezier from (0, 0) to (1, 1), or a spring of mass 1 that takes its own time and ignores a duration.
sealed interface Curve {
    data class Bezier(val x1: Double, val y1: Double, val x2: Double, val y2: Double) : Curve

    data class Spring(val stiffness: Double, val damping: Double) : Curve

    companion object {
        // Smoothstep, exactly.
        val smooth: Curve = Bezier(1.0 / 3.0, 0.0, 2.0 / 3.0, 1.0)
    }
}

internal val Curve.numbers: DoubleArray
    get() = when (this) {
        is Curve.Bezier -> doubleArrayOf(0.0, x1, y1, x2, y2)
        is Curve.Spring -> doubleArrayOf(1.0, stiffness, damping, 0.0, 0.0)
    }

// The most tilt at a zoom; between stops it runs straight, and past the ends it holds.
data class TiltStop(val zoom: Double, val degrees: Double)

// Every gesture, inertia, camera-move and transition value, set whole; points, seconds, degrees and zoom levels. 0 turns off what is new.
data class Feel(
    val tapTime: Double = 0.3,
    val tapSlop: Double = 8.0,
    val doubleTapTime: Double = 0.3,
    val doubleTapReach: Double = 24.0,
    val doubleTapZoom: Double = 1.0,
    val doubleTapZoomTime: Double = 0.25,
    val tapTarget: Double = 44.0,
    val panDeceleration: Double = 0.998,
    val flingFrom: Double = 100.0,
    val flingTo: Double = 10.0,
    val flingWindow: Double = 0.05,
    val tiltSlop: Double = 8.0,
    val tiltWait: Double = 0.12,
    val tiltRate: Double = 0.3,
    val turnSlop: Double = 15.0,
    val maxTilt: List<TiltStop> = listOf(TiltStop(4.0, 0.0), TiltStop(10.0, 40.0), TiltStop(16.0, 60.0)),
    val wheelZoomRate: Double = 1.0 / 450.0,
    val trackpadZoomRate: Double = 1.0 / 100.0,
    val flySpeed: Double = 1.2,
    val flyCurvature: Double = kotlin.math.sqrt(2.0),
    val longestMove: Double = 4.0,
    val moveCurve: Curve = Curve.smooth,
    val labelFade: Double = 0.25,
    val bubbleSlide: Double = 0.25,
    val bubbleHysteresis: Double = 0.6,
    val markerGlide: Double = 1.0,
    val markerGrow: Double = 0.0,
    val pinGrow: Double = 0.0,
    val glowFade: Double = 0.25,
    val transitionCurve: Curve = Curve.smooth,
    val pinCurve: Curve = Curve.smooth,
) {
    // In the order the core reads.
    internal val numbers: DoubleArray
        get() = doubleArrayOf(
            tapTime, tapSlop, doubleTapTime, doubleTapReach, doubleTapZoom, doubleTapZoomTime, tapTarget,
            panDeceleration, flingFrom, flingTo, flingWindow, tiltSlop, tiltWait, tiltRate, turnSlop,
            maxTilt.size.toDouble(),
        ) + maxTilt.flatMap { listOf(it.zoom, it.degrees) }.toDoubleArray() +
            doubleArrayOf(wheelZoomRate, trackpadZoomRate, flySpeed, flyCurvature, longestMove) +
            moveCurve.numbers +
            doubleArrayOf(labelFade, bubbleSlide, bubbleHysteresis, markerGlide, markerGrow, pinGrow, glowFade) +
            transitionCurve.numbers +
            pinCurve.numbers
}

// `margin` is drawn, as a shadow or a glow, but takes no room; `size`: its width in points, drawn from however many pixels it holds, null: a screen pixel for each.
class PinImage(
    val image: Bitmap,
    val anchorX: Double,
    val anchorY: Double,
    val margin: Padding = Padding(),
    val size: Double? = null,
)

// `accessibilityLabel` is what assistive technology reads for a bubble, `{count}` replaced by its count; null: the count.
data class Bubble(val image: String, val digits: List<String>, val accessibilityLabel: String? = null)

enum class ReportKind { TILES, LOOK, VIEW, LANGUAGES, CAMERA, PINS, MARKERS, GLOWS, GPU, MAP }

// Degrees; `west` past `east` crosses the date line.
data class Bounds(val west: Double, val south: Double, val east: Double, val north: Double)

// A box covering what is on screen, and whether the whole globe shows; a pole in view reaches ±90 all round.
data class Region(val bounds: Bounds, val whole: Boolean)

enum class Cause { PERSON, APP }

data class CameraMove(val camera: Camera, val region: Region, val cause: Cause, val settled: Boolean)

data class Place(val lon: Double, val lat: Double)

data class ScreenPoint(val x: Double, val y: Double)

data class Padding(val top: Double = 0.0, val left: Double = 0.0, val bottom: Double = 0.0, val right: Double = 0.0)

// A circle's radius is in metres and its outline width in points; its colours are colour ints and keep their alpha.
sealed interface MarkerShape {
    data class Image(val name: String) : MarkerShape

    data class Model(val name: String) : MarkerShape

    data class Circle(val radius: Double, val fill: Int, val outline: Int, val outlineWidth: Double) : MarkerShape
}

enum class MarkerUnit { POINTS, METRES }

// `size`: width of an image or widest side of a model in `unit`, null: its own (metres lie on the ground, points face the screen); `heading` degrees clockwise from north, null: it turns with the camera, so an image in points stays upright; `glides`: a glide of the feel's marker glide to a new place.
data class Marker(
    val id: String,
    val lon: Double,
    val lat: Double,
    val shape: MarkerShape,
    val size: Double? = null,
    val unit: MarkerUnit = MarkerUnit.POINTS,
    val heading: Double? = null,
    val glides: Boolean = false,
    val accessibilityLabel: String? = null,
)

// A small point of light that faces the screen; where glows overlap they are stronger. `colour`: a colour int; `size`: its width in points, times the map's glow scale; `brightness`: 0 to 1, a change fades over the feel's glow fade.
data class Glow(
    val id: String,
    val lon: Double,
    val lat: Double,
    val colour: Int,
    val size: Double,
    val brightness: Double = 1.0,
)

// Times a glow's size at a camera zoom; between stops it runs straight, and past the ends it holds.
data class GlowStop(val zoom: Double, val scale: Double)

// One source's credit, from the archive: its text and an https link.
data class Credit(val text: String, val link: String)
