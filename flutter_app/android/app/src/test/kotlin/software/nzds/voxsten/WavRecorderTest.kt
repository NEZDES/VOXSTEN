package software.nzds.voxsten

import java.io.File
import java.util.concurrent.CountDownLatch
import java.util.concurrent.TimeUnit
import java.util.concurrent.atomic.AtomicInteger
import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertNotNull
import org.junit.Assert.assertNull
import org.junit.Assert.assertTrue
import org.junit.Assert.fail
import org.junit.Rule
import org.junit.Test
import org.junit.rules.TemporaryFolder

/**
 * Ownership of the microphone by one take.
 *
 * `AudioRecord` is a hardware handle: every take that opens it must release it
 * exactly once, on every exit path. These tests drive the real recorder with a
 * scripted PCM source, so the failure paths that used to leak the device (a
 * scratch file that cannot be opened, a microphone that refuses to start, a
 * capture thread that never returns) are exercised on a plain JVM.
 */
class WavRecorderTest {
    @get:Rule val temporary = TemporaryFolder()

    @Test
    fun startReleasesTheMicrophoneWhenScratchCannotBeOpened() {
        val blocked = temporary.newFile("blocked")
        val temp = File(File(blocked, "cache"), RecordFiles.tempName(1L, "token"))
        val source = ScriptedSource(onRead = { _, _, _ -> 0 })
        val recorder = recorder(temp, source, stopTimeoutMillis = 200L)

        val failure = startFailure(recorder)

        assertEquals("record_failed", failure.code)
        assertEquals(1, source.releases.get())
        assertFalse(temp.exists())
    }

    @Test
    fun startReleasesTheMicrophoneWhenTheMicrophoneRefusesToStart() {
        val temp = scratchFile()
        val source =
            ScriptedSource(
                onStart = { throw RecordFailure("microphone_unavailable", "no microphone") },
                onRead = { _, _, _ -> 0 },
            )
        val recorder = recorder(temp, source, stopTimeoutMillis = 200L)

        val failure = startFailure(recorder)

        assertEquals("microphone_unavailable", failure.code)
        assertEquals(1, source.releases.get())
        assertFalse(temp.exists())
    }

    @Test
    fun stopTimeoutReleasesTheMicrophoneExactlyOnce() {
        val temp = scratchFile()
        val reading = CountDownLatch(1)
        val gate = CountDownLatch(1)
        val source =
            ScriptedSource(
                onRead = { _, _, _ ->
                    reading.countDown()
                    gate.await(5, TimeUnit.SECONDS)
                    -3
                },
            )
        source.onRelease = { gate.countDown() }
        val recorder = recorder(temp, source, stopTimeoutMillis = 100L)
        recorder.start()
        assertTrue("capture thread must enter read", reading.await(2, TimeUnit.SECONDS))

        val outcome = recorder.stop(FinalizedBy.USER)

        assertNotNull(outcome.failure)
        assertEquals("record_stop_timeout", outcome.failure?.code)
        assertEquals(1, source.releases.get())
        // The released device unblocks the reader; it must not release a second time.
        assertTrue(source.released.await(2, TimeUnit.SECONDS))
        Thread.sleep(100)
        assertEquals(1, source.releases.get())
    }

    @Test
    fun abortReleasesTheMicrophoneOnceEvenWhenCalledTwice() {
        val temp = scratchFile()
        val source = ScriptedSource(onRead = { _, _, _ -> 0 })
        val recorder = recorder(temp, source, stopTimeoutMillis = 200L)
        recorder.start()

        recorder.abort()
        recorder.abort()

        assertEquals(1, source.releases.get())
        assertFalse(temp.exists())
    }

    @Test
    fun stopPatchesTheHeaderFromThePayloadActuallyCaptured() {
        val temp = scratchFile()
        val payload = ByteArray(640) { (it % 127).toByte() }
        val captured = CountDownLatch(1)
        val next = AtomicInteger()
        val source =
            ScriptedSource(
                onRead = { buffer, offset, size ->
                    val start = next.get()
                    if (start < payload.size) {
                        val copied = minOf(size, payload.size - start)
                        System.arraycopy(payload, start, buffer, offset, copied)
                        next.addAndGet(copied)
                        if (next.get() == payload.size) captured.countDown()
                        copied
                    } else {
                        Thread.sleep(1)
                        0
                    }
                },
            )
        val recorder = recorder(temp, source, stopTimeoutMillis = 500L, bufferBytes = 320)
        recorder.start()
        assertTrue(captured.await(2, TimeUnit.SECONDS))
        Thread.sleep(50) // let the writer store the block it just read

        val outcome = recorder.stop(FinalizedBy.USER)

        assertNull(outcome.failure)
        assertEquals(640L, outcome.dataBytes)
        assertEquals(20L, outcome.durationMillis)
        assertFalse(outcome.truncated)
        assertEquals(44L + 640L, temp.length())
        val bytes = temp.readBytes()
        assertEquals("RIFF", String(bytes, 0, 4, Charsets.US_ASCII))
        assertEquals("data", String(bytes, 36, 4, Charsets.US_ASCII))
        assertEquals(36L + 640L, le32(bytes, 4))
        assertEquals(640L, le32(bytes, 40))
        assertEquals(1, source.releases.get())
    }

    @Test
    fun stopBeforeStartAnswersAnIdleFailureAndReleases() {
        val temp = scratchFile()
        val source = ScriptedSource(onRead = { _, _, _ -> 0 })
        val recorder = recorder(temp, source, stopTimeoutMillis = 100L)

        val outcome = recorder.stop(FinalizedBy.USER)

        assertEquals("record_idle", outcome.failure?.code)
        assertEquals(0L, outcome.dataBytes)
        assertEquals(1, source.releases.get())
    }

    private fun recorder(
        temp: File,
        source: PcmSource,
        stopTimeoutMillis: Long,
        bufferBytes: Int = 320,
    ): WavRecorder =
        WavRecorder(
            tempFile = temp,
            source = source,
            maxDataBytes = WavFormat.MAX_DATA_BYTES,
            bufferBytes = bufferBytes,
            stopTimeoutMillis = stopTimeoutMillis,
        )

    private fun scratchFile(): File {
        val dir = temporary.newFolder("cache", RecordFiles.TEMP_DIR)
        return File(dir, RecordFiles.tempName(1L, "token"))
    }

    private fun startFailure(recorder: WavRecorder): RecordFailure {
        try {
            recorder.start()
        } catch (failure: RecordFailure) {
            return failure
        }
        fail("start() must report a RecordFailure")
        throw AssertionError("unreachable")
    }

    private fun le32(bytes: ByteArray, offset: Int): Long =
        (bytes[offset].toLong() and 0xFFL) or
            ((bytes[offset + 1].toLong() and 0xFFL) shl 8) or
            ((bytes[offset + 2].toLong() and 0xFFL) shl 16) or
            ((bytes[offset + 3].toLong() and 0xFFL) shl 24)

    /** A microphone that answers from a script instead of the device. */
    private class ScriptedSource(
        private val onStart: () -> Unit = {},
        private val onRead: (ByteArray, Int, Int) -> Int,
    ) : PcmSource {
        val releases = AtomicInteger()
        val released = CountDownLatch(1)
        @Volatile var onRelease: () -> Unit = {}

        override fun start() = onStart()

        override fun read(buffer: ByteArray, offset: Int, size: Int): Int =
            onRead(buffer, offset, size)

        override fun stop() {}

        override fun release() {
            releases.incrementAndGet()
            onRelease()
            released.countDown()
        }
    }
}