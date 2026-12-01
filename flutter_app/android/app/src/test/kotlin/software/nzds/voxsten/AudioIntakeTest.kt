package software.nzds.voxsten

import java.io.ByteArrayInputStream
import java.io.ByteArrayOutputStream
import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertNotNull
import org.junit.Assert.assertTrue
import org.junit.Test

/**
 * Behaviour of the pure import rules that guard untrusted media input.
 *
 * These tests cover the decisions the Android host makes before it touches the
 * filesystem: which MIME types / extensions are acceptable, how a
 * caller-supplied name is reduced to a safe file name, how name collisions are
 * resolved, and how the byte budget bounds a copy.
 */
class AudioIntakeTest {
    @Test
    fun acceptsAudioAndVideoMimeTypes() {
        assertTrue(AudioIntake.acceptsMimeType("audio/mpeg", null))
        assertTrue(AudioIntake.acceptsMimeType("video/mp4", null))
        assertTrue(AudioIntake.acceptsMimeType("AUDIO/OGG", "clip.ogg"))
    }

    @Test
    fun rejectsNonMediaMimeTypes() {
        assertFalse(AudioIntake.acceptsMimeType("image/png", "photo.png"))
        assertFalse(AudioIntake.acceptsMimeType("text/plain", "notes.txt"))
        assertFalse(AudioIntake.acceptsMimeType("application/pdf", "report.pdf"))
    }

    @Test
    fun fallsBackToKnownExtensionWhenProviderDeclaresNoMediaType() {
        assertTrue(AudioIntake.acceptsMimeType("application/octet-stream", "voice memo.m4a"))
        assertTrue(AudioIntake.acceptsMimeType(null, "clip.WAV"))
        assertTrue(AudioIntake.acceptsMimeType("*/*", "record.opus"))
    }

    @Test
    fun rejectsUnknownFilesWhenNoMimeTypeIsDeclared() {
        assertFalse(AudioIntake.acceptsMimeType("application/octet-stream", "archive.zip"))
        assertFalse(AudioIntake.acceptsMimeType(null, "notes.txt"))
        assertFalse(AudioIntake.acceptsMimeType(null, null))
        assertFalse(AudioIntake.acceptsMimeType("", ""))
    }

    @Test
    fun stripsDirectoryComponentsAndControlCharactersFromNames() {
        assertEquals("passwd", AudioIntake.sanitizeFileName("../../etc/passwd"))
        assertEquals("passwd", AudioIntake.sanitizeFileName("..\\..\\windows\\passwd"))
        assertEquals("shout.wav", AudioIntake.sanitizeFileName("shout\u0000.wav"))
        assertEquals("clip.mp3", AudioIntake.sanitizeFileName("  clip.mp3  "))
    }

    @Test
    fun refusesEmptyOrRelativeNames() {
        assertEquals("import", AudioIntake.sanitizeFileName(null))
        assertEquals("import", AudioIntake.sanitizeFileName(""))
        assertEquals("import", AudioIntake.sanitizeFileName("   "))
        assertEquals("import", AudioIntake.sanitizeFileName("."))
        assertEquals("import", AudioIntake.sanitizeFileName(".."))
    }

    @Test
    fun keepsExtensionWhenTruncatingLongNames() {
        val longName = "a".repeat(400) + ".m4a"
        val sanitized = AudioIntake.sanitizeFileName(longName)
        assertTrue(sanitized.length <= AudioIntake.MAX_FILE_NAME_LENGTH)
        assertTrue(sanitized.endsWith(".m4a"))
    }

    @Test
    fun resolvesNameCollisionsWithoutLosingExtension() {
        val taken = setOf("rec.m4a", "rec-1.m4a")
        assertEquals("rec-2.m4a", AudioIntake.uniqueName("rec.m4a") { it in taken })
    }

    @Test
    fun keepsFirstFreeNameWhenNothingIsTaken() {
        assertEquals("rec.m4a", AudioIntake.uniqueName("rec.m4a") { false })
    }

    @Test
    fun boundsSingleImportByByteBudget() {
        assertTrue(AudioIntake.withinByteBudget(0))
        assertTrue(AudioIntake.withinByteBudget(AudioIntake.MAX_IMPORT_BYTES))
        assertFalse(AudioIntake.withinByteBudget(AudioIntake.MAX_IMPORT_BYTES + 1))
        assertFalse(AudioIntake.withinByteBudget(-1))
    }

    @Test
    fun boundsBatchSize() {
        assertTrue(AudioIntake.withinBatchLimit(0))
        assertTrue(AudioIntake.withinBatchLimit(AudioIntake.MAX_BATCH_ITEMS))
        assertFalse(AudioIntake.withinBatchLimit(AudioIntake.MAX_BATCH_ITEMS + 1))
    }

    @Test
    fun buildsOpaqueUniqueImportDirectoryNames() {
        val name = AudioIntake.importDirName(1_700_000_000_000L, "3f9a1c2b")
        assertEquals("1700000000000-3f9a1c2b", name)
    }

    @Test
    fun boundedCopyStopsAtBudgetAndReportsBytesWritten() {
        val source = "0123456789".toByteArray()
        val sink = ByteArrayOutputStream()
        val written = BoundedCopy.copy(ByteArrayInputStream(source), sink, 10)
        assertEquals(10L, written)
        assertEquals("0123456789", sink.toString("UTF-8"))
    }

    @Test
    fun boundedCopyRejectsStreamLargerThanBudget() {
        val source = "0123456789".toByteArray()
        val sink = ByteArrayOutputStream()
        try {
            BoundedCopy.copy(ByteArrayInputStream(source), sink, 5)
            throw AssertionError("expected ImportTooLargeException")
        } catch (expected: ImportTooLargeException) {
            assertNotNull(expected.message)
        }
        assertFalse("partial bytes must not be reported as a success", sink.size() > 5)
    }
}