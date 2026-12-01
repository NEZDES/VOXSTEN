package software.nzds.voxsten

import android.content.ContentResolver
import android.content.Context
import android.net.Uri
import android.provider.OpenableColumns
import java.io.File
import java.io.FileNotFoundException
import java.io.FileOutputStream
import java.io.IOException
import java.security.SecureRandom

/**
 * Raised when an inbound URI cannot be turned into a private copy.
 *
 * The [code] is what the Dart side sees, so keep it stable and machine-readable.
 */
class ImportRejectedException(val code: String, message: String, cause: Throwable? = null) :
    IOException(message, cause)

/**
 * Materialises a content URI into an app-private file.
 *
 * Every copy is bounded by [AudioIntake.MAX_IMPORT_BYTES], written to a
 * `.part` file and only renamed into place after it completed, so a crash or a
 * refused payload never leaves a truncated file that looks valid. Partial files
 * are removed on any failure.
 *
 * The caller keeps the URI grant alive for the duration of the copy: nothing
 * here takes persistable permissions, because a private copy replaces the URI.
 */
object ContentImport {
    private val random = SecureRandom()

    /**
     * Copies [uri] into [directory] (created if missing) and returns the file.
     *
     * @throws ImportRejectedException when the payload is not audio/video, is
     *         over budget, or the provider refuses to hand out readable bytes.
     */
    fun copyToDirectory(context: Context, uri: Uri, directory: File): File {
        val resolver = context.contentResolver
        val (displayName, declaredSize) = queryMetadata(resolver, uri)
        val mimeType = runCatching { resolver.getType(uri) }.getOrNull()
        if (!AudioIntake.acceptsMimeType(mimeType, displayName)) {
            throw ImportRejectedException("unsupported_media_type", "not audio or video")
        }
        if (declaredSize >= 0 && !AudioIntake.withinByteBudget(declaredSize)) {
            throw ImportRejectedException("media_too_large", "declared size over budget")
        }
        if (!directory.isDirectory && !directory.mkdirs()) {
            throw ImportRejectedException("import_dir_unavailable", "cannot create ${directory.name}")
        }

        val desired = AudioIntake.sanitizeFileName(displayName)
        val fileName = AudioIntake.uniqueName(desired) { File(directory, it).exists() }
        val partial = File(directory, ".$fileName.part")
        val destination = File(directory, fileName)

        try {
            val input =
                try {
                    resolver.openInputStream(uri)
                } catch (denied: SecurityException) {
                    throw ImportRejectedException("grant_denied", "read grant refused", denied)
                } catch (missing: FileNotFoundException) {
                    throw ImportRejectedException("uri_unreadable", "provider has no stream", missing)
                } ?: throw ImportRejectedException("uri_unreadable", "provider returned no stream")

            input.use { source ->
                FileOutputStream(partial).use { sink ->
                    BoundedCopy.copy(source, sink, AudioIntake.MAX_IMPORT_BYTES)
                }
            }
            if (!partial.renameTo(destination)) {
                throw ImportRejectedException("import_failed", "cannot publish ${destination.name}")
            }
            return destination
        } catch (oversize: ImportTooLargeException) {
            throw ImportRejectedException("media_too_large", "stream over budget", oversize)
        } finally {
            if (partial.exists()) partial.delete()
        }
    }

    /** Fresh, opaque directory name for one import session; no user text is used. */
    fun newSessionDirectory(parent: File): File {
        val token = ByteArray(8).also(random::nextBytes).joinToString("") { "%02x".format(it) }
        return File(parent, AudioIntake.importDirName(System.currentTimeMillis(), token))
    }

    private fun queryMetadata(resolver: ContentResolver, uri: Uri): Pair<String?, Long> {
        var displayName: String? = null
        var size = -1L
        runCatching {
            resolver
                .query(uri, arrayOf(OpenableColumns.DISPLAY_NAME, OpenableColumns.SIZE), null, null, null)
                ?.use { cursor ->
                    if (cursor.moveToFirst()) {
                        val nameColumn = cursor.getColumnIndex(OpenableColumns.DISPLAY_NAME)
                        if (nameColumn >= 0 && !cursor.isNull(nameColumn)) {
                            displayName = cursor.getString(nameColumn)
                        }
                        val sizeColumn = cursor.getColumnIndex(OpenableColumns.SIZE)
                        if (sizeColumn >= 0 && !cursor.isNull(sizeColumn)) {
                            size = cursor.getLong(sizeColumn)
                        }
                    }
                }
        }
        return displayName to size
    }
}