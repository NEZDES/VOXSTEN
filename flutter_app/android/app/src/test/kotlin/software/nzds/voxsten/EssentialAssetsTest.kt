package software.nzds.voxsten

import java.io.ByteArrayInputStream
import java.io.File
import java.io.IOException
import java.io.InputStream
import java.nio.file.Files
import java.util.Collections
import java.util.concurrent.CountDownLatch
import java.util.concurrent.TimeUnit
import org.junit.After
import org.junit.Assert.assertArrayEquals
import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertNull
import org.junit.Assert.assertTrue
import org.junit.Assert.fail
import org.junit.Before
import org.junit.Test

/**
 * Behaviour of the APK-asset staging that feeds the Android offline seed.
 *
 * The real `AssetManager` is unavailable on a plain JVM, so the copy logic runs
 * against [FakeSource] through the same [EssentialAssets.Source] seam the app
 * uses. The rules proven here are the ones that matter to Rust: the seed
 * directory holds exactly the packaged entries, a publish is all-or-nothing,
 * concurrent callers cannot corrupt each other, a failed publish keeps the
 * generation it replaced, and a repeat call for the same generation copies
 * nothing. A changed APK generation is republished even when every file keeps
 * its old name and byte count.
 */
class EssentialAssetsTest {
    private lateinit var filesDir: File

    @Before
    fun createFilesDir() {
        filesDir = Files.createTempDirectory("voxsten-assets-").toFile()
        EssentialAssets.mover = { from, to -> from.renameTo(to) }
    }

    @After
    fun removeFilesDir() {
        EssentialAssets.mover = { from, to -> from.renameTo(to) }
        filesDir.deleteRecursively()
    }

    private fun seedDir(): File = File(filesDir, EssentialAssets.SEED_DIRECTORY)

    private fun backupDir(): File = File(File(filesDir, "models"), "essential.previous")

    private fun modelsDir(): File = File(filesDir, "models")

    private fun manifestFile(): File = File(modelsDir(), ".essential-manifest")

    private fun pendingFile(): File = File(modelsDir(), ".essential-publish-pending")

    private fun partialManifestFile(): File = File(modelsDir(), ".essential-manifest.part")

    private fun names(): List<String> =
        seedDir().listFiles()?.map { it.name }?.sorted().orEmpty()

    @Test
    fun absentAssetDirectoryStagesNothing() {
        val staged = EssentialAssets.stage(FakeSource(emptyMap()), filesDir)

        assertEquals("absent", staged.status)
        assertNull(staged.seedDir)
        assertEquals(0, staged.fileCount)
        assertEquals(0L, staged.bytes)
        assertFalse("no-weights builds must not create a seed tree", File(filesDir, "models").exists())
    }

    @Test
    fun copiesEveryBundledAssetIntoThePrivateSeedDirectory() {
        val weights = payload(200_000)
        val vocab = payload(64)
        val vad = payload(65_600)
        val source =
            FakeSource(
                mapOf(
                    "v3_e2e_ctc.int8.onnx" to weights,
                    "v3_e2e_ctc_vocab.txt" to vocab,
                    "silero_vad.onnx" to vad,
                ),
            )

        val staged = EssentialAssets.stage(source, filesDir)

        assertEquals("installed", staged.status)
        assertTrue(staged.copied)
        assertEquals(3, staged.fileCount)
        assertEquals((weights.size + vocab.size + vad.size).toLong(), staged.bytes)
        assertEquals(seedDir().canonicalFile, staged.seedDir?.canonicalFile)
        assertArrayEquals(weights, File(seedDir(), "v3_e2e_ctc.int8.onnx").readBytes())
        assertArrayEquals(vocab, File(seedDir(), "v3_e2e_ctc_vocab.txt").readBytes())
        assertArrayEquals(vad, File(seedDir(), "silero_vad.onnx").readBytes())
        // Exactly the packaged entries: Rust treats the directory as its source
        // root and must not find anything else there.
        assertEquals(
            listOf("silero_vad.onnx", "v3_e2e_ctc.int8.onnx", "v3_e2e_ctc_vocab.txt"),
            names(),
        )
    }

