package software.nzds.voxsten

import android.content.res.AssetManager
import java.io.File
import java.io.FileOutputStream
import java.io.IOException
import java.io.InputStream
import java.security.SecureRandom
import java.util.concurrent.locks.ReentrantLock
import kotlin.concurrent.withLock

/**
 * Stages the APK's bundled Essential model seed into app-private storage.
 *
 * The Rust host only installs a seed it was handed explicitly, and it verifies
 * every byte against the pinned catalogue before anything is marked ready. This
 * helper is the Android half of that handshake: it copies
 * `assets/models/essential` out of the read-only APK into
 * `<filesDir>/models/essential` and never touches the network. The Rust side
 * derives the very same path from its `files_dir` argument, so the C ABI does
 * not have to carry a second location.
 *
 * Contract:
 * - Process-wide serialised. `stage` holds one lock across cleanup, copy and
 *   publication, so two `HostChannel`s (e.g. after an Activity recreation) can
 *   never copy into, or clean up, each other's staging tree.
 * - A publish is all-or-nothing. Every entry is streamed into a sibling staging
 *   directory, flushed to disk with `fsync`, and only then is the directory
 *   renamed onto the destination, so a killed process can never leave a
 *   half-copied generation that looks complete.
 * - The manifest is the commit marker. A replacement directory is installed
 *   first, but it only becomes the authoritative seed when a fully flushed
 *   manifest naming it is renamed into place last. A failure before that
 *   commit rolls the previous generation back, so a failed publish never
 *   leaves a replacement the manifest does not describe.
 * - Replacement is recoverable. An existing generation is renamed aside (never
 *   deleted) before the new one is published. A crash leaves a pending marker
 *   naming the attempt plus the prepared manifest; on the next launch the
 *   attempt is confirmed against the committed manifest before any backup is
 *   dropped, and an uncommitted replacement is discarded and the backup
 *   restored. An interrupted publish therefore cannot cost the last completed
 *   seed, even when every file keeps its name and byte count.
 * - Idempotent. A `.essential-manifest` beside the seed directory records the
 *   generation identity and the published name/byte-count pairs; a repeat call
 *   for the same identity that finds matching file sizes answers `present`
 *   without copying. A changed generation is republished even when every file
 *   keeps its name and byte count.
 * - A build without the asset directory stages nothing and is not an error.
 *   No-weights and test builds stay viable, and the Rust host keeps its
 *   pre-seed behaviour instead of failing.
 */
object EssentialAssets {
    /** Directory inside the APK's assets that carries the bundled seed. */
    const val ASSET_DIRECTORY = "models/essential"

    /** Seed directory, relative to the app-private `filesDir`. */
    const val SEED_DIRECTORY = "models/essential"

    internal const val MANIFEST_NAME = ".essential-manifest"
    internal const val MANIFEST_PARTIAL_NAME = ".essential-manifest.part"
    internal const val PUBLISH_PENDING_NAME = ".essential-publish-pending"
    internal const val STAGING_PREFIX = ".essential-staging-"
    private const val BACKUP_SUFFIX = ".previous"
    private const val TOKEN_BYTES = 8
    private const val IDENTITY_HEADER = "identity\t"
    private const val ATTEMPT_HEADER = "attempt\t"

    private val random = SecureRandom()

    /**
     * One lock for the whole object. `EssentialAssets` is a process-wide
     * singleton, so this serialises every staging attempt across every
     * `HostChannel` in the process: cleanup, copy and publication can never
     * interleave between two callers.
     */
    private val stageLock = ReentrantLock()

    /**
     * Filesystem rename, expressed as a seam so the failure path (a full disk, a
     * locked directory) can be exercised without a real unmovable directory.
     */
    internal var mover: (File, File) -> Boolean = { from, to -> from.renameTo(to) }

    /** Read-only view of the packaged assets, so the copy logic is testable off-device. */
    interface Source {
        fun list(directory: String): List<String>

        fun open(path: String): InputStream

        /**
         * Stable identity of the generation this source carries (for the APK: its
         * version token). A change here means the bundled seed was rebuilt, so an
         * installed copy must be replaced even if every file keeps its name and
         * byte count. The Rust host still verifies the exact bytes.
         */
        fun identity(): String
    }

