package mosaic

import android.view.Surface
import java.nio.ByteBuffer

internal object Native {
    val missing: String? = try {
        System.loadLibrary("mosaic_android")
        null
    } catch (e: UnsatisfiedLinkError) {
        e.message ?: e.toString()
    }

    @JvmStatic external fun create(surface: Surface, width: Int, height: Int, scale: Float, reason: ByteArray): Long

    @JvmStatic external fun destroy(view: Long)

    @JvmStatic external fun setSurface(view: Long, surface: Surface?)

    @JvmStatic external fun resize(view: Long, width: Int, height: Int, scale: Float)

    @JvmStatic external fun frame(view: Long, now: Double): Boolean

    @JvmStatic external fun wakeAt(view: Long): Double

    @JvmStatic external fun fetches(view: Long): ByteArray

    @JvmStatic external fun cancels(view: Long): LongArray

    @JvmStatic external fun deliver(view: Long, id: Long, bytes: ByteArray, tag: ByteArray?)

    @JvmStatic external fun fail(view: Long, id: Long, retry: Boolean, why: ByteArray)

    @JvmStatic external fun missing(view: Long, id: Long, why: ByteArray)

    @JvmStatic external fun whole(view: Long, id: Long)

    @JvmStatic external fun setTiles(view: Long, url: ByteArray?)

    @JvmStatic external fun setLook(view: Long, url: ByteArray?)

    @JvmStatic external fun setBorderView(view: Long, country: ByteArray)

    @JvmStatic external fun setLight(view: Long, light: Float)

    @JvmStatic external fun setGround(view: Long, colour: Int)

    @JvmStatic external fun camera(view: Long): DoubleArray

    @JvmStatic external fun setCamera(view: Long, lon: Double, lat: Double, zoom: Double, bearing: Double, tilt: Double)

    @JvmStatic external fun flyTo(view: Long, lon: Double, lat: Double, zoom: Double, bearing: Double, tilt: Double, timed: Boolean, duration: Double, curve: DoubleArray?)

    @JvmStatic external fun setFeel(view: Long, numbers: DoubleArray)

    @JvmStatic external fun setLimits(view: Long, minZoom: Double, maxZoom: Double, bounds: DoubleArray?)

    @JvmStatic external fun setInteractive(view: Long, on: Boolean)

    @JvmStatic external fun setRotates(view: Long, on: Boolean)

    @JvmStatic external fun setTilts(view: Long, on: Boolean)

    @JvmStatic external fun placeAt(view: Long, sight: DoubleArray?, x: Double, y: Double): DoubleArray?

    @JvmStatic external fun pointOf(view: Long, sight: DoubleArray?, lon: Double, lat: Double): DoubleArray?

    @JvmStatic external fun cameraFor(view: Long, sight: DoubleArray?, places: DoubleArray, bounds: DoubleArray?, padding: DoubleArray, bearing: Double, tilt: Double): DoubleArray?

    @JvmStatic external fun setImages(
        view: Long,
        count: Int,
        names: ByteArray,
        nameEnds: IntArray,
        sizes: IntArray,
        anchors: FloatArray,
        margins: FloatArray,
        widths: FloatArray,
        pixels: ByteArray,
    )

    @JvmStatic external fun setPins(
        view: Long,
        count: Int,
        ids: ByteArray,
        idEnds: IntArray,
        lon: DoubleArray,
        lat: DoubleArray,
        images: ByteArray,
        imageEnds: IntArray,
        pictures: ByteArray,
        pictureEnds: IntArray,
        titles: ByteArray,
        titleEnds: IntArray,
        details: ByteArray,
        detailEnds: IntArray,
        importance: FloatArray,
        scales: FloatArray,
        flags: ByteArray,
        labels: ByteArray,
        labelEnds: IntArray,
        smaller: ByteArray,
        smallerEnds: IntArray,
        smallerCounts: IntArray,
    )

    @JvmStatic external fun setMarkers(
        view: Long,
        ids: ByteArray,
        idEnds: IntArray,
        names: ByteArray,
        nameEnds: IntArray,
        labels: ByteArray,
        labelEnds: IntArray,
        numbers: DoubleArray,
    )

    @JvmStatic external fun setGlows(view: Long, ids: ByteArray, idEnds: IntArray, numbers: DoubleArray)

    @JvmStatic external fun setGlowScale(view: Long, numbers: DoubleArray)

    @JvmStatic external fun setMarkerModels(view: Long, names: ByteArray, nameEnds: IntArray, bytes: ByteArray, byteEnds: IntArray)

    @JvmStatic external fun setBubble(view: Long, image: ByteArray, digits: ByteArray, digitEnds: IntArray, label: ByteArray)

    @JvmStatic external fun setPinsFromZoom(view: Long, zoom: Double)

    @JvmStatic external fun setPlacedShadowsFrom(view: Long, set: Boolean, zoom: Double)

    @JvmStatic external fun setRaisedTriangleLimit(view: Long, limit: Int)

    @JvmStatic external fun setPicture(view: Long, name: ByteArray, width: Int, height: Int, pixels: ByteArray)

    @JvmStatic external fun setLanguages(view: Long, tags: ByteArray, tagEnds: IntArray)

    @JvmStatic external fun deviceFontAsks(view: Long): ByteArray

    @JvmStatic external fun setDeviceFont(view: Long, id: Long, data: ByteBuffer?, index: Int, axisTags: IntArray, axisValues: FloatArray)

    @JvmStatic external fun press(view: Long, pointer: Int, x: Double, y: Double, now: Double)

    @JvmStatic external fun drag(view: Long, pointer: Int, x: Double, y: Double, now: Double)

    @JvmStatic external fun release(view: Long, pointer: Int, x: Double, y: Double, now: Double)

    @JvmStatic external fun cancel(view: Long, pointer: Int)

    @JvmStatic external fun nextEvent(view: Long, numbers: DoubleArray): ByteArray?

    @JvmStatic external fun accessibles(view: Long): ByteArray?

    @JvmStatic external fun credits(view: Long): ByteArray?

    @JvmStatic external fun openBubble(view: Long, lon: Double, lat: Double, zoom: Double)

    @JvmStatic external fun backend(view: Long): ByteArray
}
