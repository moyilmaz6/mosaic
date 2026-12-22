package mosaic.demo

import android.Manifest
import android.app.Activity
import android.content.pm.PackageManager
import android.graphics.Bitmap
import android.graphics.BitmapFactory
import android.graphics.Color
import android.os.Build
import android.os.Bundle
import android.os.Handler
import android.os.LocaleList
import android.os.Looper
import android.util.Log
import android.view.Gravity
import android.view.ViewGroup.LayoutParams.MATCH_PARENT
import android.view.ViewGroup.LayoutParams.WRAP_CONTENT
import android.view.WindowInsets
import android.widget.Button
import android.widget.FrameLayout
import android.widget.LinearLayout
import android.widget.TextView
import java.io.IOException
import java.util.Locale
import java.util.concurrent.Executors
import kotlin.math.PI
import kotlin.math.cos
import kotlin.math.pow
import kotlin.math.roundToInt
import kotlin.math.sin
import mosaic.Bubble
import mosaic.Camera
import mosaic.Glow
import mosaic.MapView
import mosaic.Pin
import mosaic.PinImage
import org.json.JSONObject

private const val WORLD = "file:///android_asset/world.pmtiles"
private const val ROME = "file:///android_asset/rome.pmtiles"
private const val LOOK = "file:///android_asset/look/"
private val WORLD_CAMERA = Camera(12.5, 42.0, 1.5, 0.0)
private val ROME_CAMERA = Camera(12.4964, 41.9028, 13.0, 0.0)
private const val SLOW_MS = 2000L

// Intent extras: `glows` (how many to scatter around the camera), `tiles` (an archive URL), `camera` ("lon,lat,zoom,bearing[,tilt]"), `languages` ("tag,tag", else the device's) and `look` (a look folder URL).
class DemoActivity : Activity() {
    private val main = Handler(Looper.getMainLooper())
    private val loader = Executors.newSingleThreadExecutor()
    private lateinit var map: MapView
    private lateinit var line: TextView
    private var rome = false
    private var scale = 1
    private var logged = false
    private var last = ""

