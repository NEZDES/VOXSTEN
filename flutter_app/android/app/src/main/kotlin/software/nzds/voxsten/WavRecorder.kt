package software.nzds.voxsten

import android.annotation.SuppressLint
import android.media.AudioFormat
import android.media.AudioRecord
import android.media.MediaRecorder
import java.io.File
import java.io.IOException
import java.io.RandomAccessFile
import java.util.concurrent.CountDownLatch
import java.util.concurrent.TimeUnit
import java.util.concurrent.atomic.AtomicBoolean

/**
 * Raised when a take cannot be captured, or ends in a state the caller must not
 * treat as a file. [code] is the stable, machine-readable code the Dart side
 * sees on `voxsten/record`.
 */
class RecordFailure(val code: String, message: String, cause: Throwable? = null) :
    IOException(message, cause)

/** Why a take stopped; `user` and `lifecycle` are deliberate, `limit` is the cap. */
enum class FinalizedBy(val wireName: String) {
    USER("user"),
    LIFECYCLE("lifecycle"),
    LIMIT("limit"),
}

/**
 * The microphone operations one take needs.
 *
 * The device implementation is [AudioRecordSource]; a scripted source lets the
 * release-on-every-exit-path rules run as plain JVM tests.
 */
internal interface PcmSource {
    /** Starts capture; throws [RecordFailure] when the device refuses. */
    fun start()

    /** Reads up to [size] bytes; 0 is a transient miss, a negative is never returned. */
    fun read(buffer: ByteArray, offset: Int, size: Int): Int

    fun stop()

    fun release()
}

/**
 * One microphone take: a canonical mono 16-bit PCM WAV written to [tempFile].
 *
 * Capture uses `VOICE_RECOGNITION` so the platform's speech tuning applies and
 * the result is what the recogniser expects. The file starts with a zeroed
 * header placeholder and the real RIFF sizes are patched in when capture ends,
 * so even a take that was cut short by the cap is a valid WAV.
 *
 * The class owns one short-lived daemon read thread and the microphone handle.
 * The handle is released exactly once on every exit path: a failed start (even
 * before the scratch file opens), a normal stop, a capture error, or a writer
 * that never returns from a wedged read.
 *
 * All calls come from the channel's single executor; `start` does the fallible
 * setup synchronously so a busy microphone is reported on `start` rather than
 * after a successful reply.
 */