    @Test
    fun repeatCallWithMatchingManifestCopiesNothing() {
        val first = FakeSource(mapOf("v3_e2e_ctc_vocab.txt" to payload(32)))
        assertEquals("installed", EssentialAssets.stage(first, filesDir).status)

        // The same generation is redeclared; the second call must answer
        // `present` without opening a single bundled asset.
        val second = FakeSource(mapOf("v3_e2e_ctc_vocab.txt" to payload(32, seed = 7)))
        val staged = EssentialAssets.stage(second, filesDir)

        assertEquals("present", staged.status)
        assertFalse(staged.copied)
        assertEquals(32L, staged.bytes)
        assertEquals("a matching generation must not be re-read", 0, second.opens)
        assertArrayEquals(payload(32), File(seedDir(), "v3_e2e_ctc_vocab.txt").readBytes())
    }

    @Test
    fun restagesWhenAPublishedFileNoLongerMatchesTheManifest() {
        val expected = payload(40)
        val source = FakeSource(mapOf("v3_e2e_ctc_vocab.txt" to expected))
        EssentialAssets.stage(source, filesDir)
        File(seedDir(), "v3_e2e_ctc_vocab.txt").writeBytes(payload(12))

        val staged = EssentialAssets.stage(source, filesDir)

        assertEquals("installed", staged.status)
        assertArrayEquals(expected, File(seedDir(), "v3_e2e_ctc_vocab.txt").readBytes())
    }

    @Test
    fun restagesWhenTheManifestNamesADifferentSet() {
        val vocab = payload(20)
        EssentialAssets.stage(FakeSource(mapOf("vocab-a.txt" to vocab)), filesDir)

        val staged =
            EssentialAssets.stage(
                FakeSource(mapOf("vocab-a.txt" to vocab, "vocab-b.txt" to payload(21))),
                filesDir,
            )

        assertEquals("installed", staged.status)
        assertEquals(2, staged.fileCount)
        assertEquals(listOf("vocab-a.txt", "vocab-b.txt"), names())
    }

    @Test
    fun republishesWhenTheGenerationIdentityChangesEvenWithSameShape() {
        val oldBytes = payload(64, seed = 1)
        val newBytes = payload(64, seed = 2) // same length, different content
        assertEquals(
            "installed",
            EssentialAssets.stage(
                FakeSource(mapOf("v3_e2e_ctc_vocab.txt" to oldBytes), identity = "apk:old"),
                filesDir,
            ).status,
        )

        val staged =
            EssentialAssets.stage(
                FakeSource(mapOf("v3_e2e_ctc_vocab.txt" to newBytes), identity = "apk:new"),
                filesDir,
            )

        assertEquals("a changed APK generation must be republished", "installed", staged.status)
        assertTrue(staged.copied)
        assertArrayEquals(newBytes, File(seedDir(), "v3_e2e_ctc_vocab.txt").readBytes())
    }

    @Test
    fun failedCopyPublishesNothingAndKeepsThePreviousGeneration() {
        val expected = payload(48)
        EssentialAssets.stage(FakeSource(mapOf("silero_vad.onnx" to expected)), filesDir)

        val failing =
            FakeSource(mapOf("silero_vad.onnx" to expected, "v3_e2e_ctc.int8.onnx" to payload(96)))
                .apply { failOn = "v3_e2e_ctc.int8.onnx" }
        try {
            EssentialAssets.stage(failing, filesDir)
            fail("a refused asset must stop the publish")
        } catch (_: IOException) {
            // expected
        }

        assertArrayEquals(expected, File(seedDir(), "silero_vad.onnx").readBytes())
        assertEquals(listOf("silero_vad.onnx"), names())
        assertNoStagingLeftovers()
    }

