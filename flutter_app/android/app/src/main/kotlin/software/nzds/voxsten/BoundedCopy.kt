package software.nzds.voxsten

import java.io.IOException
import java.io.InputStream
import java.io.OutputStream

/** Raised when the payload exceeds the accepted size; the caller must discard the partial copy. */
class ImportTooLargeException(maxBytes: Long) : IOException("import exceeds $maxBytes bytes")

/**
 * Copies a stream while enforcing a hard byte budget.
 *
 * The budget is checked before the offending chunk is written, so a rejected
 * import never overflows the destination by more than zero bytes, and the
 * return value is the authoritative byte count.
 */
object BoundedCopy {
    private const val BUFFER_BYTES = 64 * 1024

    fun copy(input: InputStream, sink: OutputStream, maxBytes: Long): Long {
        require(maxBytes >= 0) { "maxBytes must not be negative" }
        val buffer = ByteArray(BUFFER_BYTES)
        var total = 0L
        while (true) {
            val read = input.read(buffer)
            if (read < 0) break
            total += read
            if (total > maxBytes) throw ImportTooLargeException(maxBytes)
            sink.write(buffer, 0, read)
        }
        sink.flush()
        return total
    }
}