package software.nzds.voxsten

import android.Manifest
import android.app.Activity
import android.content.Context
import android.content.pm.PackageManager
import android.os.Handler
import io.flutter.plugin.common.BinaryMessenger
import io.flutter.plugin.common.MethodCall
import io.flutter.plugin.common.MethodChannel
import java.io.File
import java.security.SecureRandom
import java.util.concurrent.Executor
import java.util.concurrent.RejectedExecutionException

/**
 * `voxsten/record` — narrow, foreground-only microphone capture to a WAV.
 *
 * The channel runs while the activity is visible; it never starts a service,
 * requests any permission other than RECORD_AUDIO, or keeps the microphone
 * open once the host is no longer on screen. See
 * `flutter_app/android/RECORD_CHANNEL.md` for the full contract.
 *
 * Methods:
 *  - `start` requests RECORD_AUDIO if needed, then begins one mono 16 kHz
 *    16-bit PCM take in app-private cache storage and answers with its format.
 *  - `stop` finalises the RIFF sizes, moves the take into
 *    `filesDir/recorded-audio/` and answers with `{path, bytes, durationMillis,
 *    sampleRate, channels, bitsPerSample, truncated, finalizedBy}`. The `path`
 *    is the file the Dart queue enqueues; this channel never enqueues itself.
 *  - `cancel` stops and deletes the current take; it is idempotent.
 *
 * Lifecycle: leaving the screen (`onStop`) finalises the take into scratch
 * storage and keeps it for the next `stop`, so an interrupted take is never
 * lost and never keeps recording in the background. Activity destruction
 * aborts and deletes it. A take is capped at
 * [WavFormat.MAX_DURATION_MILLIS]; reaching the cap stops capture and
 * `stop` reports `truncated: true`.
 *
 * State transitions and file IO run on [executor], one task at a time, so
 * `stop` can never race `onStop`; replies are delivered on the platform thread.
 */