    @Test
    fun failedPublishRestoresThePreviousGeneration() {
        val previous = payload(72, seed = 9)
        assertEquals(
            "installed",
            EssentialAssets.stage(FakeSource(mapOf("silero_vad.onnx" to previous)), filesDir).status,
        )

        // Make only the staging -> destination move fail, as a full disk or a
        // locked directory would. The generation already in place must come
        // back rather than be lost with the failed replacement.
        EssentialAssets.mover = { from, to ->
            if (from.name.startsWith(EssentialAssets.STAGING_PREFIX)) false else from.renameTo(to)
        }
        try {
            EssentialAssets.stage(
                FakeSource(mapOf("silero_vad.onnx" to payload(64, seed = 10)), identity = "gen-2"),
                filesDir,
            )
            fail("a failed publish must surface")
        } catch (_: IOException) {
            // expected
        } finally {
            EssentialAssets.mover = { from, to -> from.renameTo(to) }
        }

        assertArrayEquals(previous, File(seedDir(), "silero_vad.onnx").readBytes())
        assertEquals(listOf("silero_vad.onnx"), names())
        assertFalse("the superseded generation must be folded back", backupDir().exists())
        assertNoStagingLeftovers()
    }

    @Test
    fun failedManifestPublicationRollsBackToThePreviousGeneration() {
        val previous = payload(72, seed = 9)
        assertEquals(
            "installed",
            EssentialAssets.stage(
                FakeSource(mapOf("silero_vad.onnx" to previous), identity = "gen-1"),
                filesDir,
            ).status,
        )

        // Same file name and byte count, new content: only the generation
        // identity differs. The manifest is the commit marker, so failing to
        // publish it must put the previous generation back instead of leaving
        // a replacement that the manifest never described.
        val replacement = payload(72, seed = 10)
        EssentialAssets.mover = { from, to ->
            if (from.name == ".essential-manifest.part") false else from.renameTo(to)
        }
        try {
            EssentialAssets.stage(
                FakeSource(mapOf("silero_vad.onnx" to replacement), identity = "gen-2"),
                filesDir,
            )
            fail("a manifest that cannot be published must fail the stage")
        } catch (_: IOException) {
            // expected
        } finally {
            EssentialAssets.mover = { from, to -> from.renameTo(to) }
        }

        assertArrayEquals(previous, File(seedDir(), "silero_vad.onnx").readBytes())
        assertEquals("the uncommitted replacement must not survive", listOf("silero_vad.onnx"), names())
        assertFalse("the replaced generation must be folded back", backupDir().exists())
        assertFalse("an in-flight publication marker must be cleared", pendingFile().exists())
        assertFalse("a torn manifest must not remain", partialManifestFile().exists())

        // The same replacement stays retryable once publishing works again.
        val staged =
            EssentialAssets.stage(
                FakeSource(mapOf("silero_vad.onnx" to replacement), identity = "gen-2"),
                filesDir,
            )
        assertEquals("installed", staged.status)
        assertArrayEquals(replacement, File(seedDir(), "silero_vad.onnx").readBytes())
        assertFalse(backupDir().exists())
        assertFalse(pendingFile().exists())
    }

    @Test
    fun repeatedManifestFailuresNeverLoseTheLastCompletedSeed() {
        val previous = payload(64, seed = 4)
        assertEquals(
            "installed",
            EssentialAssets.stage(
                FakeSource(mapOf("silero_vad.onnx" to previous), identity = "gen-1"),
                filesDir,
            ).status,
        )

        val replacement = payload(64, seed = 6)
        EssentialAssets.mover = { from, to ->
            if (from.name == ".essential-manifest.part") false else from.renameTo(to)
        }
        try {
            repeat(2) { attempt ->
                try {
                    EssentialAssets.stage(
                        FakeSource(mapOf("silero_vad.onnx" to replacement), identity = "gen-2"),
                        filesDir,
                    )
                    fail("manifest publication failure ${attempt + 1} must surface")
                } catch (_: IOException) {
                    // expected, twice in a row
                }
                assertArrayEquals(
                    "the last completed seed must survive failure ${attempt + 1}",
                    previous,
                    File(seedDir(), "silero_vad.onnx").readBytes(),
                )
                assertFalse(backupDir().exists())
                assertFalse(pendingFile().exists())
                assertFalse(partialManifestFile().exists())
            }
        } finally {
            EssentialAssets.mover = { from, to -> from.renameTo(to) }
        }

        val staged =
            EssentialAssets.stage(
                FakeSource(mapOf("silero_vad.onnx" to replacement), identity = "gen-3"),
                filesDir,
            )
        assertEquals("installed", staged.status)
        assertArrayEquals(replacement, File(seedDir(), "silero_vad.onnx").readBytes())
    }

