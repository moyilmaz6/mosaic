package mosaic

import android.content.Context
import android.graphics.Bitmap
import android.graphics.BitmapFactory
import android.net.Uri
import android.os.Handler
import android.os.Looper
import android.util.Log
import android.view.Choreographer
import android.view.MotionEvent
import android.view.Surface
import android.view.SurfaceHolder
import android.view.SurfaceView
import java.io.ByteArrayOutputStream
import kotlin.math.roundToInt
import java.util.concurrent.ExecutorService
import java.util.concurrent.Executors

private const val PIN_TAP = 1
private const val MAP_TAP = 2
private const val CAMERA = 3
private const val REPORT = 4
private const val PICTURE_WANTED = 5
private const val FONT_WANTED = 6
private const val ICON_WANTED = 7
private const val DEVICE_FONT_WANTED = 8
private const val MODEL_WANTED = 9
private const val RETRY_MS = 1000L
private const val REASON_BYTES = 1024

class MapView(context: Context) : SurfaceView(context) {
    companion object {
        // "auto" (Vulkan, else OpenGL ES 3) or "gles"; read when a map view first gets its surface.
        var backend: String = "auto"

        private val pool: ExecutorService = Executors.newFixedThreadPool(4) { task ->
            Thread(task, "mosaic").apply { isDaemon = true }
        }
    }

    var onPinTap: ((String) -> Unit)? = null
    var onMapTap: ((Double, Double) -> Unit)? = null
    var onCameraMove: ((Camera) -> Unit)? = null
    var onPictureWanted: ((String) -> Unit)? = null
    var onReport: ((String) -> Unit)? = null

    // What the device gave: "vulkan" or "gles"; empty until the GPU is ready.
    val backend: String
        get() = device

    private val main = Handler(Looper.getMainLooper())
    private val choreographer = Choreographer.getInstance()
    private val numbers = DoubleArray(5)
    private val tick = Choreographer.FrameCallback { time -> frame(time / 1e9) }
    private var handle = 0L
    private var device = ""
    private var posted = false
    private var source: Source? = null
    private var tilesGeneration = 0
    private var tilesReported = false
    private var lookGeneration = 0
    private var style: String? = null
    private var stored: Camera? = null
    private var imageColumns: ImageColumns? = null

    var tiles: String? = null
        set(url) {
            if (offMain("tiles")) return
            field = url
            tilesGeneration += 1
            tilesReported = false
            openTiles()
            if (handle != 0L) Native.resetTiles(handle)
            request()
        }

    var look: String? = null
        set(url) {
            if (offMain("look")) return
            field = url
            lookGeneration += 1
            if (url != null) loadLook(url, lookGeneration)
        }

    var borderView: String? = null
        set(country) {
            if (offMain("borderView")) return
            field = country
            if (handle != 0L) Native.setBorderView(handle, (country ?: "").encodeToByteArray())
            request()
        }

    var light: Double = 1.0
        set(value) {
            if (offMain("light")) return
            field = value
            if (handle != 0L) Native.setLight(handle, value.toFloat())
            request()
        }

    var camera: Camera
        get() {
            if (handle == 0L || offMain("camera")) return stored ?: Camera(0.0, 0.0, 0.0, 0.0, 0.0)
            val c = Native.camera(handle)
            return Camera(c[0], c[1], c[2], c[3], c[4])
        }
        set(camera) {
            if (offMain("camera")) return
            stored = camera
            if (handle != 0L) Native.setCamera(handle, camera.lon, camera.lat, camera.zoom, camera.bearing, camera.tilt)
            request()
        }

    var images: Map<String, PinImage> = emptyMap()
        set(images) {
            if (offMain("images")) return
            field = images
            columnsOf(images)?.let {
                imageColumns = it
                sendImages()
            }
        }

    var pins: List<Pin> = emptyList()
        set(pins) {
            if (offMain("pins")) return
            field = pins
            sendPins()
        }

    var bubble: Bubble? = null
        set(bubble) {
            if (offMain("bubble")) return
            field = bubble
            sendBubble()
        }

    var pinsFromZoom: Double = 0.0
        set(zoom) {
            if (offMain("pinsFromZoom")) return
            field = zoom
            if (handle != 0L) Native.setPinsFromZoom(handle, zoom)
            request()
        }

    // Language tags, most preferred first; empty shows every label's local name.
    var languages: List<String> = emptyList()
        set(tags) {
            if (offMain("languages")) return
            field = tags
            sendLanguages()
        }