class WavRecorder internal constructor(
    private val tempFile: File,
    private val source: PcmSource,
    private val maxDataBytes: Long,
    private val bufferBytes: Int,
    private val stopTimeoutMillis: Long = STOP_TIMEOUT_MILLIS,
) {
    private val worker = Thread(::captureLoop, "voxsten-record-capture").apply { isDaemon = true }
    private val finished = CountDownLatch(1)
    private val released = AtomicBoolean(false)

    @Volatile private var running = false
    @Volatile private var started = false
    @Volatile private var dataBytes = 0L
    @Volatile private var truncated = false
    @Volatile private var failure: RecordFailure? = null

    private var output: RandomAccessFile? = null

    /** Starts the microphone and the capture thread; failures are reported here. */
    fun start() {
        if (started) throw IllegalStateException("recorder already started")
        var file: RandomAccessFile? = null
        try {
            val parent = tempFile.parentFile
            if (parent != null && !parent.isDirectory && !parent.mkdirs()) {
                throw RecordFailure("record_failed", "cannot create the recording scratch directory")
            }
            file = openScratch()
            file.setLength(0L)
            file.write(ByteArray(WavFormat.HEADER_BYTES))
            source.start()
            output = file
            started = true
            running = true
            worker.start()
        } catch (failure: Throwable) {
            // Nothing here is usable any more: close and remove the scratch file
            // and hand the microphone back before the failure escapes.
            started = false
            running = false
            output = null
            runCatching { file?.close() }
            tempFile.delete()
            releaseQuietly()
            throw failure
        }
    }

    /**
     * Stops capture, waits for the writer to patch the header, and reports the
     * real payload. [reason] is overridden by [FinalizedBy.LIMIT] when the cap
     * was reached.
     */
    fun stop(reason: FinalizedBy): Result {
        if (!started) {
            tempFile.delete()
            releaseQuietly()
            return Result(
                tempFile = tempFile,
                dataBytes = 0L,
                durationMillis = 0L,
                truncated = false,
                failure = RecordFailure("record_idle", "the take was never started"),
                finalizedBy = reason,
            )
        }
        running = false
        if (!finished.await(stopTimeoutMillis, TimeUnit.MILLISECONDS)) {
            runCatching { source.stop() }
            if (!finished.await(stopTimeoutMillis, TimeUnit.MILLISECONDS)) {
                // The writer is wedged and will not release the device itself.
                // Release it here so a stuck take cannot hold the microphone open.
                releaseQuietly()
                val payload = aligned(dataBytes)
                return Result(
                    tempFile = tempFile,
                    dataBytes = payload,
                    durationMillis = WavFormat.durationMillis(payload),
                    truncated = truncated,
                    failure =
                        RecordFailure("record_stop_timeout", "the capture thread did not stop"),
                    finalizedBy = if (truncated) FinalizedBy.LIMIT else reason,
                )
            }
        }
        val payload = dataBytes
        return Result(
            tempFile = tempFile,
            dataBytes = payload,
            durationMillis = WavFormat.durationMillis(payload),
            truncated = truncated,
            failure = failure,
            finalizedBy = if (truncated) FinalizedBy.LIMIT else reason,
        )
    }

    /** Stops capture and removes the scratch file. Safe to call more than once. */
    fun abort() {
        running = false
        // A released device cannot be waited on: the writer is unblocked but has
        // nothing left to do except leave, so do not block the caller again.
        if (started && !released.get() && !finished.await(stopTimeoutMillis, TimeUnit.MILLISECONDS)) {
            runCatching { source.stop() }
            if (!finished.await(stopTimeoutMillis, TimeUnit.MILLISECONDS)) {
                releaseQuietly()
            }
        }
        tempFile.delete()
        releaseQuietly()
    }

    private fun captureLoop() {
        val file = output
        if (file == null) {
            failure = RecordFailure("record_failed", "the capture file is unavailable")
            finished.countDown()
            return
        }
        val buffer = ByteArray(bufferBytes)
        try {
            while (running && dataBytes < maxDataBytes) {
                val room = minOf(buffer.size.toLong(), maxDataBytes - dataBytes).toInt()
                if (room <= 0) break
                val read = source.read(buffer, 0, room)
                if (read > 0) {
                    file.write(buffer, 0, read)
                    dataBytes += read
                }
                // 0 is a transient miss: keep reading until stop() or the cap.
            }
            if (dataBytes >= maxDataBytes) truncated = true
        } catch (failure: RecordFailure) {
            this.failure = failure
        } catch (broken: IOException) {
            failure = RecordFailure("record_failed", broken.message ?: "recording IO failed", broken)
        } catch (unexpected: RuntimeException) {
            failure =
                RecordFailure(
                    "record_failed",
                    unexpected.message ?: "recording failed",
                    unexpected,
                )
        } finally {
            runCatching { source.stop() }
            val aligned = aligned(dataBytes)
            dataBytes = aligned
            if (aligned > 0L) {
                runCatching {
                    file.seek(0L)
                    file.write(WavFormat.header(aligned))
                    file.fd.sync()
                }.onFailure { broken ->
                    if (failure == null) {
                        failure =
                            RecordFailure(
                                "record_failed",
                                "cannot finalise the WAV header",
                                broken,
                            )
                    }
                }
            }
            runCatching { file.close() }
            releaseQuietly()
            finished.countDown()
        }
    }

    private fun openScratch(): RandomAccessFile =
        try {
            RandomAccessFile(tempFile, "rw")
        } catch (broken: IOException) {
            throw RecordFailure("record_failed", broken.message ?: "cannot open the take", broken)
        } catch (denied: SecurityException) {
            throw RecordFailure("record_unavailable", "app-private storage refused the take", denied)
        }

    private fun aligned(bytes: Long): Long = bytes - bytes % WavFormat.BYTES_PER_FRAME

    private fun releaseQuietly() {
        if (!released.compareAndSet(false, true)) return
        runCatching { source.release() }
    }

    class Result(
        val tempFile: File,
        val dataBytes: Long,
        val durationMillis: Long,
        val truncated: Boolean,
        val failure: RecordFailure?,
        val finalizedBy: FinalizedBy,
    )

    companion object {
        private const val STOP_TIMEOUT_MILLIS = 2_000L

        /**
         * Opens a microphone for [tempFile].
         *
         * @throws RecordFailure when the device cannot provide 16 kHz mono PCM
         *         or the microphone is unavailable to this app.
         */
        @SuppressLint("MissingPermission")
        fun open(
            tempFile: File,
            sampleRateHz: Int = WavFormat.SAMPLE_RATE_HZ,
            maxDurationMillis: Long = WavFormat.MAX_DURATION_MILLIS,
        ): WavRecorder {
            val minBufferBytes =
                AudioRecord.getMinBufferSize(
                    sampleRateHz,
                    AudioFormat.CHANNEL_IN_MONO,
                    AudioFormat.ENCODING_PCM_16BIT,
                )
            if (minBufferBytes <= 0) {
                throw RecordFailure(
                    "microphone_unavailable",
                    "device rejected 16 kHz mono PCM ($minBufferBytes)",
                )
            }
            val bufferBytes =
                maxOf(minBufferBytes, sampleRateHz / 10 * WavFormat.BYTES_PER_FRAME)
            val record =
                try {
                    AudioRecord(
                        MediaRecorder.AudioSource.VOICE_RECOGNITION,
                        sampleRateHz,
                        AudioFormat.CHANNEL_IN_MONO,
                        AudioFormat.ENCODING_PCM_16BIT,
                        bufferBytes,
                    )
                } catch (denied: SecurityException) {
                    throw RecordFailure(
                        "microphone_permission_denied",
                        "microphone permission was refused",
                        denied,
                    )
                } catch (invalid: IllegalArgumentException) {
                    throw RecordFailure(
                        "microphone_unavailable",
                        invalid.message ?: "microphone configuration rejected",
                        invalid,
                    )
                }
            if (record.state != AudioRecord.STATE_INITIALIZED) {
                record.release()
                throw RecordFailure("microphone_unavailable", "microphone did not initialise")
            }
            return WavRecorder(
                tempFile = tempFile,
                source = AudioRecordSource(record),
                maxDataBytes = WavFormat.dataLimitBytes(maxDurationMillis),
                bufferBytes = bufferBytes,
            )
        }
    }
}