    /** The real [Source]: an `AssetManager` opened with streaming access. */
    class AssetSource(
        private val assets: AssetManager,
        private val generationId: String = "unknown",
    ) : Source {
        override fun list(directory: String): List<String> =
            assets.list(directory)?.toList().orEmpty()

        override fun open(path: String): InputStream =
            assets.open(path, AssetManager.ACCESS_STREAMING)

        override fun identity(): String = generationId
    }

    /**
     * Result of one staging attempt.
     *
     * [seedDir] is null only when the APK shipped no asset directory. [bytes] is
     * the authoritative size of what was copied, or the verified size of what
     * an earlier run published.
     */
    data class Staged(val seedDir: File?, val fileCount: Int, val bytes: Long, val copied: Boolean) {
        val status: String
            get() = when {
                seedDir == null -> "absent"
                copied -> "installed"
                else -> "present"
            }
    }

    /**
     * Publishes the bundled seed under `filesDir` and describes the outcome.
     *
     * @throws IOException when a bundled entry cannot be read, the staging tree
     *         cannot be created, or the published generation cannot be replaced.
     */
    fun stage(source: Source, filesDir: File): Staged =
        stageLock.withLock {
            val names = source.list(ASSET_DIRECTORY).filter { it.isNotBlank() }.sorted()
            val destination = File(filesDir, SEED_DIRECTORY)
            val parent = destination.parentFile ?: throw IOException("seed directory has no parent")
            val manifest = File(parent, MANIFEST_NAME)
            val backup = File(parent, destination.name + BACKUP_SUFFIX)

            // Fold back any generation a crashed publish left aside before doing
            // anything else, whether or not this build still ships a seed.
            recoverInterruptedPublish(destination, backup, manifest)

            if (names.isEmpty()) {
                return@withLock Staged(seedDir = null, fileCount = 0, bytes = 0, copied = false)
            }
            if (names.any { !isPlainFileName(it) }) {
                throw IOException("bundled seed contains an unexpected entry")
            }

            val identity = source.identity()
            publishedTotal(manifest, destination, names, identity)?.let { total ->
                return@withLock Staged(destination, names.size, total, copied = false)
            }

            if (!parent.isDirectory && !parent.mkdirs()) {
                throw IOException("models directory unavailable")
            }
            // The destination is ours, but a symlinked directory would redirect
            // the copy outside app-private storage; refuse instead of following it.
            if (destination.exists() && destination.canonicalFile.parentFile != parent.canonicalFile) {
                throw IOException("seed directory is not a plain directory")
            }

            discardStaleStaging(parent)
            val staging = File(parent, STAGING_PREFIX + token())
            if (!staging.mkdirs()) throw IOException("staging directory unavailable")

            val copied = mutableListOf<Pair<String, Long>>()
            try {
                names.forEach { name ->
                    val target = File(staging, name)
                    FileOutputStream(target).use { sink ->
                        source.open("$ASSET_DIRECTORY/$name").use { input ->
                            // Streaming, bounded buffer: the copies are large and
                            // the APK is the only source, so nothing is buffered whole.
                            BoundedCopy.copy(input, sink, Long.MAX_VALUE)
                        }
                        // Durability before publish: the manifest below only
                        // exists if every file it names was flushed to disk first.
                        sink.fd.sync()
                    }
                    copied += name to target.length()
                }
                publish(staging, destination, backup, manifest, identity, copied)
            } finally {
                if (staging.exists()) staging.deleteRecursively()
            }

            Staged(destination, copied.size, copied.sumOf { it.second }, copied = true)
        }

    /**
     * Swaps the copied [staging] into [destination] and commits it by publishing
     * [manifest].
     *
     * The order is deliberate:
     *
     * 1. A pending marker naming this attempt is flushed first, so a crash can
     *    always tell an in-flight publication from a finished one.
     * 2. The new manifest is flushed as `MANIFEST_PARTIAL_NAME` but does not
     *    become authoritative yet.
     * 3. The old generation is renamed aside, never deleted.
     * 4. The new generation is renamed in.
     * 5. The partial manifest is renamed into place: this is the commit point.
     *
     * A failure before commit deletes the replacement, restores the backup and
     * clears every publication artefact, so the last completed seed survives
     * even when the manifest names the same files with the same sizes.
     */
    private fun publish(
        staging: File,
        destination: File,
        backup: File,
        manifest: File,
        identity: String,
        entries: List<Pair<String, Long>>,
    ) {
        val pending = File(manifest.parentFile, PUBLISH_PENDING_NAME)
        val partial = File(manifest.parentFile, MANIFEST_PARTIAL_NAME)
        val attempt = token()
        writePendingMarker(pending, attempt)

        var setAside = false
        var installed = false
        try {
            writeManifestPartial(manifest, identity, attempt, entries)
            if (destination.exists()) {
                if (backup.exists() && !backup.deleteRecursively()) {
                    throw IOException("cannot clear previous seed backup")
                }
                if (!mover(destination, backup)) {
                    throw IOException("cannot set aside seed directory")
                }
                setAside = true
            }
            if (!mover(staging, destination)) {
                throw IOException("cannot publish seed directory")
            }
            installed = true
            if (!mover(partial, manifest)) {
                throw IOException("cannot publish seed manifest")
            }
            // Commit point reached: only cleanup of the superseded generation
            // and the in-flight marker follows.
            if (setAside && backup.exists()) backup.deleteRecursively()
            pending.delete()
        } catch (failure: Throwable) {
            rollBack(destination, backup, partial, pending, setAside, installed, failure)
            throw failure
        }
    }

