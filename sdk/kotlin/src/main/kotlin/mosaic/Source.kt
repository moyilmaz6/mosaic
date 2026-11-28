package mosaic

import android.content.res.AssetManager
import android.net.Uri
import java.io.Closeable
import java.io.File
import java.io.FileInputStream
import java.io.IOException
import java.io.InputStream
import java.io.RandomAccessFile
import java.net.HttpURLConnection
import java.net.URI
import java.net.URL
import java.nio.ByteBuffer
import java.nio.channels.FileChannel

private const val ASSET = "file:///android_asset/"
private const val CONNECT_MS = 15_000
private const val READ_MS = 30_000

internal interface Source : Closeable {
    fun read(offset: Long, len: Long): ByteArray
}

internal fun openSource(url: String, assets: AssetManager): Source = when {
    url.startsWith(ASSET) -> {
        val asset = assets.openFd(Uri.decode(url.removePrefix(ASSET)))
        Channel(FileInputStream(asset.fileDescriptor).channel, asset.startOffset, asset.length, asset)
    }
    url.startsWith("file:") -> {
        val file = RandomAccessFile(File(URI(url)), "r")
        Channel(file.channel, 0, file.length(), file)
    }
    url.startsWith("http:") || url.startsWith("https:") -> Http(URL(url))
    else -> throw IOException("not an https:, http: or file: URL")
}

internal fun readText(url: String, assets: AssetManager): String = readBytes(url, assets).decodeToString()

internal fun readBuffer(url: String, assets: AssetManager): ByteBuffer = when {
    url.startsWith(ASSET) -> try {
        assets.openFd(Uri.decode(url.removePrefix(ASSET))).use { asset ->
            FileInputStream(asset.fileDescriptor).channel.use { it.map(FileChannel.MapMode.READ_ONLY, asset.startOffset, asset.length) }
        }
    } catch (e: IOException) {
        direct(readBytes(url, assets))
    }
    url.startsWith("file:") -> RandomAccessFile(File(URI(url)), "r").use { file ->
        file.channel.map(FileChannel.MapMode.READ_ONLY, 0, file.length())
    }
    else -> direct(readBytes(url, assets))
}

private fun direct(bytes: ByteArray): ByteBuffer = ByteBuffer.allocateDirect(bytes.size).put(bytes).also { it.flip() }

internal fun readBytes(url: String, assets: AssetManager): ByteArray = when {
    url.startsWith(ASSET) -> assets.open(Uri.decode(url.removePrefix(ASSET))).use { it.readBytes() }
    url.startsWith("file:") -> File(URI(url)).readBytes()
    url.startsWith("http:") || url.startsWith("https:") -> {
        val connection = URL(url).openConnection() as HttpURLConnection
        try {
            connection.useCaches = false
            connection.connectTimeout = CONNECT_MS
            connection.readTimeout = READ_MS
            val code = connection.responseCode
            if (code !in 200..299) throw IOException("$code ${connection.responseMessage}")
            connection.inputStream.use { it.readBytes() }
        } finally {
            connection.disconnect()
        }
    }
    else -> throw IOException("not an https:, http: or file: URL")
}

private class Channel(
    private val channel: FileChannel,
    private val base: Long,
    private val size: Long,
    private val owner: Closeable,
) : Source {
    override fun read(offset: Long, len: Long): ByteArray {
        val buffer = ByteBuffer.allocate(len.coerceAtMost(size - offset).coerceAtLeast(0).toInt())
        while (buffer.hasRemaining()) {
            if (channel.read(buffer, base + offset + buffer.position()) < 0) break
        }
        return buffer.array().copyOf(buffer.position())
    }

    override fun close() = owner.close()
}

private class Http(private val url: URL) : Source {
    override fun read(offset: Long, len: Long): ByteArray {
        val connection = url.openConnection() as HttpURLConnection
        try {
            connection.setRequestProperty("Range", "bytes=$offset-${offset + len - 1}")
            connection.setRequestProperty("Accept-Encoding", "identity")
            connection.connectTimeout = CONNECT_MS
            connection.readTimeout = READ_MS
            val code = connection.responseCode
            if (code !in 200..299) throw IOException("$code ${connection.responseMessage}")
            return connection.inputStream.use { input ->
                if (code != HttpURLConnection.HTTP_PARTIAL) skip(input, offset)
                readUpTo(input, len.toInt())
            }
        } finally {
            connection.disconnect()
        }
    }

    override fun close() {}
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

private fun readUpTo(input: InputStream, len: Int): ByteArray {
    val out = ByteArray(len)
    var at = 0
    while (at < len) {
        val n = input.read(out, at, len - at)
        if (n < 0) break
        at += n
    }
    return if (at == len) out else out.copyOf(at)
}
