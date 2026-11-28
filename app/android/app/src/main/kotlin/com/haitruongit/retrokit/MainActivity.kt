package com.haitruongit.retrokit

import android.Manifest
import android.content.BroadcastReceiver
import android.content.Context
import android.content.Intent
import android.content.IntentFilter
import android.content.pm.PackageManager
import android.net.Uri
import android.os.Build
import android.os.Bundle
import android.os.Environment
import android.os.storage.StorageManager
import android.provider.Settings
import android.view.InputDevice
import android.view.KeyEvent
import android.view.MotionEvent
import android.view.WindowManager
import io.flutter.embedding.android.FlutterActivity
import io.flutter.embedding.engine.FlutterEngine
import io.flutter.plugin.common.EventChannel
import io.flutter.plugin.common.MethodChannel
import io.flutter.view.TextureRegistry
import java.io.File

/**
 * Màn hình duy nhất: Flutter vẽ giao diện; Kotlin lo phần chỉ nền tảng mới làm được:
 *  - Surface để lõi Rust vẽ game (TextureRegistry.SurfaceProducer -> JNI),
 *  - phím / cần analog của tay cầm khi đang chơi (chuyển thẳng sang Rust, không qua Flutter),
 *  - danh sách USB / thẻ nhớ, quyền đọc file.
 */
class MainActivity : FlutterActivity() {
    private var producer: TextureRegistry.SurfaceProducer? = null
    private var gameMode = false
    private var events: EventChannel.EventSink? = null

    private val mediaReceiver = object : BroadcastReceiver() {
        override fun onReceive(c: Context, i: Intent) { events?.success(mapOf("type" to "storage")) }
    }

    override fun onCreate(savedInstanceState: Bundle?) {
        super.onCreate(savedInstanceState)
        window.addFlags(WindowManager.LayoutParams.FLAG_KEEP_SCREEN_ON)
        NativeBridge // nạp libretrokit.so sớm
        val f = IntentFilter().apply {
            addAction(Intent.ACTION_MEDIA_MOUNTED)
            addAction(Intent.ACTION_MEDIA_UNMOUNTED)
            addAction(Intent.ACTION_MEDIA_REMOVED)
            addAction(Intent.ACTION_MEDIA_EJECT)
            addDataScheme("file")
        }
        if (Build.VERSION.SDK_INT >= 33) registerReceiver(mediaReceiver, f, Context.RECEIVER_EXPORTED) else registerReceiver(mediaReceiver, f)
    }

    override fun onDestroy() {
        try { unregisterReceiver(mediaReceiver) } catch (_: Exception) {}
        super.onDestroy()
    }

    override fun configureFlutterEngine(flutterEngine: FlutterEngine) {
        super.configureFlutterEngine(flutterEngine)
        val messenger = flutterEngine.dartExecutor.binaryMessenger
        EventChannel(messenger, "retrokit/events").setStreamHandler(object : EventChannel.StreamHandler {
            override fun onListen(arguments: Any?, sink: EventChannel.EventSink?) { events = sink }
            override fun onCancel(arguments: Any?) { events = null }
        })
        MethodChannel(messenger, "retrokit/platform").setMethodCallHandler { call, result ->
            when (call.method) {
                "storageRoots" -> result.success(storageRoots())
                "hasStorageAccess" -> result.success(hasStorage())
                "requestStorageAccess" -> { askStorage(); result.success(null) }
                "createSurface" -> {
                    val w = call.argument<Int>("width") ?: 640
                    val h = call.argument<Int>("height") ?: 480
                    producer?.release()
                    val p = flutterEngine.renderer.createSurfaceProducer()
                    p.setSize(w, h)
                    p.setCallback(object : TextureRegistry.SurfaceProducer.Callback {
                        override fun onSurfaceAvailable() { NativeBridge.setSurface(p.surface) }
                        override fun onSurfaceCleanup() { NativeBridge.clearSurface() }
                    })
                    producer = p
                    NativeBridge.setSurface(p.surface)
                    result.success(p.id())
                }
                "resizeSurface" -> {
                    val p = producer
                    if (p != null) {
                        p.setSize(call.argument<Int>("width") ?: 640, call.argument<Int>("height") ?: 480)
                        NativeBridge.setSurface(p.surface)
                    }
                    result.success(null)
                }
                "releaseSurface" -> {
                    NativeBridge.clearSurface()
                    producer?.release()
                    producer = null
                    result.success(null)
                }
                "setGameMode" -> { gameMode = call.argument<Boolean>("on") ?: false; result.success(null) }
                "exit" -> { finishAffinity(); result.success(null) }
                else -> result.notImplemented()
            }
        }
    }

    // ---------------- tay cầm / remote khi đang chơi ----------------
    private fun isGamepad(e: KeyEvent): Boolean {
        val s = e.source
        return (s and InputDevice.SOURCE_GAMEPAD) == InputDevice.SOURCE_GAMEPAD || (s and InputDevice.SOURCE_JOYSTICK) == InputDevice.SOURCE_JOYSTICK
    }

