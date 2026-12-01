package software.nzds.voxsten

/**
 * Framing for microphone recordings produced by this host.
 *
 * Recordings are mono, 16 kHz, 16-bit PCM: the rate the recognition pipeline
 * consumes, small enough for a bounded in-app take, and lossless for a WAV the
 * library can import without a decoder.
 *
 * Everything here is pure JVM (no `android.*`), so the byte layout and the
 * duration budget are unit-tested without a device.
 */
object WavFormat {
    /** Rate of every recording this host writes. */
    const val SAMPLE_RATE_HZ: Int = 16_000

    /** Mono: one microphone, one track. */
    const val CHANNELS: Int = 1

    const val BITS_PER_SAMPLE: Int = 16

    const val BYTES_PER_SAMPLE: Int = BITS_PER_SAMPLE / 8

    const val BYTES_PER_FRAME: Int = CHANNELS * BYTES_PER_SAMPLE

    /** Canonical PCM WAV header: RIFF/WAVE + `fmt ` + `data` chunks. */
    const val HEADER_BYTES: Int = 44

    /** One take is capped at ten minutes; a longer capture is finalised, not grown. */
    const val MAX_DURATION_MILLIS: Long = 10L * 60L * 1000L

    /** Payload budget for [MAX_DURATION_MILLIS], frame-aligned. */
    val MAX_DATA_BYTES: Long = dataLimitBytes(MAX_DURATION_MILLIS)

    /**
     * Number of PCM payload bytes a recording of [durationMillis] may carry.
     *
     * The result is frame-aligned (never a partial sample) and never negative.
     */
    fun dataLimitBytes(durationMillis: Long): Long {
        require(durationMillis >= 0L) { "durationMillis must be >= 0" }
        val bytes =
            SAMPLE_RATE_HZ.toLong() * BYTES_PER_FRAME.toLong() * durationMillis / 1000L
        return bytes - bytes % BYTES_PER_FRAME
    }

    /** Whole milliseconds represented by [dataBytes] of PCM payload. */
    fun durationMillis(dataBytes: Long): Long {
        if (dataBytes <= 0L) return 0L
        val bytesPerSecond = SAMPLE_RATE_HZ.toLong() * BYTES_PER_FRAME.toLong()
        // Multiply before dividing: a sub-second take must not round down to 0 ms.
        return dataBytes * 1000L / bytesPerSecond
    }

    /**
     * The 44-byte canonical WAV header for [dataBytes] of mono 16-bit PCM.
     *
     * @throws IllegalArgumentException when the payload is negative, not
     *         frame-aligned, or cannot be described by the 32-bit RIFF sizes.
     */
    fun header(
        dataBytes: Long,
        sampleRateHz: Int = SAMPLE_RATE_HZ,
        channels: Int = CHANNELS,
        bitsPerSample: Int = BITS_PER_SAMPLE,
    ): ByteArray {
        require(sampleRateHz > 0) { "sampleRateHz must be > 0" }
        require(channels > 0) { "channels must be > 0" }
        require(bitsPerSample in 8..32 && bitsPerSample % 8 == 0) {
            "bitsPerSample must be a whole number of bytes"
        }
        require(dataBytes >= 0L) { "dataBytes must be >= 0" }
        require(dataBytes <= Int.MAX_VALUE.toLong() - HEADER_BYTES) {
            "payload does not fit the 32-bit WAV size fields"
        }
        val blockAlign = channels * (bitsPerSample / 8)
        require(dataBytes % blockAlign == 0L) { "payload must be frame-aligned" }

        val header = ByteArray(HEADER_BYTES)
        writeAscii(header, 0, "RIFF")
        writeLe32(header, 4, 36L + dataBytes)
        writeAscii(header, 8, "WAVE")
        writeAscii(header, 12, "fmt ")
        writeLe32(header, 16, 16L)
        writeLe16(header, 20, 1) // WAVE_FORMAT_PCM
        writeLe16(header, 22, channels)
        writeLe32(header, 24, sampleRateHz.toLong())
        writeLe32(header, 28, sampleRateHz.toLong() * blockAlign)
        writeLe16(header, 32, blockAlign)
        writeLe16(header, 34, bitsPerSample)
        writeAscii(header, 36, "data")
        writeLe32(header, 40, dataBytes)
        return header
    }

    private fun writeAscii(target: ByteArray, offset: Int, text: String) {
        for (index in text.indices) {
            target[offset + index] = text[index].code.toByte()
        }
    }

    private fun writeLe16(target: ByteArray, offset: Int, value: Int) {
        target[offset] = (value and 0xFF).toByte()
        target[offset + 1] = ((value shr 8) and 0xFF).toByte()
    }

    private fun writeLe32(target: ByteArray, offset: Int, value: Long) {
        target[offset] = (value and 0xFFL).toByte()
        target[offset + 1] = ((value shr 8) and 0xFFL).toByte()
        target[offset + 2] = ((value shr 16) and 0xFFL).toByte()
        target[offset + 3] = ((value shr 24) and 0xFFL).toByte()
    }
}