package software.nzds.voxsten

import org.junit.Assert.assertEquals
import org.junit.Assert.assertTrue
import org.junit.Test

/**
 * Behaviour of the URI merge that feeds every import path.
 *
 * The Android framework classes (Intent, ClipData, Uri) are stubs on a plain
 * JVM, so the decision itself lives in [ShareInbox.mergeUris] over strings and
 * is exercised here the way the picker and share paths call it: a single
 * SAF document arrives in `Intent.data`, a multi-select in ClipData, and
 * legacy senders in EXTRA_STREAM.
 */
class ShareInboxUriTest {
    @Test
    fun singleDocumentPickArrivesThroughData() {
        val merged = ShareInbox.mergeUris("content://docs/one.m4a", emptyList(), emptyList())
        assertEquals(listOf("content://docs/one.m4a"), merged)
    }

    @Test
    fun keepsDataFirstAndCollapsesTheSameUriFromEverySource() {
        val merged =
            ShareInbox.mergeUris(
                "content://docs/one.m4a",
                listOf("content://docs/one.m4a", "content://docs/two.wav"),
                listOf("content://docs/two.wav", "content://docs/three.mp3"),
            )
        assertEquals(
            listOf(
                "content://docs/one.m4a",
                "content://docs/two.wav",
                "content://docs/three.mp3",
            ),
            merged,
        )
    }

    @Test
    fun legacyExtraStreamStillSurvivesWithoutDataOrClip() {
        val merged = ShareInbox.mergeUris(null, emptyList(), listOf("content://share/clip.mp3"))
        assertEquals(listOf("content://share/clip.mp3"), merged)
    }

    @Test
    fun capsEverySourceTogetherAtTheBatchLimit() {
        val many = (1..AudioIntake.MAX_BATCH_ITEMS + 4).map { "content://docs/$it.m4a" }
        val merged = ShareInbox.mergeUris("content://docs/data.m4a", many, many)
        assertEquals(AudioIntake.MAX_BATCH_ITEMS, merged.size)
        assertEquals("content://docs/data.m4a", merged.first())
    }

    @Test
    fun emptyIntentCarriesNothing() {
        assertTrue(ShareInbox.mergeUris(null, emptyList(), emptyList()).isEmpty())
    }
}