    override fun dispatchKeyEvent(event: KeyEvent): Boolean {
        if (gameMode) {
            val code = event.keyCode
            val down = event.action == KeyEvent.ACTION_DOWN
            // Back / Menu / nút Home của tay cầm: mở menu trong game (Flutter xử lý)
            if (code == KeyEvent.KEYCODE_BACK || code == KeyEvent.KEYCODE_ESCAPE || code == KeyEvent.KEYCODE_MENU || code == KeyEvent.KEYCODE_BUTTON_MODE) {
                if (down && event.repeatCount == 0) events?.success(mapOf("type" to "menu"))
                return true
            }
            if (event.action == KeyEvent.ACTION_MULTIPLE) return true
            if (NativeBridge.key(event.deviceId, isGamepad(event), code, down)) return true
        }
        return super.dispatchKeyEvent(event)
    }

    override fun dispatchGenericMotionEvent(event: MotionEvent): Boolean {
        if (gameMode && (event.source and InputDevice.SOURCE_JOYSTICK) == InputDevice.SOURCE_JOYSTICK && event.action == MotionEvent.ACTION_MOVE) {
            val d = event.deviceId
            for (axis in intArrayOf(MotionEvent.AXIS_X, MotionEvent.AXIS_Y, MotionEvent.AXIS_Z, MotionEvent.AXIS_RZ, MotionEvent.AXIS_HAT_X, MotionEvent.AXIS_HAT_Y)) {
                NativeBridge.axis(d, axis, event.getAxisValue(axis))
            }
            return true
        }
        return super.dispatchGenericMotionEvent(event)
    }

    // ---------------- USB / bộ nhớ ----------------
    private fun hasStorage(): Boolean = when {
        Build.VERSION.SDK_INT >= 30 -> Environment.isExternalStorageManager()
        Build.VERSION.SDK_INT >= 23 -> checkSelfPermission(Manifest.permission.READ_EXTERNAL_STORAGE) == PackageManager.PERMISSION_GRANTED
        else -> true
    }

    private fun askStorage() {
        if (hasStorage()) return
        if (Build.VERSION.SDK_INT >= 30) {
            for (a in listOf(Settings.ACTION_MANAGE_APP_ALL_FILES_ACCESS_PERMISSION, Settings.ACTION_MANAGE_ALL_FILES_ACCESS_PERMISSION, Settings.ACTION_APPLICATION_DETAILS_SETTINGS)) {
                try {
                    val i = Intent(a)
                    if (a != Settings.ACTION_MANAGE_ALL_FILES_ACCESS_PERMISSION) i.data = Uri.parse("package:$packageName")
                    startActivity(i)
                    return
                } catch (_: Exception) { }
            }
        } else if (Build.VERSION.SDK_INT >= 23) {
            requestPermissions(arrayOf(Manifest.permission.READ_EXTERNAL_STORAGE), 1)
        }
    }

    override fun onRequestPermissionsResult(requestCode: Int, permissions: Array<out String>, grantResults: IntArray) {
        super.onRequestPermissionsResult(requestCode, permissions, grantResults)
        events?.success(mapOf("type" to "storage"))
    }

    override fun onResume() {
        super.onResume()
        events?.success(mapOf("type" to "resume"))
    }

    override fun onPause() {
        events?.success(mapOf("type" to "pause"))
        super.onPause()
    }

    /** USB / thẻ nhớ đang gắn + bộ nhớ trong. */
    private fun storageRoots(): List<Map<String, Any>> {
        val out = mutableListOf<Map<String, Any>>()
        val seen = mutableSetOf<String>()
        var n = 1
        if (Build.VERSION.SDK_INT >= 24) {
            try {
                val sm = getSystemService(Context.STORAGE_SERVICE) as StorageManager
                for (v in sm.storageVolumes) {
                    if (!v.isRemovable || v.state != Environment.MEDIA_MOUNTED) continue
                    val dir: File? = if (Build.VERSION.SDK_INT >= 30) v.directory else try {
                        v.javaClass.getMethod("getPathFile").invoke(v) as File
                    } catch (_: Exception) { v.uuid?.let { File("/storage/$it") } }
                    if (dir != null && dir.isDirectory && seen.add(dir.absolutePath)) {
                        out.add(mapOf("id" to "usb$n", "name" to (v.getDescription(this) ?: "USB $n"), "path" to dir.absolutePath, "removable" to true))
                        n++
                    }
                }
            } catch (_: Exception) { }
        }
        File("/storage").listFiles()?.sortedBy { it.name }?.forEach { d ->
            if (d.name in setOf("emulated", "self", "sdcard0", "sdcard") || !d.isDirectory || d.list() == null) return@forEach
            if (seen.add(d.absolutePath)) { out.add(mapOf("id" to "usb$n", "name" to "USB $n", "path" to d.absolutePath, "removable" to true)); n++ }
        }
        val internal = Environment.getExternalStorageDirectory()
        if (internal != null && internal.isDirectory) out.add(mapOf("id" to "internal", "name" to "Bộ nhớ máy", "path" to internal.absolutePath, "removable" to false))
        return out
    }
}
