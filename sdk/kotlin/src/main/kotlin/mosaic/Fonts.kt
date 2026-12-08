package mosaic

import android.graphics.Paint
import android.graphics.Path
import android.graphics.RectF
import android.graphics.Typeface
import android.graphics.fonts.Font
import android.graphics.fonts.FontFamily
import android.graphics.fonts.FontStyle
import android.graphics.fonts.SystemFonts
import android.icu.util.ULocale
import android.os.LocaleList
import java.nio.ByteBuffer
import java.nio.ByteOrder
import java.util.Locale
import kotlin.math.abs

private val BY_LANGUAGE = mapOf("Hani" to "zh", "Hira" to "ja", "Kana" to "ja", "Hang" to "ko", "Bopo" to "zh")
private const val SLANT_COST = 1000
private const val MEASURE_PX = 100f
private const val TTCF = 0x74746366
private const val FVAR = 0x66766172
private const val WGHT = 0x77676874
private const val ITAL = 0x6974616c

internal class DeviceFontAsk(val id: Long, val script: String, val language: String?, val sample: String, val weight: Int, val italic: Boolean)

internal fun deviceFontAsksOf(bytes: ByteArray): List<DeviceFontAsk> {
    val b = ByteBuffer.wrap(bytes).order(ByteOrder.LITTLE_ENDIAN)
    val out = ArrayList<DeviceFontAsk>()
    while (b.hasRemaining()) {
        val id = b.long
        val weight = b.short.toInt() and 0xffff
        val italic = b.get() != 0.toByte()
        val (script, language, sample) = List(3) { ByteArray(b.int).also { b.get(it) }.decodeToString() }
        out += DeviceFontAsk(id, script, language.ifEmpty { null }, sample, weight, italic)
    }
    return out
}

internal class SystemFont(val buffer: ByteBuffer, val index: Int, val axisTags: IntArray, val axisValues: FloatArray)

internal fun systemFont(sample: String, script: String, language: String?, weight: Int, italic: Boolean): SystemFont? {
    val fonts = SystemFonts.getAvailableFonts().map(::Candidate)
    val named = BY_LANGUAGE[script]?.let { byLanguage(fonts, language, it) }
        ?: fonts.filter { c -> c.locales.any { it.script == script } }
    val covering = named.ifEmpty { fonts.filter { it.locales.isEmpty() } }.filter { it.covers(sample) }
    val best = covering.minOfOrNull { it.cost(weight, italic) } ?: return null
    val tied = covering.filter { it.cost(weight, italic) == best }
    val pick = tied.singleOrNull() ?: run {
        val system = drawn(Typeface.create(Typeface.DEFAULT, weight.coerceIn(1, 1000), italic), sample, language)
        tied.minBy { c ->
            val mine = c.typeface(weight, italic)?.let { drawn(it, sample, language) }
            mine?.let { system.indices.sumOf { abs(system[it] - mine[it]).toDouble() } } ?: Double.MAX_VALUE
        }
    }
    val axes = pick.variations(weight, italic)
    return SystemFont(pick.font.buffer, pick.font.ttcIndex, IntArray(axes.size) { axes[it].first }, FloatArray(axes.size) { axes[it].second })
}

private fun byLanguage(fonts: List<Candidate>, language: String?, fallback: String): List<Candidate> {
    val default = LocaleList.getDefault()
    val wanted = listOfNotNull(language?.let(Locale::forLanguageTag)) + List(default.size()) { default[it] } + Locale.forLanguageTag(fallback)
    return wanted.asSequence().map { w ->
        val script = w.script.ifEmpty { ULocale.addLikelySubtags(ULocale.forLocale(w)).script }
        fonts.filter { c -> c.locales.any { it.language == w.language && (script.isEmpty() || it.script == script) } }
    }.firstOrNull { it.isNotEmpty() } ?: emptyList()
}