class RecordChannel(
    private val activity: Activity,
    messenger: BinaryMessenger,
    private val context: Context,
    private val executor: Executor,
    private val mainHandler: Handler,
) : MethodChannel.MethodCallHandler {
    private val channel = MethodChannel(messenger, CHANNEL).also { it.setMethodCallHandler(this) }
    private val random = SecureRandom()

    /** Platform-thread flag; the capture executor reads it before starting. */
    @Volatile private var hostVisible = true

    /** Only touched on the platform thread. */
    private var pendingPermissionStart: MethodChannel.Result? = null

    /** Executor-confined: the take currently capturing, if any. */
    private var active: ActiveTake? = null

    /** Executor-confined: a take finalised by lifecycle, awaiting `stop`/`cancel`. */
    private var finalized: FinalizedTake? = null

    override fun onMethodCall(call: MethodCall, result: MethodChannel.Result) {
        when (call.method) {
            "start" -> requestStart(result)
            "stop" -> onRecordThread(result) { stopTake(result) }
            "cancel" -> {
                cancelPendingPermission(
                    "record_cancelled",
                    "the take was cancelled before the microphone was granted",
                )
                onRecordThread(result) { cancelTake(result) }
            }
            else -> result.notImplemented()
        }
    }

    /**
     * Consumes the result of our microphone permission request. Returns true
     * when the request code belonged to this channel.
     */
    fun onRequestPermissionsResult(requestCode: Int, grantResults: IntArray): Boolean {
        if (requestCode != REQUEST_MICROPHONE) return false
        val pending = pendingPermissionStart ?: return true
        pendingPermissionStart = null
        if (grantResults.isNotEmpty() && grantResults[0] == PackageManager.PERMISSION_GRANTED) {
            onRecordThread(null) { beginTake(pending) }
        } else {
            runCatching {
                pending.error(
                    "microphone_permission_denied",
                    "microphone permission was not granted",
                    null,
                )
            }
        }
        return true
    }

    /** The activity became visible; a `start` may now capture. */
    fun onHostStarted() {
        hostVisible = true
    }

    /**
     * The activity left the screen: stop the microphone immediately and keep
     * the finalised take for a later `stop`, or discard it if nothing was
     * captured. No background recording is possible after this.
     */
    fun onHostStopped() {
        hostVisible = false
        cancelPendingPermission(
            "record_backgrounded",
            "the app left the screen before the microphone was granted",
        )
        onRecordThread(null) { finalizeForLifecycle() }
    }

    /** Detaches the channel and discards any unfinished take. */
    fun dispose() {
        channel.setMethodCallHandler(null)
        pendingPermissionStart = null
        onRecordThread(null) { abortAll() }
    }

    private fun requestStart(result: MethodChannel.Result) {
        if (pendingPermissionStart != null) {
            result.error("record_busy", "a microphone permission request is already open", null)
            return
        }
        if (hasMicrophonePermission()) {
            onRecordThread(result) { beginTake(result) }
            return
        }
        if (!hostVisible) {
            result.error(
                "record_backgrounded",
                "the app is not on screen; a take cannot start",
                null,
            )
            return
        }
        pendingPermissionStart = result
        try {
            activity.requestPermissions(arrayOf(Manifest.permission.RECORD_AUDIO), REQUEST_MICROPHONE)
        } catch (unsupported: RuntimeException) {
            pendingPermissionStart = null
            result.error(
                "microphone_permission_denied",
                "this activity cannot request the microphone permission",
                unsupported.message,
            )
        }
    }

    private fun beginTake(result: MethodChannel.Result) {
        if (!hostVisible) {
            replyError(result, "record_backgrounded", "the app is not on screen; a take cannot start")
            return
        }
        if (active != null) {
            replyError(result, "record_busy", "a take is already running")
            return
        }
        // A lifecycle-stopped take the caller never collected cannot be resumed;
        // starting a new one replaces it instead of leaking it.
        finalized?.let { stale ->
            stale.tempFile.delete()
            finalized = null
        }
        val scratch = File(context.cacheDir, RecordFiles.TEMP_DIR)
        if (!scratch.isDirectory && !scratch.mkdirs()) {
            replyError(result, "record_unavailable", "cannot create the recording scratch directory")
            return
        }
        val timestamp = System.currentTimeMillis()
        val token = newToken()
        val tempFile = File(scratch, RecordFiles.tempName(timestamp, token))
        var recorder: WavRecorder? = null
        try {
            recorder = WavRecorder.open(tempFile)
            recorder.start()
            active = ActiveTake(recorder, tempFile)
            replySuccess(
                result,
                mapOf(
                    "sampleRate" to WavFormat.SAMPLE_RATE_HZ,
                    "channels" to WavFormat.CHANNELS,
                    "bitsPerSample" to WavFormat.BITS_PER_SAMPLE,
                    "maxDurationMillis" to WavFormat.MAX_DURATION_MILLIS,
                ),
            )
        } catch (failure: RecordFailure) {
            recorder?.abort()
            tempFile.delete()
            replyError(result, failure.code, failure.message.orEmpty())
        } catch (unexpected: Throwable) {
            // Whatever went wrong, `start` must be answered and the microphone
            // must not stay open behind a failed start.
            recorder?.abort()
            tempFile.delete()
            replyError(result, "record_failed", unexpected.message.orEmpty())
        }
    }

    private fun stopTake(result: MethodChannel.Result) {
        val current = active
        if (current != null) {
            active = null
            val outcome =
                try {
                    current.recorder.stop(FinalizedBy.USER)
                } catch (unexpected: Throwable) {
                    releaseAndDiscard(current)
                    replyError(result, "record_failed", unexpected.message.orEmpty())
                    return
                }
            val failure = outcome.failure
            if (failure != null) {
                // A stop that did not finish cleanly still owns the microphone:
                // abort releases it and removes the incomplete scratch take.
                releaseAndDiscard(current)
                replyError(result, failure.code, failure.message.orEmpty())
                return
            }
            if (outcome.dataBytes <= 0L) {
                releaseAndDiscard(current)
                replyError(result, "record_empty", "the microphone produced no audio")
                return
            }
            commit(
                result,
                FinalizedTake(
                    tempFile = current.tempFile,
                    dataBytes = outcome.dataBytes,
                    durationMillis = outcome.durationMillis,
                    truncated = outcome.truncated,
                    finalizedBy = outcome.finalizedBy,
                ),
            )
            return
        }
        val stopped = finalized
        if (stopped != null) {
            finalized = null
            commit(result, stopped)
            return
        }
        replyError(result, "record_idle", "no take is running")
    }

    private fun cancelTake(result: MethodChannel.Result) {
        val current = active
        active = null
        current?.recorder?.abort()
        finalized?.tempFile?.delete()
        finalized = null
        mainHandler.post { runCatching { result.success(true) } }
    }

    private fun finalizeForLifecycle() {
        val current = active ?: return
        active = null
        val outcome =
            try {
                current.recorder.stop(FinalizedBy.LIFECYCLE)
            } catch (unexpected: Throwable) {
                releaseAndDiscard(current)
                return
            }
        if (outcome.failure != null || outcome.dataBytes <= 0L) {
            releaseAndDiscard(current)
            return
        }
        finalized?.tempFile?.delete()
        finalized =
            FinalizedTake(
                tempFile = current.tempFile,
                dataBytes = outcome.dataBytes,
                durationMillis = outcome.durationMillis,
                truncated = outcome.truncated,
                finalizedBy = outcome.finalizedBy,
            )
    }

    /**
     * Moves a finalised scratch take into the durable recordings directory and
     * answers with the absolute path the Dart queue should enqueue.
     */
    private fun commit(result: MethodChannel.Result, take: FinalizedTake) {
        val directory = File(context.filesDir, RecordFiles.COMMITTED_DIR)
        val desired =
            RecordFiles.committedNameFor(take.tempFile.name)
                ?: run {
                    take.tempFile.delete()
                    replyError(
                        result,
                        "record_commit_failed",
                        "the scratch take has an unexpected name",
                    )
                    return
                }
        val name = AudioIntake.uniqueName(desired) { File(directory, it).exists() }
        when (val outcome = RecordFiles.commit(take.tempFile, directory, name)) {
            is RecordFiles.CommitResult.Committed -> {
                val destination = File(directory, name)
                replySuccess(
                    result,
                    mapOf(
                        "path" to destination.absolutePath,
                        "bytes" to take.dataBytes,
                        "durationMillis" to take.durationMillis,
                        "sampleRate" to WavFormat.SAMPLE_RATE_HZ,
                        "channels" to WavFormat.CHANNELS,
                        "bitsPerSample" to WavFormat.BITS_PER_SAMPLE,
                        "truncated" to take.truncated,
                        "finalizedBy" to take.finalizedBy.wireName,
                    ),
                )
            }
            is RecordFiles.CommitResult.Failed -> {
                // Never answer with a path the library does not hold, and never
                // throw the audio away: keep the finalised take so a later
                // `stop` (or `cancel`) can retry or discard it.
                finalized = take
                replyError(result, "record_commit_failed", outcome.message)
            }
        }
    }

    private fun abortAll() {
        val current = active
        active = null
        current?.recorder?.abort()
        finalized?.tempFile?.delete()
        finalized = null
    }

    /** Releases the take's microphone and deletes its incomplete scratch file. */
    private fun releaseAndDiscard(take: ActiveTake) {
        take.recorder.abort()
        take.tempFile.delete()
    }

    private fun hasMicrophonePermission(): Boolean =
        activity.checkSelfPermission(Manifest.permission.RECORD_AUDIO) ==
            PackageManager.PERMISSION_GRANTED

    private fun cancelPendingPermission(code: String, message: String) {
        val pending = pendingPermissionStart ?: return
        pendingPermissionStart = null
        runCatching { pending.error(code, message, null) }
    }

    private fun newToken(): String {
        val bytes = ByteArray(8)
        random.nextBytes(bytes)
        return bytes.joinToString("") { "%02x".format(it) }
    }

    private fun onRecordThread(result: MethodChannel.Result?, block: () -> Unit) {
        val task: () -> Unit = {
            try {
                block()
            } catch (unexpected: Throwable) {
                // Every request gets exactly one reply: drop the take and report
                // rather than leaving a Dart future waiting forever.
                runCatching { abortAll() }
                result?.let { replyError(it, "record_failed", unexpected.message.orEmpty()) }
            }
            Unit
        }
        try {
            executor.execute(task)
        } catch (rejected: RejectedExecutionException) {
            // The host is gone and no task will ever run again. Release anything
            // still open and answer the caller instead of dropping the request.
            runCatching { abortAll() }
            result?.let {
                replyError(it, "record_unavailable", "the recorder is shut down")
            }
        }
    }

    private fun replySuccess(result: MethodChannel.Result, payload: Map<String, Any>) {
        mainHandler.post { runCatching { result.success(payload) } }
    }

    private fun replyError(result: MethodChannel.Result, code: String, message: String) {
        mainHandler.post { runCatching { result.error(code, message, null) } }
    }

    private class ActiveTake(
        val recorder: WavRecorder,
        val tempFile: File,
    )

    private class FinalizedTake(
        val tempFile: File,
        val dataBytes: Long,
        val durationMillis: Long,
        val truncated: Boolean,
        val finalizedBy: FinalizedBy,
    )

    companion object {
        const val CHANNEL = "voxsten/record"

        private const val REQUEST_MICROPHONE = 0x564D // "VM"
    }
}