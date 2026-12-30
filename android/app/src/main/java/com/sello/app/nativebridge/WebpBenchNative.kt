package com.sello.app.nativebridge

/**
 * Puente JNI directo hacia `libsello_webp.so` (`libwebp v1.6.0`, BSD-3-Clause).
 * Se usa únicamente en la pantalla de Benchmarks para comparar Sello contra
 * WebP animado sin pérdida real; no forma parte del formato `.sllo`.
 */
object WebpBenchNative {
    @Volatile
    var isLoaded: Boolean = false
        private set

    @Volatile
    var loadError: String? = null
        private set

    init {
        try {
            System.loadLibrary("sello_webp")
            isLoaded = true
        } catch (t: Throwable) {
            loadError = t.message ?: t.javaClass.simpleName
        }
    }

    external fun nativeWebpVersion(): String

    external fun nativeBenchWebpLossless(
        allFramesRgba: ByteArray,
        width: Int,
        height: Int,
        frameCount: Int,
        fpsNum: Int,
        fpsDen: Int,
        method: Int,
    ): String
}