    override fun onCreate(savedInstanceState: Bundle?) {
        super.onCreate(savedInstanceState)
        scale = resources.displayMetrics.density.roundToInt().coerceIn(1, 3)
        map = MapView(this)
        line = TextView(this).apply {
            setTextColor(Color.WHITE)
            setBackgroundColor(Color.argb(160, 0, 0, 0))
            setPadding(24, 12, 24, 12)
            maxLines = 1
        }
        map.pinsFromZoom = 4.0
        map.onPinTap = { show("pin $it") }
        map.onMapTap = { lon, lat -> show(String.format(Locale.ROOT, "map %.5f, %.5f", lon, lat)) }
        map.onCameraMove = { move ->
            val c = move.camera
            log(String.format(Locale.ROOT, "camera %.5f,%.5f,%.2f,%.1f,%.1f", c.lon, c.lat, c.zoom, c.bearing, c.tilt))
        }
        map.onReport = { kind, message -> show("report $kind $message") }
        map.onPictureWanted = {
            log("picture wanted $it")
            answer(it)
        }

        map.languages = (intent.getStringExtra("languages") ?: LocaleList.getDefault().toLanguageTags())
            .split(",").map { it.trim() }.filter { it.isNotEmpty() }
        val look = intent.getStringExtra("look") ?: LOOK
        map.ground = 0xFF3C4A5F.toInt()
        map.look = look
        val tiles = intent.getStringExtra("tiles") ?: WORLD
        if (tiles.startsWith("http:") || look.startsWith("http:")) askLocalNetwork()
        map.tiles = tiles
        map.camera = intent.getStringExtra("camera")?.let(::cameraOf) ?: WORLD_CAMERA
        val glows = intent.getStringExtra("glows")?.toIntOrNull() ?: 0
        map.glows = scattered(glows, map.camera)
        loadVenues()

        val place = Button(this).apply { text = "Rome" }
        place.setOnClickListener {
            rome = !rome
            place.text = if (rome) "World" else "Rome"
            map.tiles = if (rome) ROME else WORLD
            map.camera = if (rome) ROME_CAMERA else WORLD_CAMERA
            map.glows = scattered(glows, map.camera)
        }
        val light = Button(this).apply { text = "Night" }
        light.setOnClickListener {
            map.light = if (map.light > 0.5) 0.0 else 1.0
            map.glows = map.glows.mapIndexed { i, g -> g.copy(brightness = if (map.light == 0.0 || i % 3 == 0) 1.0 else 0.2) }
            light.text = if (map.light > 0.5) "Night" else "Day"
        }
        val buttons = LinearLayout(this).apply {
            orientation = LinearLayout.HORIZONTAL
            gravity = Gravity.CENTER
            addView(place)
            addView(light)
        }
        val overlay = LinearLayout(this).apply {
            orientation = LinearLayout.VERTICAL
            addView(line, LinearLayout.LayoutParams(MATCH_PARENT, WRAP_CONTENT))
            addView(FrameLayout(context), LinearLayout.LayoutParams(MATCH_PARENT, 0, 1f))
            addView(buttons, LinearLayout.LayoutParams(MATCH_PARENT, WRAP_CONTENT))
        }
        overlay.setOnApplyWindowInsetsListener { view, insets ->
            if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.R) {
                val bars = insets.getInsets(WindowInsets.Type.systemBars())
                view.setPadding(bars.left, bars.top, bars.right, bars.bottom)
            } else {
                @Suppress("DEPRECATION")
                view.setPadding(insets.systemWindowInsetLeft, insets.systemWindowInsetTop, insets.systemWindowInsetRight, insets.systemWindowInsetBottom)
            }
            insets
        }
        setContentView(FrameLayout(this).apply {
            addView(map, FrameLayout.LayoutParams(MATCH_PARENT, MATCH_PARENT))
            addView(overlay, FrameLayout.LayoutParams(MATCH_PARENT, MATCH_PARENT))
        })
    }

    override fun onDestroy() {
        super.onDestroy()
        map.destroy()
        loader.shutdownNow()
    }

    private fun askLocalNetwork() {
        val local = Manifest.permission.ACCESS_LOCAL_NETWORK
        if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.CINNAMON_BUN && checkSelfPermission(local) != PackageManager.PERMISSION_GRANTED) {
            requestPermissions(arrayOf(local), 0)
        }
    }

    private fun show(text: String) {
        last = text
        log(text)
    }

    private fun log(text: String) {
        val backend = map.backend
        if (!logged && backend.isNotEmpty()) {
            logged = true
            Log.i("mosaic", "backend $backend")
        }
        line.text = if (last.isEmpty()) backend else "$backend · $last"
        Log.i("mosaic", text)
    }

    private fun loadVenues() {
        loader.execute {
            try {
                readVenues()
            } catch (e: Exception) {
                main.post { show("report venues: ${e.message ?: e}") }
            }
        }
    }

    private fun readVenues() {
        val venues = JSONObject(assets.open("venues/venues.json").use { it.readBytes() }.decodeToString())
        val described = venues.getJSONObject("images")
        val images = described.keys().asSequence().associateWith { name ->
            val anchor = described.getJSONObject(name).getJSONArray("anchor")
            val path = "venues/images/$name@${scale}x.png"
            PinImage(bitmap(path) ?: throw IOException("$path is missing"), anchor.getDouble(0), anchor.getDouble(1))
        }
        val bubble = venues.getJSONObject("bubble").let { b ->
            val digits = b.getJSONArray("digits")
            Bubble(b.getString("image"), List(digits.length()) { digits.getString(it) })
        }
        val list = venues.getJSONArray("pins")
        val pins = List(list.length()) { i ->
            val p = list.getJSONObject(i)
            Pin(
                p.getString("id"),
                p.getDouble("lon"),
                p.getDouble("lat"),
                p.getString("image"),
                p.optString("picture").ifEmpty { null },
                p.optString("title").ifEmpty { null },
                importance = p.getDouble("importance"),
            )
        }
        main.post {
            map.images = images
            map.bubble = bubble
            map.pins = pins
            Log.i("mosaic", "venues: ${pins.size} pins, ${images.size} images")
        }
    }

    private fun answer(name: String) {
        loader.execute {
            val picture = bitmap("venues/pictures/$name@${scale}x.png") ?: return@execute
            val delay = if (name.endsWith("-slow")) SLOW_MS else 0L
            main.postDelayed({ map.setPicture(name, picture) }, delay)
        }
    }

    private fun bitmap(path: String): Bitmap? = try {
        assets.open(path).use { BitmapFactory.decodeStream(it) }
    } catch (e: IOException) {
        null
    }

    private fun cameraOf(text: String): Camera? {
        val v = text.split(",").map { it.trim().toDoubleOrNull() ?: return null }
        return if (v.size == 4 || v.size == 5) Camera(v[0], v[1], v[2], v[3], v.getOrElse(4) { 0.0 }) else null
    }
}

// Spread over about a phone's screen at the camera, closer together in the middle.
private fun scattered(count: Int, camera: Camera): List<Glow> {
    val colours = listOf(0xFFFF9E40.toInt(), 0xFFFF5973.toInt(), 0xFF66A6FF.toInt(), 0xFFFFD98C.toInt())
    val point = 360 / (512 * 2.0.pow(camera.zoom))
    return List(count) { i ->
        val out = (i * 0.7548776662466927 % 1).pow(0.7) * point
        val turn = i * 0.5698402909980532 % 1 * 2 * PI
        val lon = camera.lon + out * cos(turn) * 190
        val lat = (camera.lat + out * sin(turn) * 400 * cos(camera.lat * PI / 180)).coerceIn(-85.0, 85.0)
        Glow("$i", lon, lat, colours[(i * i * 0.618 % 1 * 4).toInt()], 5.0 + i * 7 % 9)
    }
}
