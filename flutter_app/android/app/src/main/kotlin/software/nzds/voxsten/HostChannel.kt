package software.nzds.voxsten

import android.content.Context
import android.os.Handler
import android.os.Looper
import io.flutter.plugin.common.BinaryMessenger
import io.flutter.plugin.common.MethodCall
import io.flutter.plugin.common.MethodChannel
import java.io.File
import java.util.concurrent.CompletableFuture
import java.util.concurrent.ExecutorService
import java.util.concurrent.Executors
import java.util.concurrent.atomic.AtomicReference

/**
 * `voxsten/host` — the app's own storage locations and its bundled model seed.
 *
 * `getPaths` answers with absolute, already-normalised paths taken from the
 * Android context. The Dart side must not derive them itself: on Android they
 * live inside the app sandbox and only the host knows where that is.
 *
 * `prepareEssentialAssets` stages the APK's bundled Essential seed under
 * `<filesDir>/models/essential` on a background thread and answers once the
 * generation is published, so the caller can await readiness before it opens
 * the Rust service. The copy never touches the network, is idempotent, and a
 * build without the asset directory answers `absent` instead of failing; the
 * Rust host then keeps its pre-seed behaviour. Staging starts as soon as this
 * channel is attached so it overlaps startup, but a caller that needs a
 * deterministic first launch must await the explicit call: the seed has to be
 * complete before `voxsten_service_create_android` runs.
 */
class HostChannel(private val context: Context, messenger: BinaryMessenger) :
    MethodChannel.MethodCallHandler {
    private val channel = MethodChannel(messenger, CHANNEL).also { it.setMethodCallHandler(this) }
    private val mainHandler = Handler(Looper.getMainLooper())

    // A 227 MB extraction must never run on the platform thread, and the
    // awaiting caller must not either: both hops go through worker + main.
    private val assetsExecutor: ExecutorService =
        Executors.newSingleThreadExecutor { task ->
            Thread(task, "voxsten-assets").apply { isDaemon = true }
        }
    private val seedJob = AtomicReference<CompletableFuture<EssentialAssets.Staged>?>(null)

    init {
        // Overlap the copy with engine/bootstrap work. Failures stay with the
        // job so an explicit call can retry and report them.
        ensureSeedJob()
    }

    override fun onMethodCall(call: MethodCall, result: MethodChannel.Result) {
        when (call.method) {
            "getPaths" -> {
                val paths =
                    try {
                        writablePaths()
                    } catch (unavailable: IllegalStateException) {
                        result.error("paths_unavailable", unavailable.message, null)
                        return
                    }
                result.success(paths)
            }
            "prepareEssentialAssets" -> prepareEssentialAssets(result)
            else -> result.notImplemented()
        }
    }

    fun dispose() {
        channel.setMethodCallHandler(null)
        assetsExecutor.shutdown()
    }

    private fun prepareEssentialAssets(result: MethodChannel.Result) {
        ensureSeedJob().whenComplete { staged, failure ->
            mainHandler.post {
                if (failure == null && staged != null) {
                    result.success(staged.toChannelMap())
                } else {
                    result.error("essential_assets_failed", failureText(failure), null)
                }
            }
        }
    }

    /** The single staging job, joined by every caller; a failed job is retried. */
    private fun ensureSeedJob(): CompletableFuture<EssentialAssets.Staged> {
        while (true) {
            val current = seedJob.get()
            if (current != null && !current.isCompletedExceptionally) return current
            val started = CompletableFuture<EssentialAssets.Staged>()
            if (seedJob.compareAndSet(current, started)) {
                assetsExecutor.execute {
                    try {
                        started.complete(
                            EssentialAssets.stage(
                                EssentialAssets.AssetSource(context.assets, apkGeneration()),
                                context.filesDir,
                            ),
                        )
                    } catch (failure: Throwable) {
                        started.completeExceptionally(failure)
                    }
                }
                return started
            }
        }
    }

    private fun failureText(failure: Throwable?): String =
        (failure?.cause ?: failure)?.message ?: "essential asset staging failed"

    /**
     * Identity of the installed APK, used to decide whether an already-staged
     * seed still matches the bundled one. The code path's byte length and mtime
     * change on every APK update (and on reinstall), so a rebuilt seed triggers a
     * re-stage even when every file keeps its name and byte count; the Rust host
     * still verifies the exact bytes. Derived locally, so it needs no network.
     */
    private fun apkGeneration(): String {
        val apk = File(context.packageCodePath)
        return "apk:${apk.length()}:${apk.lastModified()}"
    }

    private fun EssentialAssets.Staged.toChannelMap(): Map<String, Any?> =
        mapOf(
            "status" to status,
            "fileCount" to fileCount,
            "bytes" to bytes,
            "seedDir" to seedDir?.absolutePath,
        )

    private fun writablePaths(): Map<String, String> {
        // filesDir/cacheDir exist before onCreate, but a wiped cache partition can
        // leave cacheDir missing; recreate it before handing out a path the
        // caller would immediately fail to write to.
        val files = context.filesDir
        val cache = context.cacheDir
        if (!files.isDirectory && !files.mkdirs()) {
            throw IllegalStateException("filesDir unavailable")
        }
        if (!cache.isDirectory && !cache.mkdirs()) {
            throw IllegalStateException("cacheDir unavailable")
        }
        return mapOf(
            "filesDir" to files.absolutePath,
            "cacheDir" to cache.absolutePath,
        )
    }

    companion object {
        const val CHANNEL = "voxsten/host"
    }
}