private fun drawn(typeface: Typeface, sample: String, language: String?): FloatArray {
    val paint = Paint().apply {
        this.typeface = typeface
        textSize = MEASURE_PX
        if (language != null) textLocales = LocaleList.forLanguageTags(language)
    }
    val path = Path()
    paint.getTextPath(sample, 0, sample.length, 0f, 0f, path)
    val bounds = RectF()
    @Suppress("DEPRECATION")
    path.computeBounds(bounds, true)
    return floatArrayOf(paint.measureText(sample), bounds.left, bounds.top, bounds.right, bounds.bottom)
}

private class Candidate(val font: Font) {
    val locales: List<Locale> = font.localeList.let { l -> List(l.size()) { l[it] } }

    private val given: List<Pair<Int, Float>> = font.axes.orEmpty().map { tag(it.tag) to it.styleValue }

    private val ranges by lazy { fvar(font.buffer, font.ttcIndex) - given.map { it.first }.toSet() }

    private val italic get() = font.style.slant == FontStyle.FONT_SLANT_ITALIC

    fun cost(weight: Int, italic: Boolean): Int {
        val w = ranges[WGHT]?.let { abs(weight.toFloat().coerceIn(it) - weight).toInt() } ?: abs(font.style.weight - weight)
        return w + if (this.italic == italic || ITAL in ranges) 0 else SLANT_COST
    }

    fun variations(weight: Int, italic: Boolean): List<Pair<Int, Float>> = given + listOfNotNull(
        ranges[WGHT]?.let { WGHT to weight.toFloat().coerceIn(it) },
        ranges[ITAL]?.let { ITAL to (if (italic) 1f else 0f).coerceIn(it) },
    )

    fun covers(sample: String): Boolean {
        val paint = Paint().apply { typeface = faceOf(font) ?: return false }
        return sample.codePoints()
            .filter { !Character.isWhitespace(it) && !Character.isISOControl(it) }
            .allMatch { paint.hasGlyph(String(Character.toChars(it))) }
    }

    fun typeface(weight: Int, italic: Boolean): Typeface? {
        val axes = variations(weight, italic)
        if (axes.size == given.size) return faceOf(font)
        val settings = axes.joinToString(",") { (tag, value) -> "'${name(tag)}' $value" }
        return try {
            faceOf(Font.Builder(font.buffer).setTtcIndex(font.ttcIndex).setFontVariationSettings(settings).build())
        } catch (e: Exception) {
            null
        }
    }
}

private fun faceOf(font: Font): Typeface? = try {
    Typeface.CustomFallbackBuilder(FontFamily.Builder(font).build()).setStyle(font.style).build()
} catch (e: Exception) {
    null
}

private fun fvar(buffer: ByteBuffer, index: Int): Map<Int, ClosedFloatingPointRange<Float>> = try {
    val b = buffer.duplicate().order(ByteOrder.BIG_ENDIAN)
    val face = if (b.getInt(0) == TTCF) b.getInt(12 + 4 * index) else 0
    val tables = b.getShort(face + 4).toInt() and 0xffff
    val record = (0 until tables).map { face + 12 + 16 * it }.firstOrNull { b.getInt(it) == FVAR }
    if (record == null) {
        emptyMap()
    } else {
        val at = b.getInt(record + 8)
        val first = at + (b.getShort(at + 4).toInt() and 0xffff)
        val count = b.getShort(at + 8).toInt() and 0xffff
        val size = b.getShort(at + 10).toInt() and 0xffff
        (0 until count).associate { i ->
            val axis = first + i * size
            b.getInt(axis) to (b.getInt(axis + 4) / 65536f)..(b.getInt(axis + 12) / 65536f)
        }
    }
} catch (e: IndexOutOfBoundsException) {
    emptyMap()
}

private fun tag(name: String): Int = name.fold(0) { acc, c -> (acc shl 8) or (c.code and 0xff) }

private fun name(tag: Int): String = String(CharArray(4) { ((tag ushr (24 - 8 * it)) and 0xff).toChar() })