/** The device microphone behind a [PcmSource]. */
@SuppressLint("MissingPermission")
private class AudioRecordSource(private val audioRecord: AudioRecord) : PcmSource {
    override fun start() {
        try {
            audioRecord.startRecording()
        } catch (denied: SecurityException) {
            throw RecordFailure(
                "microphone_permission_denied",
                "microphone permission was refused",
                denied,
            )
        } catch (unusable: IllegalStateException) {
            throw RecordFailure("microphone_unavailable", "microphone could not start", unusable)
        }
        if (audioRecord.recordingState != AudioRecord.RECORDSTATE_RECORDING) {
            throw RecordFailure(
                "microphone_unavailable",
                "microphone did not enter the recording state",
            )
        }
    }

    override fun read(buffer: ByteArray, offset: Int, size: Int): Int {
        val read = audioRecord.read(buffer, offset, size)
        if (
            read == AudioRecord.ERROR_DEAD_OBJECT ||
                read == AudioRecord.ERROR_INVALID_OPERATION ||
                read == AudioRecord.ERROR_BAD_VALUE
        ) {
            throw RecordFailure("record_failed", "microphone read failed ($read)")
        }
        return read
    }

    override fun stop() {
        audioRecord.stop()
    }

    override fun release() {
        audioRecord.release()
    }
}