    @Test
    fun recoveryRestoresBackupWhenTheReplacementNeverCommitted() {
        // Simulate a crash after the replacement was moved in but before the
        // manifest committed it. The replacement matches the previous
        // generation in name and byte count, so only the publication metadata
        // can tell them apart.
        val previous = payload(80, seed = 5)
        val replacement = payload(80, seed = 6)
        assertTrue(modelsDir().mkdirs())
        assertTrue(seedDir().mkdirs())
        File(seedDir(), "silero_vad.onnx").writeBytes(replacement)
        assertTrue(backupDir().mkdirs())
        File(backupDir(), "silero_vad.onnx").writeBytes(previous)
        writeManifest("gen-1", mapOf("silero_vad.onnx" to previous))
        writePendingMarker("attempt-gen-2")

        val staged = EssentialAssets.stage(FakeSource(emptyMap()), filesDir)

        assertEquals("absent", staged.status)
        assertArrayEquals(
            "the last completed seed must outlive an uncommitted replacement",
            previous,
            File(seedDir(), "silero_vad.onnx").readBytes(),
        )
        assertFalse("the restored backup must leave no copy behind", backupDir().exists())
        assertFalse(pendingFile().exists())
        assertFalse(partialManifestFile().exists())
    }

    @Test
    fun recoveryFoldsBackTheBackupOnlyAfterTheReplacementCommitted() {
        // A crash after the manifest commit but before cleanup: the pending
        // marker is still there, but the manifest names the installed
        // generation, so the backup is merely superseded.
        val previous = payload(80, seed = 5)
        val replacement = payload(80, seed = 6)
        assertTrue(modelsDir().mkdirs())
        assertTrue(seedDir().mkdirs())
        File(seedDir(), "silero_vad.onnx").writeBytes(replacement)
        assertTrue(backupDir().mkdirs())
        File(backupDir(), "silero_vad.onnx").writeBytes(previous)
        writeManifest("gen-2", mapOf("silero_vad.onnx" to replacement), attempt = "attempt-gen-2")
        writePendingMarker("attempt-gen-2")

        val staged = EssentialAssets.stage(FakeSource(emptyMap()), filesDir)

        assertEquals("absent", staged.status)
        assertArrayEquals(
            "a committed replacement must not be rolled back",
            replacement,
            File(seedDir(), "silero_vad.onnx").readBytes(),
        )
        assertFalse(backupDir().exists())
        assertFalse(pendingFile().exists())
    }

    @Test
    fun recoveryKeepsADestinationThatStillMatchesItsManifest() {
        // No marker: cleanup was interrupted after the commit. The destination
        // is verifiably the published generation, so the backup is dropped
        // rather than restored over it.
        val previous = payload(40, seed = 2)
        val published = payload(40, seed = 3)
        assertTrue(modelsDir().mkdirs())
        assertTrue(seedDir().mkdirs())
        File(seedDir(), "silero_vad.onnx").writeBytes(published)
        assertTrue(backupDir().mkdirs())
        File(backupDir(), "silero_vad.onnx").writeBytes(previous)
        writeManifest("gen-2", mapOf("silero_vad.onnx" to published), attempt = "attempt-1")

        val staged = EssentialAssets.stage(FakeSource(emptyMap()), filesDir)

        assertEquals("absent", staged.status)
        assertArrayEquals(published, File(seedDir(), "silero_vad.onnx").readBytes())
        assertFalse(backupDir().exists())
    }

