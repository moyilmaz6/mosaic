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
)

class PinImage(val image: Bitmap, val anchorX: Double, val anchorY: Double)

data class Bubble(val image: String, val digits: List<String>)

enum class ReportKind { TILES, LOOK, VIEW, LANGUAGES, CAMERA, PINS, GPU, MAP }
