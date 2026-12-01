package software.nzds.voxsten

import org.junit.Assert.assertEquals
import org.junit.Assert.assertThrows
import org.junit.Test

/**
 * Byte-level contract of the WAV every microphone take produces.
 *
 * A take is only handed to the Dart queue once its header describes the real
 * payload, so these assertions pin the framing an importer or the recognition
 * pipeline relies on: canonical 44-byte PCM header, little-endian sizes, mono
 * 16 kHz/16-bit defaults and a ten-minute budget.
 */
class WavFormatTest {
    @Test
    fun headerIsCanonicalPcmWav() {
        val header = WavFormat.header(32_000L)

        assertEquals(WavFormat.HEADER_BYTES, header.size)
        assertEquals("RIFF", ascii(header, 0, 4))
        assertEquals("WAVE", ascii(header, 8, 4))
        assertEquals("fmt ", ascii(header, 12, 4))
        assertEquals("data", ascii(header, 36, 4))
    }

    @Test
    fun headerFieldsDescribeMono16kPcm() {
        val header = WavFormat.header(32_000L)

        assertEquals(36L + 32_000L, le32(header, 4)) // RIFF chunk size
        assertEquals(16L, le32(header, 16)) // fmt chunk size
        assertEquals(1, le16(header, 20)) // PCM
        assertEquals(1, le16(header, 22)) // mono
        assertEquals(16_000L, le32(header, 24)) // sample rate
        assertEquals(32_000L, le32(header, 28)) // byte rate
        assertEquals(2, le16(header, 32)) // block align
        assertEquals(16, le16(header, 34)) // bits per sample
        assertEquals(32_000L, le32(header, 40)) // data size
    }

    @Test
    fun emptyTakeIsStillAValidWav() {
        val header = WavFormat.header(0L)

        assertEquals(36L, le32(header, 4))
        assertEquals(0L, le32(header, 40))
    }

    @Test
    fun headerSupportsAnotherRateAndChannelCount() {
        val header = WavFormat.header(48_000L, sampleRateHz = 24_000, channels = 2, bitsPerSample = 16)

        assertEquals(2, le16(header, 22))
        assertEquals(24_000L, le32(header, 24))
        assertEquals(96_000L, le32(header, 28))
        assertEquals(4, le16(header, 32))
        assertEquals(48_000L, le32(header, 40))
    }

    @Test
    fun rejectsPayloadsThatCannotBeFramed() {
        assertThrows(IllegalArgumentException::class.java) { WavFormat.header(-2L) }
        assertThrows(IllegalArgumentException::class.java) { WavFormat.header(3L) }
        assertThrows(IllegalArgumentException::class.java) {
            WavFormat.header(2L, channels = 2, bitsPerSample = 16)
        }
        assertThrows(IllegalArgumentException::class.java) { WavFormat.header(0L, sampleRateHz = 0) }
    }

    @Test
    fun durationIsComputedFromFramesNotWallClock() {
        assertEquals(0L, WavFormat.durationMillis(0L))
        assertEquals(1_000L, WavFormat.durationMillis(32_000L))
        assertEquals(1_000L, WavFormat.durationMillis(32_001L))
        assertEquals(60_000L, WavFormat.durationMillis(1_920_000L))
    }

    @Test
    fun durationKeepsFractionalSecondsInsteadOfDroppingThem() {
        // A take shorter than a second must not report 0 ms: the queue sorts and
        // displays `durationMillis`, so dropping the fraction loses real audio.
        assertEquals(1L, WavFormat.durationMillis(32L))
        assertEquals(250L, WavFormat.durationMillis(8_000L))
        assertEquals(500L, WavFormat.durationMillis(16_000L))
        assertEquals(1_999L, WavFormat.durationMillis(63_968L))
    }

    @Test
    fun capIsTenMinutesOfFrameAlignedPayload() {
        assertEquals(600_000L, WavFormat.MAX_DURATION_MILLIS)
        assertEquals(19_200_000L, WavFormat.MAX_DATA_BYTES)
        assertEquals(19_200_000L, WavFormat.dataLimitBytes(WavFormat.MAX_DURATION_MILLIS))
    }

    @Test
    fun limitIsFrameAlignedAndNonNegative() {
        assertEquals(0L, WavFormat.dataLimitBytes(0L))
        assertEquals(32L, WavFormat.dataLimitBytes(1L))
        assertEquals(64L, WavFormat.dataLimitBytes(2L))
        assertThrows(IllegalArgumentException::class.java) { WavFormat.dataLimitBytes(-1L) }
    }

    private fun ascii(bytes: ByteArray, offset: Int, length: Int): String =
        String(bytes, offset, length, Charsets.US_ASCII)

    private fun le16(bytes: ByteArray, offset: Int): Int =
        (bytes[offset].toInt() and 0xFF) or ((bytes[offset + 1].toInt() and 0xFF) shl 8)

    private fun le32(bytes: ByteArray, offset: Int): Long =
        (bytes[offset].toLong() and 0xFFL) or
            ((bytes[offset + 1].toLong() and 0xFFL) shl 8) or
            ((bytes[offset + 2].toLong() and 0xFFL) shl 16) or
            ((bytes[offset + 3].toLong() and 0xFFL) shl 24)
}