    @Test
    fun aFailedRollbackKeepsTheBackupForTheNextLaunch() {
        val previous = payload(48, seed = 7)
        assertEquals(
            "installed",
            EssentialAssets.stage(
                FakeSource(mapOf("silero_vad.onnx" to previous), identity = "gen-1"),
                filesDir,
            ).status,
        )

        val replacement = payload(48, seed = 8)
        // Both the manifest commit and the immediate rollback fail: the live
        // seed directory is already gone, so only the backup and the marker can
        // carry the last completed generation to the next launch.
        EssentialAssets.mover = { from, to ->
            when (from.name) {
                ".essential-manifest.part", "essential.previous" -> false
                else -> from.renameTo(to)
            }
        }
        try {
            EssentialAssets.stage(
                FakeSource(mapOf("silero_vad.onnx" to replacement), identity = "gen-2"),
                filesDir,
            )
            fail("a manifest that cannot be published must fail the stage")
        } catch (_: IOException) {
            // expected
        } finally {
            EssentialAssets.mover = { from, to -> from.renameTo(to) }
        }

        assertFalse("the uncommitted replacement must be gone", seedDir().exists())
        assertTrue("the last completed seed must be kept for recovery", backupDir().exists())
        assertTrue("the recovery marker must be kept for recovery", pendingFile().exists())

        val staged = EssentialAssets.stage(FakeSource(emptyMap()), filesDir)

        assertEquals("absent", staged.status)
        assertArrayEquals(previous, File(seedDir(), "silero_vad.onnx").readBytes())
        assertFalse(backupDir().exists())
        assertFalse(pendingFile().exists())
    }

    @Test
    fun recoversGenerationLeftAsideByAnInterruptedPublish() {
        // Simulate a crash after the old generation was moved aside but before
        // the new one landed: the destination is gone and the backup holds the
        // last good generation (its manifest never became authoritative).
        val models = File(filesDir, "models")
        assertTrue(models.mkdirs())
        assertTrue(backupDir().mkdirs())
        val preserved = payload(80, seed = 5)
        File(backupDir(), "silero_vad.onnx").writeBytes(preserved)

        val failing =
            FakeSource(mapOf("silero_vad.onnx" to preserved, "v3_e2e_ctc.int8.onnx" to payload(96)))
                .apply { failOn = "v3_e2e_ctc.int8.onnx" }
        try {
            EssentialAssets.stage(failing, filesDir)
            fail("the recovered generation must be retried, not trusted as current")
        } catch (_: IOException) {
            // expected
        }

        assertArrayEquals(
            "an interrupted publish must recover the previous generation",
            preserved,
            File(seedDir(), "silero_vad.onnx").readBytes(),
        )
        assertFalse("the recovered backup must be folded back into place", backupDir().exists())
        assertNoStagingLeftovers()
    }

    @Test
    fun concurrentStagesPublishExactlyOneGeneration() {
        val weights = payload(4_096)
        val vocab = payload(128)
        val source =
            FakeSource(
                mapOf("v3_e2e_ctc.int8.onnx" to weights, "v3_e2e_ctc_vocab.txt" to vocab),
                perFileDelayMs = 20,
            )

        val threads = 8
        val start = CountDownLatch(1)
        val done = CountDownLatch(threads)
        val statuses = Collections.synchronizedList(mutableListOf<String>())
        val errors = Collections.synchronizedList(mutableListOf<Throwable>())
        repeat(threads) {
            Thread {
                start.await()
                try {
                    statuses.add(EssentialAssets.stage(source, filesDir).status)
                } catch (failure: Throwable) {
                    errors.add(failure)
                } finally {
                    done.countDown()
                }
            }.start()
        }
        start.countDown()
        assertTrue("concurrent stages did not finish in time", done.await(30, TimeUnit.SECONDS))

        assertTrue("concurrent stages must not fail: $errors", errors.isEmpty())
        assertEquals("exactly one writer publishes", 1, statuses.count { it == "installed" })
        assertEquals(threads, statuses.count { it == "installed" || it == "present" })
        assertArrayEquals(weights, File(seedDir(), "v3_e2e_ctc.int8.onnx").readBytes())
        assertArrayEquals(vocab, File(seedDir(), "v3_e2e_ctc_vocab.txt").readBytes())
        assertNoStagingLeftovers()
    }

