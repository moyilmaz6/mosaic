package mosaic

import android.content.Context
import android.graphics.Bitmap
import android.graphics.Color
import android.graphics.drawable.ColorDrawable
import android.os.Handler
import android.os.Looper
import android.util.AttributeSet
import android.util.Log
import android.view.Choreographer
import android.view.MotionEvent
import android.view.Surface
import android.view.SurfaceHolder
import android.view.SurfaceView
import android.view.accessibility.AccessibilityNodeProvider
import java.io.ByteArrayOutputStream
import java.util.concurrent.Executors
import java.util.concurrent.FutureTask
import kotlin.math.ceil
import kotlin.math.pow

private const val PIN_TAP = 1
private const val MAP_TAP = 2
private const val CAMERA = 3
private const val REPORT = 4
private const val PICTURE_WANTED = 5
private const val LOST = 6
private const val MARKER_TAP = 7
private const val REASON_BYTES = 1024
private const val LOSS_WINDOW = 60.0
private const val MOST_LOSSES = 3

private val creator = Executors.newSingleThreadExecutor { Thread(it, "mosaic-create").apply { isDaemon = true } }

class MapView @JvmOverloads constructor(context: Context, attrs: AttributeSet? = null) : SurfaceView(context, attrs) {
    var onPinTap: ((String) -> Unit)? = null
    var onMarkerTap: ((String) -> Unit)? = null
    var onMapTap: ((Double, Double) -> Unit)? = null
    var onCameraMove: ((CameraMove) -> Unit)? = null
    var onPictureWanted: ((String) -> Unit)? = null
    var onCredits: ((List<Credit>) -> Unit)? = null

    // The archive's credits, one per source its bake used; empty until it arrives.
    var credits: List<Credit> = emptyList()
        private set
    var onReport: ((ReportKind, String) -> Unit)? = null

    // What the device gave: "vulkan" or "gles"; empty until the GPU is ready.
    val backend: String
        get() = device

    private val main = Handler(Looper.getMainLooper())
    private val choreographer = Choreographer.getInstance()
    private val numbers = DoubleArray(10)
    private val onFrame = Choreographer.FrameCallback { time -> tick(time / 1e9) }
    private val wake = Runnable { request() }
    private val flying = HashMap<Long, Loading>()
    private val access = Access(this, ::activate)
    private var handle = 0L
    private var creating: FutureTask<Long>? = null
    private var device = ""
    private var posted = false
    private var shown = false
    private var blank = false
    private var failedSize: Pair<Int, Int>? = null
    private var destroyed = false
    private var stored: Camera? = null
    private var imageColumns: ImageColumns? = null
    private var imagePixels: Map<String, ImagePixels> = emptyMap()
    private val losses = ArrayList<Double>()
    private var resting = false
    private var rebuilding = false
    private val rebuild = Runnable {
        rebuilding = false
        resting = false
        restart()
    }

    var tiles: String? = null
        set(url) {
            if (offMain("tiles")) return
            field = url
            if (resting) tryAgain() else if (handle != 0L) Native.setTiles(handle, url?.encodeToByteArray())
            request()
        }

