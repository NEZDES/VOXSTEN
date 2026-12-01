package software.nzds.voxsten

import android.content.Context
import android.content.Intent
import android.net.Uri
import java.io.File
import java.io.IOException

/**
 * Durable-enough hand-off point for audio shared into VØXSTEN from other apps.
 *
 * A share can arrive while the Flutter UI does not exist yet (cold start) or
 * while it is already running (warm start). Both paths copy the material into
 * an app-private inbox directory that survives process death, and the Dart side
 * pulls it with `drainSharedAudio`.
 *
 * Layout:
 *   filesDir/shared-inbox/<epoch>-<token>/<name>   -- received, not yet pulled
 *   filesDir/shared-imports/<epoch>-<token>/<name> -- pulled, owned by the app
 *
 * Draining moves the whole session directory, so a pulled file never disappears
 * from under the reader and an unpulled share is never reported twice.
 */
object ShareInbox {
    const val INBOX_DIR = "shared-inbox"
    const val IMPORTED_DIR = "shared-imports"

    /** Unpulled shares are discarded after this long; they are copies, not the source. */
    const val RETENTION_MILLIS: Long = 7L * 24L * 60L * 60L * 1000L

    /** True when [intent] is a share that carries at least one media stream. */
    fun handles(intent: Intent?): Boolean {
        val action = intent?.action ?: return false
        if (action != Intent.ACTION_SEND && action != Intent.ACTION_SEND_MULTIPLE) return false
        return collectUris(intent).isNotEmpty()
    }

    /**
     * Copies the shared media of [intent] into the inbox.
     *
     * Returns the number of files accepted. Items that are not audio/video, are
     * over budget, or cannot be read are skipped rather than failing the whole
     * share, and nothing is left behind when every item was skipped.
     */
    fun enqueue(context: Context, intent: Intent): Int {
        val uris = collectUris(intent)
        if (uris.isEmpty()) return 0
        val inboxRoot = File(context.filesDir, INBOX_DIR)
        var session: File? = null
        var accepted = 0
        for (uri in uris) {
            val directory =
                session ?: ContentImport.newSessionDirectory(inboxRoot).also { session = it }
            try {
                ContentImport.copyToDirectory(context, uri, directory)
                accepted++
            } catch (rejected: ImportRejectedException) {
                // One refused item must not lose the rest of the share.
                continue
            } catch (broken: IOException) {
                continue
            }
        }
        if (accepted == 0) session?.deleteRecursively()
        return accepted
    }

    /**
     * Moves every received share out of the inbox into `shared-imports` and
     * returns the absolute paths, oldest session first. Expired sessions are
     * pruned on the way through.
     */
    fun drain(context: Context): List<File> {
        val inboxRoot = File(context.filesDir, INBOX_DIR)
        if (!inboxRoot.isDirectory) return emptyList()
        val importedRoot = ensureDirectory(File(context.filesDir, IMPORTED_DIR))
        val sessions =
            inboxRoot.listFiles()?.filter { it.isDirectory }?.sortedBy { it.name } ?: emptyList()
        val drained = ArrayList<File>()
        for (session in sessions) {
            val target = uniqueDirectory(importedRoot, session.name)
            val moved = session.renameTo(target)
            val source = if (moved) target else session
            if (!moved) target.mkdirs()
            val files =
                source.listFiles()?.filter { it.isFile && !it.name.startsWith(".") }
                    ?.sortedBy { it.name } ?: emptyList()
            for (file in files) {
                val destination = File(target, file.name)
                val placed =
                    file.renameTo(destination) ||
                        runCatching { file.copyTo(destination, overwrite = true) }.isSuccess
                if (placed) {
                    drained.add(destination)
                }
            }
            if (!moved) session.deleteRecursively()
        }
        pruneExpired(context)
        return drained
    }

    /**
     * Deletes inbox sessions older than [retentionMillis] and stray partial
     * copies. Returns the number of sessions removed.
     */
    fun pruneExpired(
        context: Context,
        nowMillis: Long = System.currentTimeMillis(),
        retentionMillis: Long = RETENTION_MILLIS,
    ): Int {
        val inboxRoot = File(context.filesDir, INBOX_DIR)
        if (!inboxRoot.isDirectory) return 0
        val cutoff = nowMillis - retentionMillis
        var removed = 0
        inboxRoot.listFiles()?.forEach { entry ->
            val stale = entry.lastModified() in 1 until cutoff
            if (stale) {
                entry.deleteRecursively()
                removed++
            } else if (entry.isFile && entry.name.endsWith(".part")) {
                entry.delete()
            }
        }
        return removed
    }

    /**
     * Stream URIs of [intent] from every place Android delivers an inbound item:
     * `Intent.data` (a single document picked through SAF), ClipData (a
     * multi-select or a share sheet) and the legacy EXTRA_STREAM extra, merged
     * and capped at [AudioIntake.MAX_BATCH_ITEMS].
     */
    fun collectUris(intent: Intent?): List<Uri> {
        if (intent == null) return emptyList()
        val clipUris = ArrayList<String>()
        intent.clipData?.let { clip ->
            for (index in 0 until clip.itemCount) {
                clip.getItemAt(index)?.uri?.let { clipUris.add(it.toString()) }
            }
        }
        val extraUris = ArrayList<String>()
        @Suppress("DEPRECATION")
        intent.getParcelableExtra<Uri>(Intent.EXTRA_STREAM)?.let { extraUris.add(it.toString()) }
        @Suppress("DEPRECATION")
        intent.getParcelableArrayListExtra<Uri>(Intent.EXTRA_STREAM)?.forEach {
            extraUris.add(it.toString())
        }
        return mergeUris(intent.data?.toString(), clipUris, extraUris).map(Uri::parse)
    }

    /**
     * The merge behind [collectUris], free of Android types so the rule is
     * testable on a plain JVM: `data` first (the only carrier of a single SAF
     * pick), then ClipData, then the legacy extra; one URI repeated across
     * carriers counts once and the batch cap applies to the merged list.
     */
    fun mergeUris(dataUri: String?, clipUris: List<String>, extraUris: List<String>): List<String> {
        val merged = LinkedHashSet<String>()
        dataUri?.let(merged::add)
        clipUris.forEach(merged::add)
        extraUris.forEach(merged::add)
        return merged.take(AudioIntake.MAX_BATCH_ITEMS)
    }

    private fun ensureDirectory(directory: File): File {
        if (!directory.isDirectory && !directory.mkdirs()) {
            throw IOException("cannot create ${directory.name}")
        }
        return directory
    }

    private fun uniqueDirectory(parent: File, desiredName: String): File =
        File(parent, AudioIntake.uniqueName(desiredName) { File(parent, it).exists() })
}