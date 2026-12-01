package software.nzds.voxsten

import java.util.Locale

/**
 * Import rules for audio/video material entering the VØXSTEN library.
 *
 * Everything here is pure: no Android, no filesystem. The Android host decides
 * with these rules *before* it reads a single byte of untrusted input, so the
 * same checks are exercised by JVM unit tests.
 */
object AudioIntake {
    /** Hard cap for one imported file. Larger picks are refused, not truncated. */
    const val MAX_IMPORT_BYTES: Long = 512L * 1024L * 1024L

    /** Hard cap for the number of files honoured from one pick/share intent. */
    const val MAX_BATCH_ITEMS: Int = 16

    /** Longest file name we keep; longer provider names are truncated, never split on bytes. */
    const val MAX_FILE_NAME_LENGTH: Int = 96

    const val FALLBACK_FILE_NAME: String = "import"

    private val MEDIA_EXTENSIONS: Set<String> =
        setOf(
            // audio
            "aac", "aif", "aiff", "amr", "caf", "flac", "m4a", "mka", "mp3", "oga",
            "ogg", "opus", "wav", "weba", "wma",
            // video
            "3g2", "3gp", "3gpp", "avi", "m4v", "mkv", "mov", "mp4", "webm",
        )

    /** MIME types that say nothing about the payload; the file name decides instead. */
    private val UNKNOWN_MIME_TYPES: Set<String> =
        setOf("", "*/*", "application/octet-stream", "binary/octet-stream", "application/unknown")

    private val FORBIDDEN_NAME_CHARS = charArrayOf('\\', '/', ':', '*', '?', '"', '<', '>', '|')

    /**
     * True when the payload is audio or video.
     *
     * A declared `audio` or `video` top-level type wins. Providers that declare
     * nothing useful (or the generic octet-stream type) are judged by the file
     * extension, so a recorder share of `voice memo.m4a` still arrives. A
     * provider that declares a specific non-media type is refused.
     */
    fun acceptsMimeType(mimeType: String?, displayName: String?): Boolean {
        val mime = mimeType?.trim()?.lowercase(Locale.ROOT).orEmpty()
        return when {
            mime.startsWith("audio/") || mime.startsWith("video/") -> true
            mime in UNKNOWN_MIME_TYPES -> hasMediaExtension(displayName)
            else -> false
        }
    }

    /**
     * Reduces an untrusted provider name to a single safe path segment.
     *
     * Directory components are dropped (so `../../etc/passwd` becomes `passwd`),
     * control characters and path/URL-forbidden characters are removed, leading
     * dots are stripped, and the result is truncated on a character boundary
     * while keeping its extension.
     */
    fun sanitizeFileName(raw: String?): String {
        val base = raw?.trim().orEmpty().substringAfterLast('/').substringAfterLast('\\')
        val cleaned =
            base
                .filterNot { it.isISOControl() || it in FORBIDDEN_NAME_CHARS }
                .trim()
                .trimStart('.')
                .trim()
        if (cleaned.isEmpty() || cleaned == "." || cleaned == "..") return FALLBACK_FILE_NAME
        return truncateKeepingExtension(cleaned)
    }

    /**
     * Returns [desired] or the first `name-N.ext` variant for which [exists] is
     * false. Callers pass a directory listing or a filesystem probe.
     */
    fun uniqueName(desired: String, exists: (String) -> Boolean): String {
        if (!exists(desired)) return desired
        val dot = desired.lastIndexOf('.')
        val stem = if (dot > 0) desired.substring(0, dot) else desired
        val extension = if (dot > 0) desired.substring(dot) else ""
        for (suffix in 1..MAX_COLLISION_SUFFIX) {
            val candidate = "$stem-$suffix$extension"
            if (!exists(candidate)) return candidate
        }
        // Pathological directory: fall back to an opaque suffix instead of looping forever.
        return "$stem-${System.nanoTime().toString(16)}$extension"
    }

    fun withinByteBudget(bytes: Long): Boolean = bytes in 0..MAX_IMPORT_BYTES

    fun withinBatchLimit(count: Int): Boolean = count in 0..MAX_BATCH_ITEMS

    /** Opaque, unique, sortable import directory name. No user text is used. */
    fun importDirName(timestampMillis: Long, token: String): String = "$timestampMillis-$token"

    private fun hasMediaExtension(displayName: String?): Boolean {
        val name = displayName?.trim().orEmpty()
        val dot = name.lastIndexOf('.')
        if (dot <= 0 || dot == name.length - 1) return false
        return name.substring(dot + 1).lowercase(Locale.ROOT) in MEDIA_EXTENSIONS
    }

    private fun truncateKeepingExtension(name: String): String {
        if (name.length <= MAX_FILE_NAME_LENGTH) return name
        val dot = name.lastIndexOf('.')
        val extension = if (dot > 0 && name.length - dot <= MAX_EXTENSION_LENGTH) name.substring(dot) else ""
        val stemBudget = (MAX_FILE_NAME_LENGTH - extension.length).coerceAtLeast(1)
        val stem = name.substring(0, minOf(stemBudget, name.length)).trimEnd('.', ' ')
        return if (stem.isEmpty()) FALLBACK_FILE_NAME else stem + extension
    }

    private const val MAX_COLLISION_SUFFIX = 999
    private const val MAX_EXTENSION_LENGTH = 8
}