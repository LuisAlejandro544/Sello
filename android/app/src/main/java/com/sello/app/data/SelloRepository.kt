package com.sello.app.data

import android.app.ActivityManager
import android.content.Context
import android.content.Intent
import android.graphics.Bitmap
import android.media.MediaFormat
import android.net.Uri
import android.os.Build
import android.os.Process
import androidx.core.content.FileProvider
import com.sello.app.media.MediaCodecBenchmark
import com.sello.app.model.BenchmarkResult
import com.sello.app.model.DeviceDiagnostics
import com.sello.app.model.PlayerHeader
import com.sello.app.model.StickerInspection
import com.sello.app.model.StickerItem
import com.sello.app.nativebridge.SelloNative
import com.sello.app.nativebridge.WebpBenchNative
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.withContext
import org.json.JSONObject
import java.io.File
import java.nio.ByteBuffer

/**
 * Repositorio local para gestionar archivos `.sllo`, miniaturas decodificadas por Rust,
 * inspección estructural, diagnósticos de dispositivo y envío de reportes por `FileProvider`.
 */
class SelloRepository(private val context: Context) {

    val stickersDir: File by lazy {
        File(context.filesDir, "stickers").apply { mkdirs() }
    }

    suspend fun listStickers(): List<StickerItem> = withContext(Dispatchers.IO) {
        if (!SelloNative.isLoaded) return@withContext emptyList()
        val files = stickersDir.listFiles { f -> f.isFile && f.extension.equals("sllo", true) }
            ?.sortedByDescending { it.lastModified() }
            ?: emptyList()

        files.mapNotNull { file ->
            val info = inspectFileInternal(file.absolutePath) ?: return@mapNotNull null
            val thumb = decodeThumbnail(file.absolutePath, 144)
            StickerItem(
                file = file,
                name = file.nameWithoutExtension,
                sizeBytes = file.length(),
                width = info.width,
                height = info.height,
                fps = info.fps,
                frameCount = info.frameCount,
                durationMs = info.durationMs,
                hasAudio = info.hasAudio,
                epsilon = info.epsilon,
                cleanAlpha = info.cleanAlpha,
                crcOk = info.crcOk,
                thumbnail = thumb,
            )
        }
    }

    suspend fun generateDemoSticker(
        name: String,
        scene: Int,
        width: Int = 256,
        height: Int = 256,
        frames: Int = 30,
        fps: Int = 30,
        withAudio: Boolean = true,
        epsilon: Int = 0,
        cleanAlpha: Boolean = false,
    ): Result<File> = withContext(Dispatchers.IO) {
        if (!SelloNative.isLoaded) {
            return@withContext Result.failure(IllegalStateException(SelloNative.loadError ?: "libsello_jni.so no cargada"))
        }
        val outFile = File(stickersDir, "$name.sllo")
        val json = SelloNative.nativeGenerateDemo(
            outFile.absolutePath, scene, width, height, frames, fps, withAudio, epsilon, cleanAlpha,
        )
        val obj = JSONObject(json)
        if (!obj.optBoolean("ok", false)) {
            return@withContext Result.failure(IllegalStateException(obj.optString("error", "Error generando demo")))
        }
        Result.success(outFile)
    }

    suspend fun importSlloFromUri(uri: Uri, suggestedName: String): Result<File> =
        withContext(Dispatchers.IO) {
            try {
                val safeName = suggestedName
                    .removeSuffix(".sllo")
                    .replace(Regex("[^a-zA-Z0-9._-]"), "_")
                    .ifBlank { "sticker_${System.currentTimeMillis()}" }
                val dest = File(stickersDir, "$safeName.sllo")
                context.contentResolver.openInputStream(uri)?.use { input ->
                    dest.outputStream().use { output -> input.copyTo(output) }
                } ?: return@withContext Result.failure(IllegalStateException("No se pudo abrir el archivo"))

                val check = inspectFileInternal(dest.absolutePath)
                if (check == null) {
                    dest.delete()
                    return@withContext Result.failure(IllegalArgumentException("El archivo no es un .sllo válido"))
                }
                Result.success(dest)
            } catch (t: Throwable) {
                Result.failure(t)
            }
        }