    @Test
    fun refusesUnexpectedAssetNamesAndPublishesNothing() {
        val source = FakeSource(mapOf("../escape.onnx" to payload(8)))
        try {
            EssentialAssets.stage(source, filesDir)
            fail("an asset entry outside the packaged directory must be refused")
        } catch (_: IOException) {
            // expected
        }
        assertFalse(seedDir().exists())
    }

    @Test
    fun discardsStagingLeftByAnInterruptedAttempt() {
        val stale = File(File(filesDir, "models"), "${EssentialAssets.STAGING_PREFIX}deadbeef")
        assertTrue(stale.mkdirs())
        assertTrue(File(stale, "partial.bin").apply { writeBytes(payload(16)) }.exists())

        val staged =
            EssentialAssets.stage(FakeSource(mapOf("silero_vad.onnx" to payload(24))), filesDir)

        assertEquals("installed", staged.status)
        assertFalse("stale staging trees must not survive a publish", stale.exists())
        assertNoStagingLeftovers()
    }

    private fun assertNoStagingLeftovers() {
        val leftovers =
            File(filesDir, "models").listFiles { file ->
                file.name.startsWith(EssentialAssets.STAGING_PREFIX)
            }
        assertTrue("staging trees leaked: ${leftovers?.map { it.name }}", leftovers.isNullOrEmpty())
    }

    private fun payload(size: Int, seed: Int = 3): ByteArray =
        ByteArray(size) { index -> ((index * 31 + seed) % 251).toByte() }

    /**
     * Writes the on-disk publication record the staging rules consume. Kept as
     * a literal here so the tests pin the document format a crash recovery
     * depends on.
     */
    private fun writeManifest(
        identity: String,
        entries: Map<String, ByteArray>,
        attempt: String? = null,
    ) {
        val text =
            buildString {
                append("identity\t").append(identity).append('\n')
                if (attempt != null) append("attempt\t").append(attempt).append('\n')
                entries.forEach { (name, bytes) -> append(name).append('\t').append(bytes.size).append('\n') }
            }
        manifestFile().writeText(text, Charsets.UTF_8)
    }

    /** Writes the in-flight marker of a publication that was interrupted. */
    private fun writePendingMarker(attempt: String) {
        pendingFile().writeText("attempt\t$attempt\n", Charsets.UTF_8)
    }

    /** Asset seam over in-memory files, keyed by their packaged entry name. */
    private class FakeSource(
        private val entries: Map<String, ByteArray>,
        private val identity: String = "gen-1",
        private val perFileDelayMs: Int = 0,
    ) : EssentialAssets.Source {
        var failOn: String? = null
        var opens: Int = 0
            private set

        override fun list(directory: String): List<String> =
            if (directory == EssentialAssets.ASSET_DIRECTORY) {
                entries.keys.sorted()
            } else {
                emptyList()
            }

        override fun identity(): String = identity

        override fun open(path: String): InputStream {
            opens++
            if (perFileDelayMs > 0) Thread.sleep(perFileDelayMs.toLong())
            val name = path.removePrefix("${EssentialAssets.ASSET_DIRECTORY}/")
            if (name == failOn) throw IOException("asset unreadable")
            val bytes = entries[name] ?: throw IOException("missing asset $name")
            return ByteArrayInputStream(bytes)
        }
    }
}
