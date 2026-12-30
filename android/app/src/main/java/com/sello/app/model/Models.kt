package com.sello.app.model

import android.graphics.Bitmap
import java.io.File
import java.util.Locale

/** Elemento listado en la galería local de stickers `.sllo`. */
data class StickerItem(
    val file: File,
    val name: String,
    val sizeBytes: Long,
    val width: Int,
    val height: Int,
    val fps: Double,
    val frameCount: Int,
    val durationMs: Long,
    val hasAudio: Boolean,
    val epsilon: Int,
    val cleanAlpha: Boolean,
    val crcOk: Boolean,
    val thumbnail: Bitmap? = null,
)

/** Cabecera y resumen estructural devuelto por `StreamingDecoder`. */
data class PlayerHeader(
    val width: Int,
    val height: Int,
    val fpsNum: Int,
    val fpsDen: Int,
    val fps: Double,
    val frameCount: Int,
    val durationMs: Long,
    val gopSize: Int,
    val epsilon: Int,
    val audioChannels: Int,
    val audioSampleRate: Int,
    val hasAudio: Boolean,
    val cleanAlpha: Boolean,
    val loop: Boolean,
    val indexEntries: Int,
)

/** Inspección técnica detallada de un archivo `.sllo`. */
data class StickerInspection(
    val filePath: String,
    val fileName: String,
    val width: Int,
    val height: Int,
    val fpsNum: Int,
    val fpsDen: Int,
    val fps: Double,
    val frameCount: Int,
    val durationMs: Long,
    val gopSize: Int,
    val epsilon: Int,
    val audioChannels: Int,
    val audioSampleRate: Int,
    val hasAudio: Boolean,
    val isNearLossless: Boolean,
    val cleanAlpha: Boolean,
    val loop: Boolean,
    val totalBytes: Long,
    val rawVideoBytes: Long,
    val ratio: Double,
    val keyframeCount: Int,
    val deltaFrameCount: Int,
    val audioChunkCount: Int,
    val videoPayloadBytes: Long,
    val audioPayloadBytes: Long,
    val indexEntries: Int,
    val crcOk: Boolean,
    val keyframes: List<Int>,
)

/** Resultado individual dentro de una ejecución comparativa de Benchmarks. */
data class BenchmarkResult(
    val id: String,
    val label: String,
    val category: String, // "sello" | "competitor"
    val available: Boolean,
    val bytes: Long = 0,
    val rawBytes: Long = 0,
    val ratio: Double = 0.0,
    val encodeMs: Double = 0.0,
    val decodeMs: Double = 0.0,
    val bitExact: Boolean = false,
    val maxError: Int = 0,
    val mae: Double = 0.0,
    val psnrDb: Double = 0.0, // -1.0 representa infinito (lossless exacto)
    val hasAudio: Boolean = false,
    val license: String = "",
    val note: String = "",
    val error: String? = null,
)

/** Tipo de origen para la batería de Benchmarks. */
enum class BenchmarkSource(val label: String) {
    SYNTH_GRAPHIC("Gráfico sintético"),
    SYNTH_VIDEO("Video sintético"),
    REAL_VIDEO("Video de galería"),
}

/** Métrica seleccionada en las barras comparativas del Benchmark. */
enum class BenchmarkMetric(val label: String) {
    SIZE("Tamaño (KB)"),
    ENCODE("Encode (ms)"),
    DECODE("Decode (ms)"),
    PSNR("Fidelidad (PSNR)"),
}

/** Información del dispositivo y librerías nativas cargadas. */
data class DeviceDiagnostics(
    val abiList: List<String>,
    val is64Bit: Boolean,
    val cpuCores: Int,
    val totalRamMb: Long,
    val availableRamMb: Long,
    val androidVersion: String,
    val sdkInt: Int,
    val deviceModel: String,
    val selloNativeLoaded: Boolean,
    val selloNativeInfo: String,
    val webpNativeLoaded: Boolean,
    val webpNativeInfo: String,
    val hasAvcEncoder: Boolean,
    val hasVp9Encoder: Boolean,
)

/** Formatea tamaños en bytes a unidades legibles (`B`, `KB`, `MB`). */
fun formatBytes(bytes: Long): String {
    return when {
        bytes >= 1024L * 1024L -> String.format(Locale.US, "%.2f MB", bytes / (1024.0 * 1024.0))
        bytes >= 1024L -> String.format(Locale.US, "%.1f KB", bytes / 1024.0)
        else -> "$bytes B"
    }
}

fun formatDuration(ms: Long): String {
    val totalSec = ms / 1000.0
    return String.format(Locale.US, "%.2f s", totalSec)
}

fun formatPsnr(psnrDb: Double): String {
    return when {
        psnrDb < 0.0 -> "∞ (exacto)"
        psnrDb <= 0.0 -> "0.0 dB"
        else -> String.format(Locale.US, "%.2f dB", psnrDb)
    }
}