    suspend fun inspectFile(path: String): StickerInspection? = withContext(Dispatchers.IO) {
        inspectFileInternal(path)
    }

    private fun inspectFileInternal(path: String): StickerInspection? {
        if (!SelloNative.isLoaded) return null
        val json = try {
            SelloNative.nativeInspectFile(path)
        } catch (_: Throwable) {
            return null
        }
        val obj = try {
            JSONObject(json)
        } catch (_: Throwable) {
            return null
        }
        if (!obj.optBoolean("ok", false)) return null
        val kfArr = obj.optJSONArray("keyframes")
        val kfs = buildList {
            if (kfArr != null) {
                for (i in 0 until kfArr.length()) add(kfArr.getInt(i))
            }
        }
        val f = File(path)
        return StickerInspection(
            filePath = path,
            fileName = f.name,
            width = obj.optInt("width"),
            height = obj.optInt("height"),
            fpsNum = obj.optInt("fpsNum"),
            fpsDen = obj.optInt("fpsDen"),
            fps = obj.optDouble("fps"),
            frameCount = obj.optInt("frameCount"),
            durationMs = obj.optLong("durationMs"),
            gopSize = obj.optInt("gopSize"),
            epsilon = obj.optInt("epsilon"),
            audioChannels = obj.optInt("audioChannels"),
            audioSampleRate = obj.optInt("audioSampleRate"),
            hasAudio = obj.optBoolean("hasAudio"),
            isNearLossless = obj.optBoolean("isNearLossless"),
            cleanAlpha = obj.optBoolean("cleanAlpha"),
            loop = obj.optBoolean("loop"),
            totalBytes = obj.optLong("totalBytes"),
            rawVideoBytes = obj.optLong("rawVideoBytes"),
            ratio = obj.optDouble("ratio"),
            keyframeCount = obj.optInt("keyframeCount"),
            deltaFrameCount = obj.optInt("deltaFrameCount"),
            audioChunkCount = obj.optInt("audioChunkCount"),
            videoPayloadBytes = obj.optLong("videoPayloadBytes"),
            audioPayloadBytes = obj.optLong("audioPayloadBytes"),
            indexEntries = obj.optInt("indexEntries"),
            crcOk = obj.optBoolean("crcOk"),
            keyframes = kfs,
        )
    }

    private fun decodeThumbnail(path: String, maxDim: Int): Bitmap? {
        return try {
            val buf = ByteArray(maxDim * maxDim * 4)
            val dims = SelloNative.nativeRenderThumbnail(path, buf, maxDim) ?: return null
            if (dims.size < 2 || dims[0] <= 0 || dims[1] <= 0) return null
            val bmp = Bitmap.createBitmap(dims[0], dims[1], Bitmap.Config.ARGB_8888)
            bmp.copyPixelsFromBuffer(ByteBuffer.wrap(buf, 0, dims[0] * dims[1] * 4))
            bmp
        } catch (_: Throwable) {
            null
        }
    }

    fun deleteSticker(file: File): Boolean = file.delete()

    fun shareSticker(file: File) {
        val uri = FileProvider.getUriForFile(
            context,
            "${context.packageName}.fileprovider",
            file,
        )
        val intent = Intent(Intent.ACTION_SEND).apply {
            type = "application/octet-stream"
            putExtra(Intent.EXTRA_STREAM, uri)
            addFlags(Intent.FLAG_GRANT_READ_URI_PERMISSION or Intent.FLAG_ACTIVITY_NEW_TASK)
        }
        context.startActivity(Intent.createChooser(intent, "Compartir sticker .sllo").addFlags(Intent.FLAG_ACTIVITY_NEW_TASK))
    }

    fun shareTextReport(title: String, text: String) {
        val intent = Intent(Intent.ACTION_SEND).apply {
            type = "text/plain"
            putExtra(Intent.EXTRA_SUBJECT, title)
            putExtra(Intent.EXTRA_TEXT, text)
            addFlags(Intent.FLAG_ACTIVITY_NEW_TASK)
        }
        context.startActivity(Intent.createChooser(intent, "Compartir reporte").addFlags(Intent.FLAG_ACTIVITY_NEW_TASK))
    }

