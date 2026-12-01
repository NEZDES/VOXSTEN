package software.nzds.voxsten

import android.content.Intent
import android.os.Bundle
import android.os.Handler
import android.os.Looper
import io.flutter.embedding.android.FlutterActivity
import io.flutter.embedding.engine.FlutterEngine
import java.util.concurrent.ExecutorService
import java.util.concurrent.Executors

/**
 * VØXSTEN Android host.
 *
 * Owns four things the Dart side cannot do itself:
 *  - the `voxsten/host` channel (`getPaths`) with the app's private directories,
 *  - the `voxsten/picker` channel (`pickAudio`, `drainSharedAudio`),
 *  - the `voxsten/record` channel (`start`, `stop`, `cancel`) for foreground
 *    microphone capture into an app-private WAV,
 *  - intake of audio/video shared into the app by other apps.
 *
 * Imports are copied on a single background executor so a large file never
 * blocks the platform thread, and the shared-media inbox is written before the
 * UI exists so a cold start from a share is not lost.
 */
class MainActivity : FlutterActivity() {
    private var hostChannel: HostChannel? = null
    private var pickerChannel: PickerChannel? = null
    private var recordChannel: RecordChannel? = null

    // configureFlutterEngine() runs inside super.onCreate(), before this
    // class's constructor body, and hands this executor to PickerChannel; it
    // must therefore be built as a field initialiser, not in onCreate().
    private val importExecutor: ExecutorService =
        Executors.newSingleThreadExecutor { task ->
            Thread(task, "voxsten-import").apply { isDaemon = true }
        }
    // RecordChannel serialises capture start/stop, lifecycle finalisation and
    // file commits on this executor; the microphone read loop has its own thread.
    private val recordExecutor: ExecutorService =
        Executors.newSingleThreadExecutor { task ->
            Thread(task, "voxsten-record").apply { isDaemon = true }
        }
    private val mainHandler = Handler(Looper.getMainLooper())

    override fun onCreate(savedInstanceState: Bundle?) {
        super.onCreate(savedInstanceState)
        // A recreated activity re-delivers its launch intent; the files are
        // already in the inbox by then, so only the first creation enqueues.
        val alreadyConsumed = savedInstanceState?.getBoolean(STATE_SHARE_CONSUMED) == true
        if (!alreadyConsumed) {
            enqueueShare(intent)
        }
    }

    override fun configureFlutterEngine(flutterEngine: FlutterEngine) {
        super.configureFlutterEngine(flutterEngine)
        val messenger = flutterEngine.dartExecutor.binaryMessenger
        hostChannel = HostChannel(applicationContext, messenger)
        pickerChannel =
            PickerChannel(
                activity = this,
                messenger = messenger,
                context = applicationContext,
                executor = importExecutor,
                mainHandler = mainHandler,
            )
        recordChannel =
            RecordChannel(
                activity = this,
                messenger = messenger,
                context = applicationContext,
                executor = recordExecutor,
                mainHandler = mainHandler,
            )
    }

    override fun onStart() {
        super.onStart()
        recordChannel?.onHostStarted()
    }

    override fun onStop() {
        super.onStop()
        // Never record while the app is off screen: finalise the take now.
        recordChannel?.onHostStopped()
    }

    override fun onNewIntent(intent: Intent) {
        super.onNewIntent(intent)
        setIntent(intent)
        // Warm share: land it in the inbox; Dart pulls it with drainSharedAudio.
        enqueueShare(intent)
    }

    override fun onActivityResult(requestCode: Int, resultCode: Int, data: Intent?) {
        // Flutter plugins see their own results first; ours is handled afterwards.
        super.onActivityResult(requestCode, resultCode, data)
        pickerChannel?.onActivityResult(requestCode, resultCode, data)
    }

    override fun onRequestPermissionsResult(
        requestCode: Int,
        permissions: Array<out String>,
        grantResults: IntArray,
    ) {
        super.onRequestPermissionsResult(requestCode, permissions, grantResults)
        recordChannel?.onRequestPermissionsResult(requestCode, grantResults)
    }

    override fun onSaveInstanceState(outState: Bundle) {
        super.onSaveInstanceState(outState)
        outState.putBoolean(STATE_SHARE_CONSUMED, true)
    }

    override fun onDestroy() {
        pickerChannel?.dispose()
        recordChannel?.dispose()
        hostChannel?.dispose()
        pickerChannel = null
        recordChannel = null
        hostChannel = null
        importExecutor.shutdown()
        recordExecutor.shutdown()
        super.onDestroy()
    }

    private fun enqueueShare(incoming: Intent?) {
        if (!ShareInbox.handles(incoming)) return
        val shared = incoming ?: return
        importExecutor.execute { ShareInbox.enqueue(applicationContext, shared) }
    }

    private companion object {
        const val STATE_SHARE_CONSUMED = "voxsten.share_consumed"
    }
}