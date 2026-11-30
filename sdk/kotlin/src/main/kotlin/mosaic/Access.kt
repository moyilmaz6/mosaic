package mosaic

import android.graphics.Rect
import android.os.Bundle
import android.view.View
import android.view.accessibility.AccessibilityEvent
import android.view.accessibility.AccessibilityNodeInfo
import android.view.accessibility.AccessibilityNodeProvider
import java.nio.ByteBuffer
import java.nio.ByteOrder

// A pin (kind 0), bubble (1) or marker (2) on screen; `rect` left, top, right, bottom in points.
internal class Accessible(
    val kind: Int,
    val count: Int,
    val rect: DoubleArray,
    val lon: Double,
    val lat: Double,
    val zoom: Double,
    val id: String,
    val label: String,
) {
    val key: String
        get() = if (kind == 1) "bubble $lon $lat $zoom" else "$kind $id"
}

internal fun accessiblesOf(bytes: ByteArray): List<Accessible> {
    val b = ByteBuffer.wrap(bytes).order(ByteOrder.LITTLE_ENDIAN)
    val out = ArrayList<Accessible>()
    while (b.hasRemaining()) {
        val kind = b.get().toInt()
        val count = b.int
        val rect = DoubleArray(4) { b.double }
        val (lon, lat, zoom) = DoubleArray(3) { b.double }
        val (id, label) = List(2) { ByteArray(b.int).also { b.get(it) }.decodeToString() }
        out += Accessible(kind, count, rect, lon, lat, zoom, id, label)
    }
    return out
}

// One virtual button per pin, bubble and marker on screen; tests find a pin or marker by its id as the view id.
internal class Access(private val host: View, private val activate: (Accessible) -> Unit) : AccessibilityNodeProvider() {
    private var items: List<Accessible> = emptyList()
    private val ids = HashMap<String, Int>()
    private var next = 0

    fun update(list: List<Accessible>) {
        val keys = list.map { it.key }.toSet()
        val changed = keys != items.map { it.key }.toSet()
        items = list
        ids.keys.retainAll(keys)
        for (key in keys) ids.getOrPut(key) { next++ }
        if (changed) host.sendAccessibilityEvent(AccessibilityEvent.TYPE_WINDOW_CONTENT_CHANGED)
    }

    @Suppress("DEPRECATION")
    override fun createAccessibilityNodeInfo(virtualViewId: Int): AccessibilityNodeInfo? {
        if (virtualViewId == HOST_VIEW_ID) {
            val info = AccessibilityNodeInfo.obtain(host)
            host.onInitializeAccessibilityNodeInfo(info)
            for (a in items) info.addChild(host, ids.getValue(a.key))
            return info
        }
        val a = item(virtualViewId) ?: return null
        val info = AccessibilityNodeInfo.obtain(host, virtualViewId)
        info.setParent(host)
        info.setSource(host, virtualViewId)
        info.packageName = host.context.packageName
        info.className = "android.widget.Button"
        info.contentDescription = a.label
        if (a.kind != 1) info.viewIdResourceName = a.id
        val d = host.resources.displayMetrics.density
        val bounds = Rect((a.rect[0] * d).toInt(), (a.rect[1] * d).toInt(), (a.rect[2] * d).toInt(), (a.rect[3] * d).toInt())
        info.setBoundsInParent(bounds)
        val at = IntArray(2)
        host.getLocationOnScreen(at)
        bounds.offset(at[0], at[1])
        info.setBoundsInScreen(bounds)
        info.isVisibleToUser = true
        info.isEnabled = true
        info.isFocusable = true
        info.isClickable = true
        info.addAction(AccessibilityNodeInfo.AccessibilityAction.ACTION_CLICK)
        return info
    }

    override fun performAction(virtualViewId: Int, action: Int, arguments: Bundle?): Boolean {
        if (virtualViewId == HOST_VIEW_ID) return host.performAccessibilityAction(action, arguments)
        val a = item(virtualViewId) ?: return false
        if (action != AccessibilityNodeInfo.ACTION_CLICK) return false
        activate(a)
        return true
    }

    private fun item(virtualViewId: Int): Accessible? = items.firstOrNull { ids[it.key] == virtualViewId }
}
