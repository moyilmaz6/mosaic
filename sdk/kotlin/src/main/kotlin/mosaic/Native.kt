package mosaic

import android.view.Surface
import java.nio.ByteBuffer

internal object Native {
    init {
        System.loadLibrary("mosaic_android")
    }

    @JvmStatic external fun create(surface: Surface, width: Int, height: Int, scale: Float, backend: String, reason: ByteArray): Long

    @JvmStatic external fun destroy(view: Long)

    @JvmStatic external fun setSurface(view: Long, surface: Surface?)

    @JvmStatic external fun resize(view: Long, width: Int, height: Int, scale: Float)

    @JvmStatic external fun frame(view: Long, now: Double): Boolean

    @JvmStatic external fun requests(view: Long): LongArray

    @JvmStatic external fun deliver(view: Long, offset: Long, len: Long, bytes: ByteArray)

    @JvmStatic external fun fail(view: Long, offset: Long, len: Long)

    @JvmStatic external fun resetTiles(view: Long)

    @JvmStatic external fun setStyle(view: Long, text: ByteArray)

    @JvmStatic external fun setBorderView(view: Long, country: ByteArray)

    @JvmStatic external fun setLight(view: Long, light: Float)

    @JvmStatic external fun camera(view: Long): DoubleArray

    @JvmStatic external fun setCamera(view: Long, lon: Double, lat: Double, zoom: Double, bearing: Double, tilt: Double)

    @JvmStatic external fun flyTo(view: Long, lon: Double, lat: Double, zoom: Double, bearing: Double, tilt: Double)

    @JvmStatic external fun setImages(
        view: Long,
        count: Int,
        names: ByteArray,
        nameEnds: IntArray,
        sizes: IntArray,
        anchors: FloatArray,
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
        importance: FloatArray,
    )

    @JvmStatic external fun setBubble(view: Long, image: ByteArray, digits: ByteArray, digitEnds: IntArray)

    @JvmStatic external fun setPinsFromZoom(view: Long, zoom: Double)

    @JvmStatic external fun setPicture(view: Long, name: ByteArray, width: Int, height: Int, pixels: ByteArray)

    @JvmStatic external fun setLanguages(view: Long, tags: ByteArray, tagEnds: IntArray)

    @JvmStatic external fun setFont(view: Long, name: ByteArray, data: ByteBuffer?)

    @JvmStatic external fun setModel(view: Long, name: ByteArray, data: ByteArray?)

    @JvmStatic external fun setIcon(view: Long, name: ByteArray, width: Int, height: Int, pixels: ByteArray?)

    @JvmStatic external fun setDeviceFont(view: Long, id: Int, data: ByteBuffer?, index: Int, axisTags: IntArray, axisValues: FloatArray)

    @JvmStatic external fun press(view: Long, pointer: Int, x: Double, y: Double, now: Double)

    @JvmStatic external fun drag(view: Long, pointer: Int, x: Double, y: Double, now: Double)

    @JvmStatic external fun release(view: Long, pointer: Int, x: Double, y: Double, now: Double)

    @JvmStatic external fun cancel(view: Long, pointer: Int)

    @JvmStatic external fun nextEvent(view: Long, numbers: DoubleArray): ByteArray?

    @JvmStatic external fun backend(view: Long): ByteArray
}