    init {
        holder.addCallback(object : SurfaceHolder.Callback {
            override fun surfaceCreated(holder: SurfaceHolder) {
                if (handle == 0L) return
                Native.setSurface(handle, holder.surface)
                request()
            }

            override fun surfaceChanged(holder: SurfaceHolder, format: Int, width: Int, height: Int) {
                if (handle == 0L) {
                    start(holder.surface, width, height)
                } else {
                    Native.resize(handle, width, height, resources.displayMetrics.density)
                    request()
                }
            }

            override fun surfaceDestroyed(holder: SurfaceHolder) {
                if (handle != 0L) Native.setSurface(handle, null)
            }
        })
    }

    fun flyTo(camera: Camera) {
        if (offMain("flyTo")) return
        if (handle == 0L) {
            stored = camera
        } else {
            Native.flyTo(handle, camera.lon, camera.lat, camera.zoom, camera.bearing, camera.tilt)
        }
        request()
    }

    // Hands over one own picture at once; the map keeps it only while it has room, and asks again when it needs it.
    fun setPicture(name: String, bitmap: Bitmap) {
        if (offMain("setPicture") || handle == 0L) return
        val pixels = pixelsOf(bitmap) ?: return report("picture $name: the image cannot be read")
        Native.setPicture(handle, name.encodeToByteArray(), bitmap.width, bitmap.height, pixels)
        request()
    }

    override fun onTouchEvent(event: MotionEvent): Boolean {
        val view = handle
        if (view == 0L) return true
        val now = event.eventTime / 1000.0
        when (event.actionMasked) {
            MotionEvent.ACTION_DOWN, MotionEvent.ACTION_POINTER_DOWN -> {
                val i = event.actionIndex
                Native.press(view, event.getPointerId(i), event.getX(i).toDouble(), event.getY(i).toDouble(), now)
            }
            MotionEvent.ACTION_MOVE -> {
                for (h in 0 until event.historySize) {
                    val then = event.getHistoricalEventTime(h) / 1000.0
                    for (i in 0 until event.pointerCount) {
                        val x = event.getHistoricalX(i, h).toDouble()
                        val y = event.getHistoricalY(i, h).toDouble()
                        Native.drag(view, event.getPointerId(i), x, y, then)
                    }
                }
                for (i in 0 until event.pointerCount) {
                    Native.drag(view, event.getPointerId(i), event.getX(i).toDouble(), event.getY(i).toDouble(), now)
                }
            }
            MotionEvent.ACTION_UP, MotionEvent.ACTION_POINTER_UP -> {
                val i = event.actionIndex
                Native.release(view, event.getPointerId(i), event.getX(i).toDouble(), event.getY(i).toDouble(), now)
            }
            MotionEvent.ACTION_CANCEL -> {
                for (i in 0 until event.pointerCount) Native.cancel(view, event.getPointerId(i))
            }
        }
        request()
        return true
    }

    override fun onDetachedFromWindow() {
        super.onDetachedFromWindow()
        choreographer.removeFrameCallback(tick)
        posted = false
        if (handle != 0L) {
            stored = camera
            Native.destroy(handle)
            handle = 0L
            device = ""
        }
        tilesGeneration += 1
        source?.close()
        source = null
    }

    private fun start(surface: Surface, width: Int, height: Int) {
        val reason = ByteArray(REASON_BYTES)
        val view = Native.create(surface, width, height, resources.displayMetrics.density, Companion.backend, reason)
        if (view == 0L) {
            report("map: " + reason.decodeToString().trimEnd('\u0000'))
            return
        }
        handle = view
        device = Native.backend(view).decodeToString()
        style?.let { Native.setStyle(view, it.encodeToByteArray()) }
        Native.setBorderView(view, (borderView ?: "").encodeToByteArray())
        Native.setLight(view, light.toFloat())
        stored?.let { Native.setCamera(view, it.lon, it.lat, it.zoom, it.bearing, it.tilt) }
        Native.setPinsFromZoom(view, pinsFromZoom)
        sendLanguages()
        sendImages()
        sendBubble()
        sendPins()
        if (source == null) openTiles()
        request()
    }

    private fun openTiles() {
        source?.close()
        source = null
        val url = tiles ?: return
        source = try {
            openSource(url, context.assets)
        } catch (e: Exception) {
            report("tiles $url: ${e.message ?: e}")
            null
        }
    }

    private fun loadLook(url: String, generation: Int) {
        val folder = if (url.endsWith("/")) url else "$url/"
        val assets = context.assets
        pool.execute {
            val text = try {
                readText(folder + "style.toml", assets)
            } catch (e: Exception) {
                main.post { if (generation == lookGeneration) report("look $url: ${e.message ?: e}") }
                return@execute
            }
            main.post {
                if (generation != lookGeneration) return@post
                style = text
                if (handle != 0L) Native.setStyle(handle, text.encodeToByteArray())
                request()
            }
        }
    }

