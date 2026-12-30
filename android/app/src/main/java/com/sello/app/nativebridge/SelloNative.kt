package com.sello.app.nativebridge

/**
 * Puente JNI directo hacia `libsello_jni.so` (núcleo puro Rust `sello` + competidores
 * aislados APNG/GIF de licencia MIT/Apache-2.0). Sin fallbacks simulados en Kotlin.
 */
object SelloNative {
    @Volatile
    var isLoaded: Boolean = false
        private set

    @Volatile
    var loadError: String? = null
        private set

    init {
        try {
            System.loadLibrary("sello_jni")
            isLoaded = true
        } catch (t: Throwable) {
            loadError = t.message ?: t.javaClass.simpleName
        }
    }

    external fun nativeVersion(): String

    external fun nativeGenerateDemo(
        outputPath: String,
        scene: Int,
        width: Int,
        height: Int,
        frames: Int,
        fps: Int,
        withAudio: Boolean,
        epsilon: Int,
        cleanAlpha: Boolean,
    ): String

    external fun nativeInspectFile(filePath: String): String

    external fun nativeRenderThumbnail(
        filePath: String,
        outRgba: ByteArray,
        maxDim: Int,
    ): IntArray?

    external fun nativeOpenPlayer(filePath: String): Long

    external fun nativeGetPlayerHeader(handle: Long): String

    /**
     * Devuelve `1` si entregó video en [rgbaOut], `2` si entregó audio PCM16 en [audioOut],
     * `0` en EOF o `-1` si ocurrió un error.
     */
    external fun nativeNextEvent(
        handle: Long,
        rgbaOut: ByteArray,
        audioOut: ShortArray,
        metaOut: IntArray,
    ): Int

    external fun nativeSeekFrame(handle: Long, frameIndex: Int): Boolean

    external fun nativeClosePlayer(handle: Long)

    external fun nativeEncodeStart(
        outputPath: String,
        width: Int,
        height: Int,
        fpsNum: Int,
        fpsDen: Int,
        epsilon: Int,
        gopSize: Int,
        cleanAlpha: Boolean,
        loopPlayback: Boolean,
        audioChannels: Int,
        audioSampleRate: Int,
        audioSamples: ShortArray?,
    ): Long

    external fun nativeEncodePushFrame(handle: Long, rgba: ByteArray): Boolean

    external fun nativeEncodeFinish(handle: Long): String

    external fun nativeEncodeCancel(handle: Long)

    external fun nativeCreateSyntheticBenchSession(
        scene: Int,
        width: Int,
        height: Int,
        frames: Int,
        fps: Int,
        withAudio: Boolean,
    ): Long

    external fun nativeCreateEmptyBenchSession(
        width: Int,
        height: Int,
        fpsNum: Int,
        fpsDen: Int,
        audioChannels: Int,
        audioSampleRate: Int,
        audioSamples: ShortArray?,
    ): Long

    external fun nativeAddBenchFrame(handle: Long, rgba: ByteArray): Boolean

    external fun nativeGetBenchFrame(handle: Long, index: Int, outRgba: ByteArray): Boolean

    external fun nativeGetBenchFrameCount(handle: Long): Int

    external fun nativeFreeBenchSession(handle: Long)

    external fun nativeBenchSello(
        handle: Long,
        epsilon: Int,
        cleanAlpha: Boolean,
        gopSize: Int,
        includeAudio: Boolean,
    ): String

    external fun nativeBenchApng(handle: Long): String

    external fun nativeBenchGif(handle: Long): String

    /** Devuelve `[mae, maxError, psnr (-1 si infinito)]`. */
    external fun nativeCompareRgba(orig: ByteArray, decoded: ByteArray): DoubleArray
}
