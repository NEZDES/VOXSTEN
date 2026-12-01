package software.nzds.voxsten

import java.io.File
import java.io.IOException

/**
 * File names and directories for microphone takes.
 *
 * A take is written to an app-private cache file while it is being captured and
 * only moved into the durable recordings directory when it is finalised, so an
 * interrupted take never looks like a completed one. Names are opaque: no user
 * text, no caller-supplied strings, no path separators.
 *
 * Publishing is all-or-nothing. Within one volume a rename is atomic; when the
 * rename fails the payload is copied to a staging sibling first and renamed
 * only once the whole take is there. Either way the library never holds a short
 * file, and a failed move leaves the scratch take in place so the audio can be
 * retried instead of lost.
 *
 * Pure JVM so the naming and move rules are unit-tested.
 */
object RecordFiles {
    /** Cache-side scratch space; evictable by the system at any time. */
    const val TEMP_DIR: String = "recording-temp"

    /** Durable, app-private home of finalised takes. */
    const val COMMITTED_DIR: String = "recorded-audio"

    const val FILE_PREFIX: String = "take-"

    const val FILE_SUFFIX: String = ".wav"

    const val TEMP_SUFFIX: String = ".part.wav"

    /** Suffix of the staging copy inside the library; never a `*.wav`. */
    const val COMMIT_STAGING_SUFFIX: String = ".commit"

    fun tempName(timestampMillis: Long, token: String): String =
        "$FILE_PREFIX$timestampMillis-$token$TEMP_SUFFIX"

    fun committedName(timestampMillis: Long, token: String): String =
        "$FILE_PREFIX$timestampMillis-$token$FILE_SUFFIX"

    /**
     * Durable name for a finalised [tempName], or null when the name is not a
     * scratch take this host wrote.
     */
    fun committedNameFor(tempName: String): String? {
        if (!tempName.startsWith(FILE_PREFIX)) return null
        if (!tempName.endsWith(TEMP_SUFFIX)) return null
        if (tempName.contains('/') || tempName.contains('\\')) return null
        return tempName.dropLast(TEMP_SUFFIX.length) + FILE_SUFFIX
    }

    /** Outcome of publishing one finalised take. */
    sealed class CommitResult {
        object Committed : CommitResult()

        data class Failed(val message: String) : CommitResult()
    }

    /**
     * Publishes [tempFile] as [destinationName] inside [directory].
     *
     * The take is renamed into place, or copied through a staging sibling when
     * the rename is not possible. On failure nothing is published and
     * [tempFile] is untouched.
     */
    fun commit(tempFile: File, directory: File, destinationName: String): CommitResult {
        rejectBadName(destinationName)?.let { return CommitResult.Failed(it) }
        // Only a regular file can become a library take.
        if (!tempFile.isFile) return CommitResult.Failed("the scratch take is missing")
        if (!directory.isDirectory && !directory.mkdirs()) {
            return CommitResult.Failed("cannot create the recordings directory")
        }
        val destination = File(directory, destinationName)
        if (destination.exists()) {
            return CommitResult.Failed("a take with that name already exists")
        }
        if (tempFile.renameTo(destination)) return CommitResult.Committed
        return commitByCopy(tempFile, directory, destinationName)
    }

    /**
     * Copy fallback for a destination that cannot be renamed over.
     *
     * The payload lands in `<name>.commit` and is renamed into `<name>` only
     * after the full length is present, so a crash or a short write can never
     * leave a truncated WAV in the library. The staging file is removed on
     * failure; the scratch take is kept.
     */
    internal fun commitByCopy(
        tempFile: File,
        directory: File,
        destinationName: String,
    ): CommitResult {
        if (!tempFile.isFile) return CommitResult.Failed("the scratch take is missing")
        val destination = File(directory, destinationName)
        val staging = File(directory, destinationName + COMMIT_STAGING_SUFFIX)
        staging.delete()
        val moved =
            runCatching {
                tempFile.copyTo(staging, overwrite = false)
                if (staging.length() != tempFile.length()) {
                    throw IOException("short copy")
                }
                if (!staging.renameTo(destination)) {
                    throw IOException("staging take could not be renamed")
                }
            }
        if (moved.isFailure) {
            staging.delete()
            return CommitResult.Failed("cannot move the take into the library")
        }
        tempFile.delete()
        return CommitResult.Committed
    }

    private fun rejectBadName(destinationName: String): String? {
        if (!destinationName.startsWith(FILE_PREFIX)) return "the take has an unexpected name"
        if (!destinationName.endsWith(FILE_SUFFIX)) return "the take has an unexpected name"
        if (destinationName.endsWith(TEMP_SUFFIX)) return "the take has an unexpected name"
        if (destinationName.contains('/') || destinationName.contains('\\')) {
            return "the take has an unexpected name"
        }
        if (destinationName.contains("..")) return "the take has an unexpected name"
        return null
    }
}