    private fun fetch(source: Source, offset: Long, len: Long, generation: Int) {
        pool.execute {
            val bytes = try {
                if (len > 0) source.read(offset, len) else ByteArray(0)
            } catch (e: Exception) {
                main.post { failed(offset, len, generation, e) }
                return@execute
            }
            main.post {
                if (generation != tilesGeneration || handle == 0L) return@post
                Native.deliver(handle, offset, len, bytes)
                request()
            }
        }
    }

    private fun failed(offset: Long, len: Long, generation: Int, e: Exception) {
        if (generation != tilesGeneration) return
        if (!tilesReported) {
            tilesReported = true
            report("tiles $tiles bytes $offset+$len: ${e.message ?: e}")
        }
        main.postDelayed({
            if (generation == tilesGeneration && handle != 0L) {
                Native.fail(handle, offset, len)
                request()
            }
        }, RETRY_MS)
    }

    private fun request() {
        if (posted || handle == 0L) return
        posted = true
        choreographer.postFrameCallback(tick)
    }

    private fun frame(now: Double) {
        posted = false
        val view = handle
        if (view == 0L) return
        if (Native.frame(view, now)) request()
        val ranges = Native.requests(view)
        source?.let { source ->
            for (i in 0 until ranges.size / 2) fetch(source, ranges[2 * i], ranges[2 * i + 1], tilesGeneration)
        }
        drain()
    }

    private fun drain() {
        while (handle != 0L) {
            val event = Native.nextEvent(handle, numbers) ?: return
            if (event.isEmpty()) return
            val split = (1 until event.size).firstOrNull { event[it] == 0.toByte() } ?: event.size
            val text = event.decodeToString(1, split)
            val detail = if (split < event.size) event.decodeToString(split + 1, event.size) else ""
            when (event[0].toInt()) {
                PIN_TAP -> onPinTap?.invoke(text)
                MAP_TAP -> onMapTap?.invoke(numbers[0], numbers[1])
                CAMERA -> onCameraMove?.invoke(Camera(numbers[0], numbers[1], numbers[2], numbers[3], numbers[4]))
                REPORT -> report(text)
                PICTURE_WANTED -> onPictureWanted?.invoke(text)
                FONT_WANTED -> answerFont(text)
                ICON_WANTED -> answerIcon(text)
                MODEL_WANTED -> answerModel(text)
                DEVICE_FONT_WANTED -> answerDeviceFont(numbers[0].toInt(), text, detail, numbers[1].toInt(), numbers[2] != 0.0)
            }
        }
    }

    private fun lookFolder(): String? = look?.let { if (it.endsWith("/")) it else "$it/" }

    private fun answerFont(name: String) {
        val view = handle
        val generation = lookGeneration
        val url = lookFolder()?.let { it + "fonts/" + Uri.encode(name) }
        val assets = context.assets
        pool.execute {
            val data = url?.let {
                try {
                    readBuffer(it, assets)
                } catch (e: Exception) {
                    null
                }
            }
            main.post {
                if (handle != view || generation != lookGeneration) return@post
                Native.setFont(view, name.encodeToByteArray(), data)
                request()
            }
        }
    }

    private fun answerIcon(name: String) {
        val view = handle
        val generation = lookGeneration
        val scale = resources.displayMetrics.density.roundToInt().coerceIn(1, 3)
        val url = lookFolder()?.let { it + "icons/" + Uri.encode("$name@${scale}x.png") }
        val assets = context.assets
        pool.execute {
            val bitmap = url?.let {
                try {
                    readBytes(it, assets).let { bytes -> BitmapFactory.decodeByteArray(bytes, 0, bytes.size) }
                } catch (e: Exception) {
                    null
                }
            }
            val pixels = bitmap?.let(::pixelsOf)
            main.post {
                if (handle != view || generation != lookGeneration) return@post
                Native.setIcon(view, name.encodeToByteArray(), bitmap?.width ?: 0, bitmap?.height ?: 0, pixels)
                request()
            }
        }
    }

    private fun answerModel(name: String) {
        val view = handle
        val generation = lookGeneration
        val url = lookFolder()?.let { it + "models/" + Uri.encode(name) }
        val assets = context.assets
        pool.execute {
            val data = url?.let {
                try {
                    readBytes(it, assets)
                } catch (e: Exception) {
                    null
                }
            }
            main.post {
                if (handle != view || generation != lookGeneration) return@post
                Native.setModel(view, name.encodeToByteArray(), data)
                request()
            }
        }
    }