    var look: String? = null
        set(url) {
            if (offMain("look")) return
            field = url
            if (resting) tryAgain() else if (handle != 0L) Native.setLook(handle, url?.encodeToByteArray())
            request()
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

    private var ownGround: Int? = null

    // A colour int, shown until the look has loaded, then where no tile has come yet; until set, black and then the look's globe.
    var ground: Int
        get() = ownGround ?: Color.BLACK
        set(colour) {
            if (offMain("ground")) return
            ownGround = colour
            (background as? ColorDrawable)?.color = colour
            if (handle != 0L) Native.setGround(handle, rgba(colour).toUInt().toInt())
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

    var markers: List<Marker> = emptyList()
        set(markers) {
            if (offMain("markers")) return
            field = markers
            sendMarkers()
        }

    // Drawn over the ground, under labels, pins and markers.
    var glows: List<Glow> = emptyList()
        set(glows) {
            if (offMain("glows")) return
            field = glows
            sendGlows()
        }

    // Times every glow's size by the camera's zoom; empty: 1.
    var glowScale: List<GlowStop> = emptyList()
        set(stops) {
            if (offMain("glowScale")) return
            field = stops
            sendGlowScale()
        }

    // Binary glTF files by name, for model markers.
    var models: Map<String, ByteArray> = emptyMap()
        set(models) {
            if (offMain("models")) return
            field = models
            sendModels()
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

    // The zoom at placed models (trees) from which they cast shadows, 0 to 24; null takes the look's.
    var placedShadowsFrom: Double? = null
        set(zoom) {
            if (offMain("placedShadowsFrom")) return
            field = zoom
            if (handle != 0L) Native.setPlacedShadowsFrom(handle, zoom != null, zoom ?: 0.0)
            request()
        }

    // The most triangles a frame draws of the tiles' raised layers, nearest first.
    var raisedTriangleLimit: Int = 2_000_000
        set(limit) {
            if (offMain("raisedTriangleLimit")) return
            field = limit
            if (handle != 0L) Native.setRaisedTriangleLimit(handle, limit)
            request()
        }

    var interactive: Boolean = true
        set(on) {
            if (offMain("interactive")) return
            field = on
            if (handle != 0L) Native.setInteractive(handle, on)
        }

    var rotates: Boolean = true
        set(on) {
            if (offMain("rotates")) return
            field = on
            if (handle != 0L) Native.setRotates(handle, on)
        }

    var tilts: Boolean = true
        set(on) {
            if (offMain("tilts")) return
            field = on
            if (handle != 0L) Native.setTilts(handle, on)
        }

    var minZoom: Double = 0.0
        set(zoom) {
            if (offMain("minZoom")) return
            field = zoom
            sendLimits()
        }

    var maxZoom: Double = 22.0
        set(zoom) {
            if (offMain("maxZoom")) return
            field = zoom
            sendLimits()
        }

    var cameraBounds: Bounds? = null
        set(bounds) {
            if (offMain("cameraBounds")) return
            field = bounds
            sendLimits()
        }

    // Every gesture, inertia, camera-move and transition value, set whole; one that is not valid is reported and the one before kept.
    var feel: Feel = Feel()
        set(feel) {
            if (offMain("feel")) return
            field = feel
            sendFeel()
        }

    // Language tags, most preferred first; empty shows every label's local name.
    var languages: List<String> = emptyList()
        set(tags) {
            if (offMain("languages")) return
            field = tags
            sendLanguages()
        }

    private val surfaceCallback = object : SurfaceHolder.Callback {
        override fun surfaceCreated(holder: SurfaceHolder) {
            if (handle == 0L) return
            Native.setSurface(handle, holder.surface)
            request()
        }

        override fun surfaceChanged(holder: SurfaceHolder, format: Int, width: Int, height: Int) {
            if (handle == 0L) {
                start(holder.surface)
            } else {
                Native.resize(handle, width, height, resources.displayMetrics.density)
                request()
            }
        }

        override fun surfaceDestroyed(holder: SurfaceHolder) {
            dropCreation()
            if (handle != 0L) Native.setSurface(handle, null)
        }
    }

    init {
        holder.addCallback(surfaceCallback)
    }

    // `duration` in seconds, at most the feel's longest move; 0 moves at once; null takes a time from the distance. `curve` for this move, null: the feel's move curve.
    fun flyTo(camera: Camera, duration: Double? = null, curve: Curve? = null) {
        if (offMain("flyTo")) return
        if (handle == 0L) {
            stored = camera
        } else {
            Native.flyTo(handle, camera.lon, camera.lat, camera.zoom, camera.bearing, camera.tilt, duration != null, duration ?: 0.0, curve?.numbers)
        }
        request()
    }

    // In points (dp) from the top left, with the camera the map draws with; null off the globe or before the view has a size.
    fun placeAt(x: Double, y: Double): Place? {
        if (offMain("placeAt")) return null
        val at = Native.placeAt(handle, sight(), x, y) ?: return null
        return Place(at[0], at[1])
    }

    // In points (dp) from the top left; null out of sight or before the view has a size.
    fun pointOf(lon: Double, lat: Double): ScreenPoint? {
        if (offMain("pointOf")) return null
        val at = Native.pointOf(handle, sight(), lon, lat) ?: return null
        return ScreenPoint(at[0], at[1])
    }

    // The camera that shows the box inside the view less `padding`, at the current bearing and tilt unless given.
    fun cameraFor(bounds: Bounds, padding: Padding = Padding(), bearing: Double? = null, tilt: Double? = null): Camera? =
        cameraFor(DoubleArray(0), doubleArrayOf(bounds.west, bounds.south, bounds.east, bounds.north), padding, bearing, tilt)

    // The camera that shows the places inside the view less `padding`, at the current bearing and tilt unless given.
    fun cameraFor(places: List<Place>, padding: Padding = Padding(), bearing: Double? = null, tilt: Double? = null): Camera? =
        cameraFor(DoubleArray(places.size * 2) { if (it % 2 == 0) places[it / 2].lon else places[it / 2].lat }, null, padding, bearing, tilt)

    // Hands over one own picture at once; the map keeps it only while it has room, and asks again when it needs it.
    fun setPicture(name: String, image: Bitmap) {
        if (offMain("setPicture") || handle == 0L) return
        val pixels = pixelsOf(image) ?: return report(ReportKind.PINS, "picture $name: the image cannot be read")
        Native.setPicture(handle, name.encodeToByteArray(), image.width, image.height, pixels)
        request()
    }

    // Aborts every fetch, stops every timer and listener and frees the map; the view stays blank from then on.
    fun destroy() {
        if (offMain("destroy")) return
        if (handle != 0L) stored = camera
        free()
        main.removeCallbacks(rebuild)
        holder.removeCallback(surfaceCallback)
        destroyed = true
    }

    // What assistive technology reads for the map as a whole.
    var accessibilityLabel: String?
        get() = contentDescription?.toString()
        set(label) {
            contentDescription = label
        }

    override fun getAccessibilityNodeProvider(): AccessibilityNodeProvider = access

    override fun onTouchEvent(event: MotionEvent): Boolean {
        val view = handle
        if (view == 0L) return true
        val now = event.eventTime / 1000.0
        when (event.actionMasked) {
            MotionEvent.ACTION_DOWN, MotionEvent.ACTION_POINTER_DOWN -> {
                // Keeps a sheet or a scrolling page around the map from taking its drags.
                if (interactive) parent?.requestDisallowInterceptTouchEvent(true)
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

    override fun onAttachedToWindow() {
        super.onAttachedToWindow()
        if (destroyed) report(ReportKind.MAP, "map: destroy() was called, so it stays blank") else tryAgain()
    }

    override fun onDetachedFromWindow() {
        super.onDetachedFromWindow()
        pause()
    }

    override fun onVisibilityAggregated(isVisible: Boolean) {
        super.onVisibilityAggregated(isVisible)
        if (isVisible && isAttachedToWindow) {
            shown = true
            request()
        } else {
            pause()
        }
    }

    private fun start(surface: Surface) {
        if (destroyed || blank || resting || creating != null) return
        Native.missing?.let {
            blank = true
            return report(ReportKind.MAP, "map: the native library cannot be loaded: $it")
        }
        val frame = holder.surfaceFrame
        val size = frame.width() to frame.height()
        if (size == failedSize) return
        val reason = ByteArray(REASON_BYTES)
        val density = resources.displayMetrics.density
        val task = FutureTask { Native.create(surface, size.first, size.second, density, reason) }
        creating = task
        // A surface is black until its first frame.
        background = ColorDrawable(ground)
        creator.execute {
            task.run()
            main.post { created(task, size, reason) }
        }
    }

    private fun created(task: FutureTask<Long>, size: Pair<Int, Int>, reason: ByteArray) {
        if (creating !== task) return
        creating = null
        val view = task.get()
        val frame = holder.surfaceFrame
        if (view == 0L) {
            failedSize = size
            report(ReportKind.GPU, "map: " + reason.decodeToString().trimEnd('\u0000'))
            if ((frame.width() to frame.height()) != size) holder.surface.takeIf { it.isValid }?.let(::start)
            return
        }
        failedSize = null
        handle = view
        if (frame.width() > 0 && frame.height() > 0) {
            Native.resize(view, frame.width(), frame.height(), resources.displayMetrics.density)
        }
        device = Native.backend(view).decodeToString()
        Native.setTiles(view, tiles?.encodeToByteArray())
        Native.setLook(view, look?.encodeToByteArray())
        Native.setBorderView(view, (borderView ?: "").encodeToByteArray())
        Native.setLight(view, light.toFloat())
        ownGround?.let { Native.setGround(view, rgba(it).toUInt().toInt()) }
        Native.setInteractive(view, interactive)
        Native.setRotates(view, rotates)
        Native.setTilts(view, tilts)
        sendFeel()
        sendLimits()
        stored?.let { Native.setCamera(view, it.lon, it.lat, it.zoom, it.bearing, it.tilt) }
        Native.setPinsFromZoom(view, pinsFromZoom)
        Native.setPlacedShadowsFrom(view, placedShadowsFrom != null, placedShadowsFrom ?: 0.0)
        Native.setRaisedTriangleLimit(view, raisedTriangleLimit)
        sendLanguages()
        sendImages()
        sendBubble()
        sendPins()
        sendModels()
        sendMarkers()
        sendGlowScale()
        sendGlows()
        request()
    }

    private fun restart() {
        stored = camera
        free()
        holder.surface.takeIf { it.isValid }?.let(::start)
    }

    private fun lost() {
        stored = camera
        free()
        val now = System.nanoTime() / 1e9
        losses.removeAll { now - it >= LOSS_WINDOW }
        losses += now
        resting = true
        if (losses.size >= MOST_LOSSES) {
            return report(
                ReportKind.GPU,
                "gpu: the device was lost ${losses.size} times within a minute, so the map stops until tiles or look is set again or the view comes back to the window",
            )
        }
        rebuilding = true
        main.postDelayed(rebuild, (1000 * 2.0.pow(losses.size - 1)).toLong())
    }

    private fun tryAgain() {
        if (!resting || rebuilding || destroyed) return
        losses.clear()
        resting = false
        restart()
    }

    private fun sight(): DoubleArray? {
        if (handle != 0L || width == 0 || height == 0) return null
        val c = stored ?: Camera(0.0, 0.0, 0.0, 0.0)
        val b = cameraBounds
        return doubleArrayOf(
            c.lon, c.lat, c.zoom, c.bearing, c.tilt, minZoom, maxZoom,
            b?.west ?: Double.NaN, b?.south ?: 0.0, b?.east ?: 0.0, b?.north ?: 0.0,
            width.toDouble(), height.toDouble(), resources.displayMetrics.density.toDouble(),
        ) + feel.numbers
    }

    private fun free() {
        dropCreation()
        for (loading in flying.values) loading.cancel()
        flying.clear()
        access.update(emptyList())
        choreographer.removeFrameCallback(onFrame)
        posted = false
        main.removeCallbacks(wake)
        if (handle != 0L) {
            Native.destroy(handle)
            handle = 0L
            device = ""
        }
    }

    private fun dropCreation() {
        val task = creating ?: return
        creating = null
        task.get().takeIf { it != 0L }?.let(Native::destroy)
    }

    private fun pause() {
        shown = false
        choreographer.removeFrameCallback(onFrame)
        posted = false
        main.removeCallbacks(wake)
    }

    private fun request() {
        if (posted || !shown || handle == 0L) return
        posted = true
        choreographer.postFrameCallback(onFrame)
    }

    private fun tick(now: Double) {
        posted = false
        val view = handle
        if (view == 0L) return
        if (Native.frame(view, now)) request()
        val app = context.applicationContext
        for (fetch in fetchesOf(Native.fetches(view))) {
            flying[fetch.id] = Loading(fetch, app, ::answered).also(Loading::start)
        }
        for (id in Native.cancels(view)) flying.remove(id)?.cancel()
        for (ask in deviceFontAsksOf(Native.deviceFontAsks(view))) answerDeviceFont(ask)
        Native.credits(view)?.let {
            credits = creditsOf(it)
            onCredits?.invoke(credits)
        }
        Native.accessibles(view)?.let { access.update(accessiblesOf(it)) }
        drain()
        main.removeCallbacks(wake)
        if (handle == 0L) return
        val at = Native.wakeAt(handle)
        if (!at.isNaN()) main.postDelayed(wake, ceil((at - System.nanoTime() / 1e9) * 1000).toLong().coerceAtLeast(0))
    }

    private fun answered(loading: Loading, answer: Answer) {
        val id = loading.fetch.id
        if (flying[id] !== loading) return
        flying.remove(id)
        when (answer) {
            is Answer.Bytes -> Native.deliver(handle, id, answer.bytes, answer.tag?.encodeToByteArray())
            is Answer.Failed -> Native.fail(handle, id, answer.retry, answer.why.encodeToByteArray())
            is Answer.Missing -> Native.missing(handle, id, answer.why.encodeToByteArray())
            Answer.Whole -> Native.whole(handle, id)
        }
        request()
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
                CAMERA -> {
                    background = null
                    val flags = numbers[9].toInt()
                    val region = Region(Bounds(numbers[5], numbers[6], numbers[7], numbers[8]), flags and 1 != 0)
                    val camera = Camera(numbers[0], numbers[1], numbers[2], numbers[3], numbers[4])
                    onCameraMove?.invoke(CameraMove(camera, region, if (flags and 2 != 0) Cause.APP else Cause.PERSON, flags and 4 != 0))
                }
                REPORT -> report(ReportKind.entries.firstOrNull { it.name.equals(detail, ignoreCase = true) } ?: ReportKind.MAP, text)
                PICTURE_WANTED -> onPictureWanted?.invoke(text)
                MARKER_TAP -> onMarkerTap?.invoke(text)
                LOST -> lost()
            }
        }
    }

    private fun answerDeviceFont(ask: DeviceFontAsk) {
        pool.execute {
            val font = try {
                systemFont(ask.sample, ask.script, ask.language, ask.weight, ask.italic)
            } catch (e: Exception) {
                null
            }
            main.post {
                if (handle == 0L) return@post
                Native.setDeviceFont(handle, ask.id, font?.buffer, font?.index ?: 0, font?.axisTags ?: IntArray(0), font?.axisValues ?: FloatArray(0))
                request()
            }
        }
    }

    private fun sendFeel() {
        if (handle == 0L) return
        Native.setFeel(handle, feel.numbers)
        request()
    }

    private fun sendLimits() {
        if (handle == 0L) return
        val b = cameraBounds
        Native.setLimits(handle, minZoom, maxZoom, b?.let { doubleArrayOf(it.west, it.south, it.east, it.north) })
        request()
    }

    private fun cameraFor(places: DoubleArray, bounds: DoubleArray?, padding: Padding, bearing: Double?, tilt: Double?): Camera? {
        if (offMain("cameraFor")) return null
        val pad = doubleArrayOf(padding.top, padding.left, padding.bottom, padding.right)
        val c = Native.cameraFor(handle, sight(), places, bounds, pad, bearing ?: Double.NaN, tilt ?: Double.NaN) ?: return null
        return Camera(c[0], c[1], c[2], c[3], c[4])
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
        Native.setImages(handle, c.count, c.names, c.nameEnds, c.sizes, c.anchors, c.margins, c.widths, c.pixels)
        request()
    }

    private fun sendPins() {
        if (handle == 0L) return
        val pins = pins
        val (ids, idEnds) = strings(pins.map { it.id })
        val (images, imageEnds) = strings(pins.map { it.image })
        val (pictures, pictureEnds) = strings(pins.map { it.picture ?: "" })
        val (titles, titleEnds) = strings(pins.map { it.title ?: "" })
        val (details, detailEnds) = strings(pins.map { it.detail ?: "" })
        val (labels, labelEnds) = strings(pins.map { it.accessibilityLabel ?: "" })
        val (smaller, smallerEnds) = strings(pins.flatMap { it.smaller })
        val lon = DoubleArray(pins.size) { pins[it].lon }
        val lat = DoubleArray(pins.size) { pins[it].lat }
        val importance = FloatArray(pins.size) { pins[it].importance.toFloat() }
        val scales = FloatArray(pins.size) { pins[it].scale.toFloat() }
        val flags = ByteArray(pins.size) { ((if (pins[it].groups) 1 else 0) or (if (pins[it].quiet) 2 else 0)).toByte() }
        val smallerCounts = IntArray(pins.size) { pins[it].smaller.size }
        Native.setPins(
            handle, pins.size, ids, idEnds, lon, lat, images, imageEnds, pictures, pictureEnds, titles, titleEnds,
            details, detailEnds, importance, scales, flags, labels, labelEnds, smaller, smallerEnds, smallerCounts,
        )
        request()
    }

    private fun activate(a: Accessible) {
        when (a.kind) {
            0 -> onPinTap?.invoke(a.id)
            2 -> onMarkerTap?.invoke(a.id)
            else -> if (handle != 0L) {
                Native.openBubble(handle, a.lon, a.lat, a.zoom)
                request()
            }
        }
    }

    private fun sendMarkers() {
        if (handle == 0L) return
        val markers = markers
        val numbers = DoubleArray(markers.size * MARKER_NUMBERS)
        for ((i, m) in markers.withIndex()) {
            val s = m.shape
            val kind = when (s) {
                is MarkerShape.Image -> 0
                is MarkerShape.Model -> 1
                is MarkerShape.Circle -> 2
            }
            val circle = s as? MarkerShape.Circle
            val flags = kind or (if (m.unit == MarkerUnit.METRES) 4 else 0) or (if (m.glides) 8 else 0)
            doubleArrayOf(
                m.lon, m.lat, m.size ?: Double.NaN, m.heading ?: Double.NaN, circle?.radius ?: 0.0, circle?.outlineWidth ?: 0.0,
                rgba(circle?.fill ?: 0), rgba(circle?.outline ?: 0), flags.toDouble(),
            ).copyInto(numbers, i * MARKER_NUMBERS)
        }
        val (ids, idEnds) = strings(markers.map { it.id })
        val (names, nameEnds) = strings(markers.map { (it.shape as? MarkerShape.Image)?.name ?: (it.shape as? MarkerShape.Model)?.name ?: "" })
        val (labels, labelEnds) = strings(markers.map { it.accessibilityLabel ?: "" })
        Native.setMarkers(handle, ids, idEnds, names, nameEnds, labels, labelEnds, numbers)
        request()
    }

    private fun sendGlows() {
        if (handle == 0L) return
        val glows = glows
        val numbers = DoubleArray(glows.size * GLOW_NUMBERS)
        for ((i, g) in glows.withIndex()) {
            val at = i * GLOW_NUMBERS
            numbers[at] = g.lon
            numbers[at + 1] = g.lat
            numbers[at + 2] = g.size
            numbers[at + 3] = g.brightness
            numbers[at + 4] = rgba(g.colour)
        }
        val (ids, idEnds) = strings(glows.map { it.id })
        Native.setGlows(handle, ids, idEnds, numbers)
        request()
    }

    private fun sendGlowScale() {
        if (handle == 0L) return
        Native.setGlowScale(handle, glowScale.flatMap { listOf(it.zoom, it.scale) }.toDoubleArray())
        request()
    }

    private fun sendModels() {
        if (handle == 0L) return
        val bytes = ByteArrayOutputStream()
        val ends = IntArray(models.size)
        for ((i, file) in models.values.withIndex()) {
            bytes.write(file)
            ends[i] = bytes.size()
        }
        val (names, nameEnds) = strings(models.keys.toList())
        Native.setMarkerModels(handle, names, nameEnds, bytes.toByteArray(), ends)
        request()
    }

    private fun sendBubble() {
        if (handle == 0L) return
        val bubble = bubble
        val (digits, digitEnds) = strings(bubble?.digits ?: emptyList())
        Native.setBubble(handle, (bubble?.image ?: "").encodeToByteArray(), digits, digitEnds, (bubble?.accessibilityLabel ?: "").encodeToByteArray())
        request()
    }

    private fun columnsOf(images: Map<String, PinImage>): ImageColumns? {
        val sizes = IntArray(images.size * 2)
        val anchors = FloatArray(images.size * 2)
        val margins = FloatArray(images.size * 4)
        val widths = FloatArray(images.size)
        val pixels = ByteArrayOutputStream()
        val next = HashMap<String, ImagePixels>()
        for ((i, entry) in images.entries.withIndex()) {
            val (name, image) = entry
            val held = imagePixels[name]?.takeIf { it.source === image.image && it.generation == image.image.generationId }
                ?: pixelsOf(image.image)?.let { ImagePixels(image.image, image.image.generationId, it) }
                ?: return null.also { report(ReportKind.PINS, "images: $name cannot be read") }
            next[name] = held
            pixels.write(held.bytes)
            sizes[2 * i] = image.image.width
            sizes[2 * i + 1] = image.image.height
            anchors[2 * i] = image.anchorX.toFloat()
            anchors[2 * i + 1] = image.anchorY.toFloat()
            val m = image.margin
            floatArrayOf(m.top.toFloat(), m.left.toFloat(), m.bottom.toFloat(), m.right.toFloat()).copyInto(margins, 4 * i)
            widths[i] = image.size?.toFloat() ?: Float.NaN
        }
        imagePixels = next
        val (names, nameEnds) = strings(images.keys.toList())
        return ImageColumns(images.size, names, nameEnds, sizes, anchors, margins, widths, pixels.toByteArray())
    }

    private fun report(kind: ReportKind, text: String) {
        val handler = onReport
        if (handler == null) Log.w("mosaic", text) else handler(kind, text)
    }

    private fun offMain(call: String): Boolean {
        if (Looper.myLooper() == Looper.getMainLooper()) return false
        main.post { report(ReportKind.MAP, "$call: called off the main thread, so it did nothing") }
        return true
    }

    private class ImagePixels(val source: Bitmap, val generation: Int, val bytes: ByteArray)

    private class ImageColumns(
        val count: Int,
        val names: ByteArray,
        val nameEnds: IntArray,
        val sizes: IntArray,
        val anchors: FloatArray,
        val margins: FloatArray,
        val widths: FloatArray,
        val pixels: ByteArray,
    )
}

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

private const val MARKER_NUMBERS = 9
private const val GLOW_NUMBERS = 5

private fun rgba(colour: Int): Double = ((colour shl 8) or (colour ushr 24)).toUInt().toDouble()

private fun strings(list: List<String>): Pair<ByteArray, IntArray> {
    val out = ByteArrayOutputStream()
    val ends = IntArray(list.size)
    for ((i, s) in list.withIndex()) {
        out.write(s.encodeToByteArray())
        ends[i] = out.size()
    }
    return out.toByteArray() to ends
}