    /**
     * Undoes a publication that failed before its manifest commit. The backup
     * (when one exists) is the last completed seed and is moved back; the
     * uncommitted replacement is removed so nothing can mistake it for the
     * published generation. If the restore itself fails, the marker and the
     * backup are kept for recovery on the next launch instead of being dropped.
     */
    private fun rollBack(
        destination: File,
        backup: File,
        partial: File,
        pending: File,
        setAside: Boolean,
        installed: Boolean,
        failure: Throwable,
    ) {
        var restored = true
        if (installed && destination.exists() && !destination.deleteRecursively()) {
            restored = false
        }
        if (setAside && restored && !mover(backup, destination)) {
            restored = false
        }
        partial.delete()
        if (restored) {
            pending.delete()
        } else {
            failure.addSuppressed(IOException("previous seed left in place for recovery"))
        }
    }

    /**
     * Resolves a publication a crash interrupted before [stage] returns.
     *
     * With a pending marker, the attempt it names is confirmed against the
     * committed manifest and the files on disk. Only a confirmed commit drops
     * the backup; an unconfirmed replacement is discarded and the backup is
     * moved back, because the manifest still names the previous generation. A
     * marker without a backup means no generation was replaced: the destination
     * is left for the normal staging rules.
     *
     * Without a marker, a leftover backup is dropped only when the destination
     * verifiably matches its manifest. Anything unverifiable prefers the
     * backup, which is known to be complete.
     */
    private fun recoverInterruptedPublish(destination: File, backup: File, manifest: File) {
        val pending = File(manifest.parentFile, PUBLISH_PENDING_NAME)
        val partial = File(manifest.parentFile, MANIFEST_PARTIAL_NAME)
        if (pending.exists()) {
            val attempt = readMarker(pending)
            val publication = if (attempt == null) null else readManifest(manifest)
            if (attempt != null &&
                publication != null &&
                publication.attempt == attempt &&
                destinationMatches(destination, publication.entries)
            ) {
                // The replacement committed before the crash; the backup is the
                // superseded generation and only cleanup was interrupted.
                if (backup.exists()) backup.deleteRecursively()
                partial.delete()
                pending.delete()
                return
            }
            if (backup.exists()) {
                // The swap started: the destination, if present, is the
                // uncommitted replacement. Put back the seed the manifest names.
                if (destination.exists() && !destination.deleteRecursively()) {
                    throw IOException("cannot discard uncommitted seed directory")
                }
                if (!mover(backup, destination)) {
                    throw IOException("cannot recover previous seed directory")
                }
            }
            // Without a backup nothing was replaced; keep what is in place and
            // let the normal staging rules decide.
            partial.delete()
            pending.delete()
            return
        }

        pending.delete() // a torn marker from an interrupted write is not a transaction
        partial.delete()
        if (!backup.exists()) return
        val publication = readManifest(manifest)
        if (publication != null && destinationMatches(destination, publication.entries)) {
            backup.deleteRecursively()
            return
        }
        if (destination.exists() && !destination.deleteRecursively()) {
            throw IOException("cannot recover previous seed directory")
        }
        if (!mover(backup, destination)) {
            throw IOException("cannot recover previous seed directory")
        }
    }

    /**
     * Total size of an already-published generation, or null when the manifest
     * is missing, records a different generation [identity], names a different
     * set, or no longer matches the files on disk.
     */
    private fun publishedTotal(
        manifest: File,
        destination: File,
        names: List<String>,
        identity: String,
    ): Long? {
        val publication = readManifest(manifest) ?: return null
        if (publication.identity != identity) return null
        if (publication.entries.size != names.size) return null
        if (publication.entries.map { it.first }.sorted() != names) return null
        if (!destinationMatches(destination, publication.entries)) return null
        return publication.entries.sumOf { it.second }
    }