    private fun answerDeviceFont(id: Int, sample: String, detail: String, weight: Int, italic: Boolean) {
        val view = handle
        val generation = lookGeneration
        val script = detail.substringBefore(' ')
        val language = detail.substringAfter(' ', "").ifEmpty { null }
        pool.execute {
            val font = try {
                systemFont(sample, script, language, weight, italic)
            } catch (e: Exception) {
                null
            }
            main.post {
                if (handle != view || generation != lookGeneration) return@post
                Native.setDeviceFont(view, id, font?.buffer, font?.index ?: 0, font?.axisTags ?: IntArray(0), font?.axisValues ?: FloatArray(0))
                request()
            }
        }
    }

    private fun sendLanguages() {
        if (handle == 0L) return
        val (tags, tagEnds) = strings(languages)
        Native.setLanguages(handle, tags, tagEnds)
        request()
    }

    private fun sendImages() {
        val c = imageColumns ?: return
        if (handle == 0L) return
        Native.setImages(handle, c.count, c.names, c.nameEnds, c.sizes, c.anchors, c.pixels)
        request()
    }

    private fun sendPins() {
        if (handle == 0L) return
        val pins = pins
        val (ids, idEnds) = strings(pins.map { it.id })
        val (images, imageEnds) = strings(pins.map { it.image })
        val (pictures, pictureEnds) = strings(pins.map { it.picture ?: "" })
        val (titles, titleEnds) = strings(pins.map { it.title ?: "" })
        val lon = DoubleArray(pins.size) { pins[it].lon }
        val lat = DoubleArray(pins.size) { pins[it].lat }
        val importance = FloatArray(pins.size) { pins[it].importance.toFloat() }
        Native.setPins(handle, pins.size, ids, idEnds, lon, lat, images, imageEnds, pictures, pictureEnds, titles, titleEnds, importance)
        request()
    }

    private fun sendBubble() {
        if (handle == 0L) return
        val bubble = bubble
        val (digits, digitEnds) = strings(bubble?.digits ?: emptyList())
        Native.setBubble(handle, (bubble?.image ?: "").encodeToByteArray(), digits, digitEnds)
        request()
    }

    private fun columnsOf(images: Map<String, PinImage>): ImageColumns? {
        val sizes = IntArray(images.size * 2)
        val anchors = FloatArray(images.size * 2)
        val pixels = ByteArrayOutputStream()
        for ((i, entry) in images.entries.withIndex()) {
            val (name, image) = entry
            val bytes = pixelsOf(image.bitmap) ?: return null.also { report("images: $name cannot be read") }
            pixels.write(bytes)
            sizes[2 * i] = image.bitmap.width
            sizes[2 * i + 1] = image.bitmap.height
            anchors[2 * i] = image.anchorX.toFloat()
            anchors[2 * i + 1] = image.anchorY.toFloat()
        }
        val (names, nameEnds) = strings(images.keys.toList())
        return ImageColumns(images.size, names, nameEnds, sizes, anchors, pixels.toByteArray())
    }

    private fun report(text: String) {
        val handler = onReport
        if (handler == null) Log.w("mosaic", text) else handler(text)
    }

    private fun offMain(call: String): Boolean {
        if (Looper.myLooper() == Looper.getMainLooper()) return false
        main.post { report("$call: called off the main thread, so it did nothing") }
        return true
    }

    private class ImageColumns(
        val count: Int,
        val names: ByteArray,
        val nameEnds: IntArray,
        val sizes: IntArray,
        val anchors: FloatArray,
        val pixels: ByteArray,
    )
}

// RGBA8, sRGB, straight alpha, top row first; getPixels gives straight ARGB in sRGB.
private fun pixelsOf(bitmap: Bitmap): ByteArray? = try {
    val readable = if (bitmap.config == Bitmap.Config.HARDWARE) bitmap.copy(Bitmap.Config.ARGB_8888, false) else bitmap
    val width = readable.width
    val height = readable.height
    if (width == 0 || height == 0) {
        null
    } else {
        val argb = IntArray(width * height)
        readable.getPixels(argb, 0, width, 0, 0, width, height)
        val out = ByteArray(argb.size * 4)
        for ((i, c) in argb.withIndex()) {
            out[4 * i] = (c shr 16).toByte()
            out[4 * i + 1] = (c shr 8).toByte()
            out[4 * i + 2] = c.toByte()
            out[4 * i + 3] = (c ushr 24).toByte()
        }
        out
    }
} catch (e: RuntimeException) {
    null
}

// One UTF-8 byte array and the end offset of each string in it.
private fun strings(list: List<String>): Pair<ByteArray, IntArray> {
    val out = ByteArrayOutputStream()
    val ends = IntArray(list.size)
    for ((i, s) in list.withIndex()) {
        out.write(s.encodeToByteArray())
        ends[i] = out.size()
    }
    return out.toByteArray() to ends
}
