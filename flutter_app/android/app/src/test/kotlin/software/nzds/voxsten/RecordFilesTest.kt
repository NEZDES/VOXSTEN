package software.nzds.voxsten

import java.io.File
import org.junit.Assert.assertArrayEquals
import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertNotEquals
import org.junit.Assert.assertNull
import org.junit.Assert.assertTrue
import org.junit.Rule
import org.junit.Test
import org.junit.rules.TemporaryFolder

/**
 * Naming rules for microphone takes, and the move that publishes one.
 *
 * The scratch file and the committed file differ only by the `.part` marker, so
 * finalisation never renames user-visible text, and no name can escape the
 * app-private directory. Publishing is all-or-nothing: the library either holds
 * the whole take or no take at all, and a failed move keeps the scratch copy so
 * the audio is never lost.
 */
class RecordFilesTest {
    @get:Rule val temporary = TemporaryFolder()

    @Test
    fun scratchAndCommittedNamesShareOneStem() {
        val temp = RecordFiles.tempName(1_700_000_000_000L, "a1b2c3d4e5f60708")
        val committed = RecordFiles.committedName(1_700_000_000_000L, "a1b2c3d4e5f60708")

        assertEquals("take-1700000000000-a1b2c3d4e5f60708.part.wav", temp)
        assertEquals("take-1700000000000-a1b2c3d4e5f60708.wav", committed)
        assertEquals(committed, RecordFiles.committedNameFor(temp))
    }

    @Test
    fun namesContainNoPathSeparatorsOrTraversal() {
        val temp = RecordFiles.tempName(42L, "deadbeef")

        assertTrue(temp.startsWith(RecordFiles.FILE_PREFIX))
        assertTrue(temp.endsWith(RecordFiles.FILE_SUFFIX))
        assertTrue(!temp.contains('/'))
        assertTrue(!temp.contains('\\'))
        assertTrue(!temp.contains(".."))
    }

    @Test
    fun differentTakesGetDifferentNames() {
        val first = RecordFiles.tempName(1_700_000_000_000L, "aaaaaaaaaaaaaaaa")
        val second = RecordFiles.tempName(1_700_000_000_001L, "aaaaaaaaaaaaaaaa")

        assertNotEquals(first, second)
    }

    @Test
    fun committedNameIsOnlyDerivedFromARealScratchTake() {
        assertNull(RecordFiles.committedNameFor("take-1.wav"))
        assertNull(RecordFiles.committedNameFor("take-1.part.wav/../escape.part.wav"))
        assertNull(RecordFiles.committedNameFor("import.part.wav"))
    }

    @Test
    fun commitMovesTheWholeTakeIntoTheLibrary() {
        val take = scratchTake()
        val payload = take.readBytes()
        val library = libraryDirectory()
        val name = RecordFiles.committedNameFor(take.name)!!

        assertEquals(RecordFiles.CommitResult.Committed, RecordFiles.commit(take, library, name))

        val committed = File(library, name)
        assertTrue(committed.isFile)
        assertArrayEquals(payload, committed.readBytes())
        assertFalse(take.exists())
    }

    @Test
    fun commitKeepsTheScratchTakeWhenTheLibraryCannotBeCreated() {
        val take = scratchTake()
        val blocked = libraryDirectory()
        blocked.parentFile.mkdirs()
        blocked.writeText("a file where the directory belongs")

        val outcome = RecordFiles.commit(take, blocked, RecordFiles.committedNameFor(take.name)!!)

        assertTrue(outcome is RecordFiles.CommitResult.Failed)
        assertTrue(take.isFile)
    }

    @Test
    fun commitNeverOverwritesAnExistingTake() {
        val take = scratchTake()
        val library = libraryDirectory()
        val name = RecordFiles.committedNameFor(take.name)!!
        library.mkdirs()
        val existing = File(library, name)
        existing.writeText("already published")

        val outcome = RecordFiles.commit(take, library, name)

        assertTrue(outcome is RecordFiles.CommitResult.Failed)
        assertEquals("already published", existing.readText())
        assertTrue(take.isFile)
    }

    @Test
    fun commitRejectsNamesThisHostNeverWrote() {
        val take = scratchTake()
        val library = libraryDirectory()

        val rejected =
            listOf("../escape.wav", "take-1.part.wav", "take-1", "", "take-1.commit")
                .associateWith { RecordFiles.commit(take, library, it) }

        rejected.forEach { (name, outcome) ->
            assertTrue("$name must be rejected", outcome is RecordFiles.CommitResult.Failed)
        }
        assertTrue(take.isFile)
        assertEquals(0, library.list()?.size ?: 0)
    }

    @Test
    fun stagedCopyReplacesAStalePartialAndPublishesTheWholeTake() {
        val take = scratchTake()
        val payload = take.readBytes()
        val library = libraryDirectory()
        library.mkdirs()
        val name = RecordFiles.committedNameFor(take.name)!!
        // A previous attempt died mid-copy and left a short, invalid WAV behind.
        File(library, name + RecordFiles.COMMIT_STAGING_SUFFIX).writeBytes(ByteArray(8))

        val outcome = RecordFiles.commitByCopy(take, library, name)

        assertEquals(RecordFiles.CommitResult.Committed, outcome)
        assertArrayEquals(payload, File(library, name).readBytes())
        assertFalse(File(library, name + RecordFiles.COMMIT_STAGING_SUFFIX).exists())
        assertFalse(take.exists())
    }

    @Test
    fun stagedCopyLeavesNoPartialWavWhenItCannotBeRenamed() {
        val take = scratchTake()
        val payload = take.readBytes()
        val library = libraryDirectory()
        library.mkdirs()
        val name = RecordFiles.committedNameFor(take.name)!!
        // Something already owns the final name and cannot be replaced.
        val occupied = File(library, name).apply { mkdirs() }
        File(occupied, "keep").writeText("not a take")

        val outcome = RecordFiles.commitByCopy(take, library, name)

        assertTrue(outcome is RecordFiles.CommitResult.Failed)
        assertFalse(File(library, name + RecordFiles.COMMIT_STAGING_SUFFIX).exists())
        assertArrayEquals(payload, take.readBytes())
        assertTrue(occupied.isDirectory)
    }

    @Test
    fun stagedCopyRejectsASourceThatIsNotAFile() {
        val library = libraryDirectory()
        library.mkdirs()
        val name = RecordFiles.committedName(1_700_000_000_000L, "a1b2c3d4e5f60708")
        val notATake = temporary.newFolder("not-a-take")

        val outcome = RecordFiles.commitByCopy(notATake, library, name)

        assertTrue(outcome is RecordFiles.CommitResult.Failed)
        assertFalse(File(library, name).exists())
        assertFalse(File(library, name + RecordFiles.COMMIT_STAGING_SUFFIX).exists())
        assertTrue(notATake.isDirectory)
    }

    private fun scratchTake(bytes: Int = 96): File {
        val scratch = temporary.newFolder("cache", RecordFiles.TEMP_DIR)
        return File(scratch, RecordFiles.tempName(1_700_000_000_000L, "a1b2c3d4e5f60708"))
            .apply { writeBytes(ByteArray(bytes) { (it % 251).toByte() }) }
    }

    private fun libraryDirectory(): File =
        File(temporary.root, "files/" + RecordFiles.COMMITTED_DIR)
}