    /** The generation a manifest describes, including the attempt that wrote it. */
    private data class Publication(
        val identity: String,
        val attempt: String?,
        val entries: List<Pair<String, Long>>,
    )

    /**
     * Reads a publication record. Manifests written by earlier builds have no
     * attempt line; [Publication.attempt] is then null and the record can never
     * confirm an in-flight attempt, but it is still valid as a generation
     * description.
     */
    private fun readManifest(manifest: File): Publication? {
        if (!manifest.isFile) return null
        val lines =
            try {
                manifest.readLines(Charsets.UTF_8)
            } catch (_: IOException) {
                return null
            }
        val header = lines.firstOrNull() ?: return null
        if (!header.startsWith(IDENTITY_HEADER)) return null
        var attempt: String? = null
        val entries = mutableListOf<Pair<String, Long>>()
        for (line in lines.drop(1)) {
            if (line.isBlank()) continue
            if (attempt == null && line.startsWith(ATTEMPT_HEADER)) {
                attempt = line.substring(ATTEMPT_HEADER.length).ifBlank { null }
                continue
            }
            val tab = line.indexOf('\t')
            if (tab <= 0) return null
            val bytes = line.substring(tab + 1).toLongOrNull() ?: return null
            entries += line.substring(0, tab) to bytes
        }
        return Publication(header.substring(IDENTITY_HEADER.length), attempt, entries)
    }

    /**
     * True when [destination] holds exactly the [entries] a manifest names.
     * Byte counts are compared, not contents: Rust verifies the bytes against
     * the pinned catalogue before the seed is used.
     */
    private fun destinationMatches(destination: File, entries: List<Pair<String, Long>>): Boolean {
        if (!destination.isDirectory) return false
        val present =
            destination.listFiles()?.filter { it.isFile }?.map { it.name }?.sorted()
                ?: return false
        if (present != entries.map { it.first }.sorted()) return false
        return entries.all { (name, bytes) -> File(destination, name).length() == bytes }
    }

    /**
     * Flushes the manifest that will commit the generation being published. It
     * is written beside the live manifest and only renamed over it at the commit
     * point, so a half-written file can never be read as the published record.
     */
    private fun writeManifestPartial(
        manifest: File,
        identity: String,
        attempt: String,
        entries: List<Pair<String, Long>>,
    ) {
        val partial = File(manifest.parentFile, MANIFEST_PARTIAL_NAME)
        FileOutputStream(partial).use { out ->
            out.write("$IDENTITY_HEADER$identity\n".toByteArray(Charsets.UTF_8))
            out.write("$ATTEMPT_HEADER$attempt\n".toByteArray(Charsets.UTF_8))
            entries.forEach { (name, bytes) -> out.write("$name\t$bytes\n".toByteArray(Charsets.UTF_8)) }
            out.fd.sync()
        }
    }

    /** Flushes the marker that identifies the publication attempt being made. */
    private fun writePendingMarker(pending: File, attempt: String) {
        FileOutputStream(pending).use { out ->
            out.write("$ATTEMPT_HEADER$attempt\n".toByteArray(Charsets.UTF_8))
            out.fd.sync()
        }
    }

    private fun readMarker(marker: File): String? =
        try {
            marker
                .readLines(Charsets.UTF_8)
                .firstOrNull()
                ?.takeIf { it.startsWith(ATTEMPT_HEADER) }
                ?.substring(ATTEMPT_HEADER.length)
                ?.ifBlank { null }
        } catch (_: IOException) {
            null
        }

    /** Drops staging trees left by an interrupted earlier attempt. */
    private fun discardStaleStaging(parent: File) {
        val stale = parent.listFiles { file -> file.name.startsWith(STAGING_PREFIX) } ?: return
        stale.forEach { it.deleteRecursively() }
    }

    private fun isPlainFileName(name: String): Boolean =
        name != "." &&
            name != ".." &&
            !name.contains('/') &&
            !name.contains('\\') &&
            !name.contains('\u0000')

    private fun token(): String {
        val bytes = ByteArray(TOKEN_BYTES).also(random::nextBytes)
        return bytes.joinToString("") { "%02x".format(it) }
    }
}
