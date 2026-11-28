package com.haitruongit.retrokit

import android.view.Surface

/** Hàm JNI của lõi Rust (libretrokit.so). Flutter (dart:ffi) dùng chung thư viện này. */
object NativeBridge {
    init {
        System.loadLibrary("retrokit")
    }

    @JvmStatic external fun setSurface(surface: Surface)
    @JvmStatic external fun clearSurface()
    /** Trả về true nếu là nút game (đã chuyển cho lõi). */
    @JvmStatic external fun key(device: Int, gamepad: Boolean, keyCode: Int, down: Boolean): Boolean
    @JvmStatic external fun axis(device: Int, axis: Int, value: Float)
}
