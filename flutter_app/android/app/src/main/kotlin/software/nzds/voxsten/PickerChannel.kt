package software.nzds.voxsten

import android.app.Activity
import android.content.ActivityNotFoundException
import android.content.Context
import android.content.Intent
import android.os.Handler
import io.flutter.plugin.common.BinaryMessenger
import io.flutter.plugin.common.MethodCall
import io.flutter.plugin.common.MethodChannel
import java.io.File
import java.io.IOException
import java.util.concurrent.Executor

/**
 * `voxsten/picker` — audio/video import channel.
 *
 * `pickAudio` opens the Storage Access Framework document picker restricted to
 * audio and video, copies every chosen item into app-private storage, and
 * answers with the absolute paths of those copies. Cancelling answers with an
 * empty list; a failure answers with an error code. Nothing is read from
 * shared/external storage directly, so the app never asks for a storage
 * permission and never sees files it was not handed.
 *
 * `drainSharedAudio` pulls material that arrived through ACTION_SEND (cold or
 * warm start) out of [ShareInbox] and answers with absolute paths.
 *
 * Copies run on [executor]; results are delivered on the platform thread.
 */
class PickerChannel(
    private val activity: Activity,
    messenger: BinaryMessenger,
    private val context: Context,
    private val executor: Executor,
    private val mainHandler: Handler,
) : MethodChannel.MethodCallHandler {
    private val channel = MethodChannel(messenger, CHANNEL).also { it.setMethodCallHandler(this) }

    override fun onMethodCall(call: MethodCall, result: MethodChannel.Result) {
        when (call.method) {
            "pickAudio" -> startPick(result)
            "drainSharedAudio" -> drainShared(result)
            else -> result.notImplemented()
        }
    }

    /**
     * Handles the picker result. Returns true when the result belonged to this
     * channel, so the activity knows it does not need to forward it.
     */
    fun onActivityResult(requestCode: Int, resultCode: Int, data: Intent?): Boolean {
        if (requestCode != REQUEST_PICK) return false
        val pending = pendingPick ?: return true
        pendingPick = null
        if (resultCode != Activity.RESULT_OK || data == null) {
            // Cancellation is a normal outcome: the caller asked for zero files.
            reply { pending.success(emptyList<String>()) }
            return true
        }
        val uris = ShareInbox.collectUris(data)
        val session = ContentImport.newSessionDirectory(File(context.filesDir, PICKED_DIR))
        executor.execute {
            val imported = ArrayList<String>()
            var failure: ImportRejectedException? = null
            for (uri in uris) {
                try {
                    imported.add(ContentImport.copyToDirectory(context, uri, session).absolutePath)
                } catch (rejected: ImportRejectedException) {
                    if (failure == null) failure = rejected
                } catch (broken: IOException) {
                    if (failure == null) {
                        failure = ImportRejectedException("import_failed", broken.message.orEmpty())
                    }
                }
            }
            if (imported.isEmpty()) session.deleteRecursively()
            mainHandler.post {
                val rejected = failure
                if (imported.isEmpty() && rejected != null) {
                    reply { pending.error(rejected.code, rejected.message, null) }
                } else {
                    reply { pending.success(imported) }
                }
            }
        }
        return true
    }

    fun dispose() {
        channel.setMethodCallHandler(null)
        pendingPick = null
    }

    private fun startPick(result: MethodChannel.Result) {
        if (pendingPick != null) {
            result.error("picker_busy", "a picker is already open", null)
            return
        }
        val intent =
            Intent(Intent.ACTION_OPEN_DOCUMENT).apply {
                addCategory(Intent.CATEGORY_OPENABLE)
                // No storage permission: SAF hands over exactly the picked URIs.
                type = "*/*"
                putExtra(Intent.EXTRA_MIME_TYPES, arrayOf("audio/*", "video/*"))
                putExtra(Intent.EXTRA_ALLOW_MULTIPLE, true)
                addFlags(Intent.FLAG_GRANT_READ_URI_PERMISSION)
            }
        try {
            @Suppress("DEPRECATION")
            activity.startActivityForResult(intent, REQUEST_PICK)
        } catch (unavailable: ActivityNotFoundException) {
            result.error("picker_unavailable", "no document picker on this device", unavailable)
            return
        } catch (denied: SecurityException) {
            result.error("picker_unavailable", "document picker refused the request", denied)
            return
        }
        pendingPick = result
    }

    private fun drainShared(result: MethodChannel.Result) {
        executor.execute {
            val paths =
                try {
                    ShareInbox.drain(context).map { it.absolutePath }
                } catch (failure: IOException) {
                    mainHandler.post {
                        reply { result.error("drain_failed", failure.message, null) }
                    }
                    return@execute
                }
            mainHandler.post { reply { result.success(paths) } }
        }
    }

    /**
     * A reply into a messenger that is already gone (the engine was recreated
     * while the picker was open) must not crash the activity.
     */
    private fun reply(block: () -> Unit) {
        runCatching(block)
    }

    companion object {
        const val CHANNEL = "voxsten/picker"

        /** App-private home of picked copies; the app owns these files afterwards. */
        const val PICKED_DIR = "picked-imports"

        private const val REQUEST_PICK = 0x564B

        /**
         * Held across an activity recreation while the system picker is on
         * screen, so the Dart future is still answered instead of hanging.
         */
        private var pendingPick: MethodChannel.Result? = null
    }
}