package mosaic

import android.content.Context
import android.content.res.AssetManager
import android.net.Uri
import android.net.http.HttpResponseCache
import android.os.Handler
import android.os.Looper
import java.io.File
import java.io.FileInputStream
import java.io.FileNotFoundException
import java.io.IOException
import java.io.InputStream
import java.net.HttpURLConnection
import java.net.MalformedURLException
import java.net.ResponseCache
import java.net.URI
import java.net.URL
import java.nio.ByteBuffer
import java.nio.ByteOrder
import java.util.concurrent.ExecutorService
import java.util.concurrent.Executors
import java.util.concurrent.Future

private const val ASSET = "file:///android_asset/"
private const val IN_FLIGHT = 8
private const val CONNECT_MS = 15_000
private const val READ_MS = 30_000
private const val CACHE_BYTES = 64L * 1024 * 1024
private const val TOO_MANY_REQUESTS = 429
private const val MOST_REDIRECTS = 5
private val REDIRECTS = setOf(301, 302, 303, 307, 308)

internal val pool: ExecutorService = Executors.newFixedThreadPool(IN_FLIGHT) { task ->
    Thread(task, "mosaic").apply { isDaemon = true }
}

private val main = Handler(Looper.getMainLooper())

internal class ByteRange(val offset: Long, val len: Long)

internal class Fetch(val id: Long, val url: String, val range: ByteRange?, val fresh: Boolean, val ifRange: String?)

internal sealed interface Answer {
    class Bytes(val bytes: ByteArray, val tag: String? = null) : Answer

    class Failed(val retry: Boolean, val why: String) : Answer

    class Missing(val why: String) : Answer

    data object Whole : Answer
}

internal fun creditsOf(bytes: ByteArray): List<Credit> {
    val b = ByteBuffer.wrap(bytes).order(ByteOrder.LITTLE_ENDIAN)
    val out = ArrayList<Credit>()
    while (b.hasRemaining()) {
        val (text, link) = List(2) { ByteArray(b.int).also { b.get(it) }.decodeToString() }
        out += Credit(text, link)
    }
    return out
}

internal fun fetchesOf(bytes: ByteArray): List<Fetch> {
    val b = ByteBuffer.wrap(bytes).order(ByteOrder.LITTLE_ENDIAN)
    val out = ArrayList<Fetch>()
    while (b.hasRemaining()) {
        val id = b.long
        val offset = b.long
        val len = b.long
        val ranged = b.get() != 0.toByte()
        val fresh = b.get() != 0.toByte()
        val url = ByteArray(b.int).also { b.get(it) }.decodeToString()
        val ifRange = ByteArray(b.int).also { b.get(it) }.decodeToString()
        out += Fetch(id, url, if (ranged) ByteRange(offset, len) else null, fresh, ifRange.ifEmpty { null })
    }
    return out
}

internal class Loading(val fetch: Fetch, private val context: Context, private val answered: (Loading, Answer) -> Unit) {
    @Volatile private var cancelled = false
    @Volatile private var connection: HttpURLConnection? = null
    private var task: Future<*>? = null

    fun start() {
        task = pool.submit(::run)
    }

    fun cancel() {
        cancelled = true
        task?.cancel(false)
        connection?.disconnect()
    }

    private fun run() {
        if (cancelled) return
        val answer = try {
            load()
        } catch (e: FileNotFoundException) {
            Answer.Missing(e.message ?: e.toString())
        } catch (e: IOException) {
            Answer.Failed(e !is MalformedURLException, e.message ?: e.toString())
        } catch (e: Exception) {
            Answer.Failed(false, e.message ?: e.toString())
        }
        if (answer != null && !cancelled) main.post { answered(this, answer) }
    }

    private fun load(): Answer? {
        val url = fetch.url
        return when {
            url.startsWith(ASSET) -> context.assets.open(Uri.decode(url.removePrefix(ASSET)), AssetManager.ACCESS_RANDOM).use(::read)
            url.startsWith("file:") -> FileInputStream(File(URI(url))).use(::read)
            url.startsWith("http:") || url.startsWith("https:") -> http(URL(url))
            else -> Answer.Failed(false, "not an http:, https: or file: URL")
        }
    }

    private fun read(input: InputStream): Answer {
        val range = fetch.range ?: return Answer.Bytes(input.readBytes())
        skip(input, range.offset)
        return Answer.Bytes(readUpTo(input, range.len))
    }

    private fun http(start: URL): Answer? {
        Cache.install(context)
        var url = start
        for (hop in 0..MOST_REDIRECTS) {
            val c = url.openConnection() as HttpURLConnection
            connection = c
            try {
                if (cancelled) return null
                c.instanceFollowRedirects = false
                c.connectTimeout = CONNECT_MS
                c.readTimeout = READ_MS
                val range = fetch.range
                if (range != null) {
                    c.setRequestProperty("Range", "bytes=${range.offset}-${range.offset + range.len - 1}")
                    c.setRequestProperty("Accept-Encoding", "identity")
                }
                if (fetch.fresh) c.setRequestProperty("Cache-Control", "no-cache")
                fetch.ifRange?.let { c.setRequestProperty("If-Range", it) }
                val code = c.responseCode
                val status = "HTTP $code ${c.responseMessage.orEmpty()}".trimEnd()
                if (code in REDIRECTS) {
                    val next = c.getHeaderField("Location")?.let { URL(url, it) }
                        ?: return Answer.Failed(false, "$status without a Location")
                    if (next.protocol != "http" && next.protocol != "https") {
                        return Answer.Failed(false, "$status to $next, not http: or https:")
                    }
                    url = next
                    continue
                }
                return when {
                    range != null && code == HttpURLConnection.HTTP_OK -> Answer.Whole
                    code in 200..299 -> Answer.Bytes(c.inputStream.use { it.readBytes() }, c.getHeaderField("ETag"))
                    code == HttpURLConnection.HTTP_NOT_FOUND -> Answer.Missing(status)
                    code in 400..499 && code != HttpURLConnection.HTTP_CLIENT_TIMEOUT && code != TOO_MANY_REQUESTS -> Answer.Failed(false, status)
                    else -> Answer.Failed(true, status)
                }
            } finally {
                c.disconnect()
                connection = null
            }
        }
        return Answer.Failed(false, "more than $MOST_REDIRECTS redirects")
    }
}

private object Cache {
    private var checked = false

    @Synchronized
    fun install(context: Context) {
        if (checked) return
        checked = true
        if (ResponseCache.getDefault() != null) return
        try {
            HttpResponseCache.install(File(context.cacheDir, "mosaic"), CACHE_BYTES)
        } catch (e: IOException) {
        }
    }
}

private fun skip(input: InputStream, count: Long) {
    var left = count
    while (left > 0) {
        val skipped = input.skip(left)
        if (skipped > 0) {
            left -= skipped
        } else if (input.read() < 0) {
            return
        } else {
            left -= 1
        }
    }
}

private fun readUpTo(input: InputStream, len: Long): ByteArray {
    val out = ByteArray(len.coerceIn(0, Int.MAX_VALUE.toLong()).toInt())
    var at = 0
    while (at < out.size) {
        val n = input.read(out, at, out.size - at)
        if (n < 0) break
        at += n
    }
    return if (at == out.size) out else out.copyOf(at)
}