    fun parsePlayerHeader(json: String): PlayerHeader? {
        val obj = try {
            JSONObject(json)
        } catch (_: Throwable) {
            return null
        }
        if (!obj.optBoolean("ok", false)) return null
        return PlayerHeader(
            width = obj.optInt("width"),
            height = obj.optInt("height"),
            fpsNum = obj.optInt("fpsNum"),
            fpsDen = obj.optInt("fpsDen"),
            fps = obj.optDouble("fps"),
            frameCount = obj.optInt("frameCount"),
            durationMs = obj.optLong("durationMs"),
            gopSize = obj.optInt("gopSize"),
            epsilon = obj.optInt("epsilon"),
            audioChannels = obj.optInt("audioChannels"),
            audioSampleRate = obj.optInt("audioSampleRate"),
            hasAudio = obj.optBoolean("hasAudio"),
            cleanAlpha = obj.optBoolean("cleanAlpha"),
            loop = obj.optBoolean("loop"),
            indexEntries = obj.optInt("indexEntries"),
        )
    }

    fun parseBenchJson(fallbackId: String, fallbackLabel: String, json: String): BenchmarkResult {
        return try {
            val obj = JSONObject(json)
            if (!obj.optBoolean("ok", false)) {
                return BenchmarkResult(
                    id = fallbackId,
                    label = fallbackLabel,
                    category = if (fallbackId.startsWith("sello")) "sello" else "competitor",
                    available = false,
                    error = obj.optString("error", "Error ejecutando benchmark"),
                )
            }
            BenchmarkResult(
                id = obj.optString("id", fallbackId),
                label = obj.optString("label", fallbackLabel),
                category = obj.optString("category", "competitor"),
                available = obj.optBoolean("available", true),
                bytes = obj.optLong("bytes"),
                rawBytes = obj.optLong("rawBytes"),
                ratio = obj.optDouble("ratio"),
                encodeMs = obj.optDouble("encodeMs"),
                decodeMs = obj.optDouble("decodeMs"),
                bitExact = obj.optBoolean("bitExact"),
                maxError = obj.optInt("maxError"),
                mae = obj.optDouble("mae"),
                psnrDb = obj.optDouble("psnrDb", 0.0),
                hasAudio = obj.optBoolean("hasAudio"),
                license = obj.optString("license"),
                note = obj.optString("note"),
            )
        } catch (t: Throwable) {
            BenchmarkResult(
                id = fallbackId,
                label = fallbackLabel,
                category = "competitor",
                available = false,
                error = t.message ?: "JSON inválido",
            )
        }
    }

    fun getDeviceDiagnostics(): DeviceDiagnostics {
        val am = context.getSystemService(Context.ACTIVITY_SERVICE) as ActivityManager
        val memInfo = ActivityManager.MemoryInfo()
        am.getMemoryInfo(memInfo)

        return DeviceDiagnostics(
            abiList = Build.SUPPORTED_ABIS.toList(),
            is64Bit = Process.is64Bit(),
            cpuCores = Runtime.getRuntime().availableProcessors(),
            totalRamMb = memInfo.totalMem / (1024L * 1024L),
            availableRamMb = memInfo.availMem / (1024L * 1024L),
            androidVersion = Build.VERSION.RELEASE ?: "?",
            sdkInt = Build.VERSION.SDK_INT,
            deviceModel = "${Build.MANUFACTURER} ${Build.MODEL}",
            selloNativeLoaded = SelloNative.isLoaded,
            selloNativeInfo = if (SelloNative.isLoaded) SelloNative.nativeVersion() else (SelloNative.loadError ?: "No cargada"),
            webpNativeLoaded = WebpBenchNative.isLoaded,
            webpNativeInfo = if (WebpBenchNative.isLoaded) WebpBenchNative.nativeWebpVersion() else (WebpBenchNative.loadError ?: "No cargada"),
            hasAvcEncoder = MediaCodecBenchmark.hasEncoder(MediaFormat.MIMETYPE_VIDEO_AVC),
            hasVp9Encoder = MediaCodecBenchmark.hasEncoder(MediaFormat.MIMETYPE_VIDEO_VP9),
        )
    }
}
