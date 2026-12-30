package com.sello.app.media

import android.content.Context
import android.graphics.Bitmap
import android.media.MediaCodec
import android.media.MediaCodecInfo
import android.media.MediaCodecList
import android.media.MediaFormat
import android.media.MediaMetadataRetriever
import android.media.MediaMuxer
import android.os.SystemClock
import com.sello.app.model.BenchmarkResult
import com.sello.app.nativebridge.SelloNative
import java.io.File
import java.nio.ByteBuffer

/**
 * Benchmarks reales de **MP4 H.264 (`video/avc`)** y **WebM VP9 (`video/x-vnd.on2.vp9`)**
 * usando exclusivamente los códecs nativos del sistema operativo Android (`MediaCodec` + `MediaMuxer`).
 *
 * Ventaja clave: cero GPL (sin `x264` ni `ffmpeg`), aceleración por hardware del teléfono y
 * medición honesta de tamaño real, tiempos de *encode/decode* y fidelidad (`PSNR`, `MAE`, `MaxError`).
 */
object MediaCodecBenchmark {

    fun hasEncoder(mimeType: String): Boolean {
        val list = MediaCodecList(MediaCodecList.ALL_CODECS)
        return list.codecInfos.any { info ->
            info.isEncoder && info.supportedTypes.any { it.equals(mimeType, ignoreCase = true) }
        }
    }

    fun runCodec(
        context: Context,
        id: String,
        label: String,
        mimeType: String,
        muxerFormat: Int,
        extension: String,
        width: Int,
        height: Int,
        fps: Int,
        frameCount: Int,
        getFrame: (index: Int, outRgba: ByteArray) -> Boolean,
    ): BenchmarkResult {
        if (!hasEncoder(mimeType)) {
            return BenchmarkResult(
                id = id,
                label = label,
                category = "competitor",
                available = false,
                license = "Android OS",
                error = "Este dispositivo no tiene encoder $mimeType disponible",
            )
        }

        // Asegura dimensiones pares (requisito de I420/NV12 en MediaCodec).
        val w = if (width % 2 == 0) width else width - 1
        val h = if (height % 2 == 0) height else height - 1
        val rawBytes = w.toLong() * h.toLong() * 4L * frameCount.toLong()
        val outFile = File(context.cacheDir, "bench_${id}_${System.currentTimeMillis()}.$extension")

        var encoder: MediaCodec? = null
        var muxer: MediaMuxer? = null
        var muxerStarted = false
        var trackIndex = -1
        val frameRgba = ByteArray(width * height * 4)

        return try {
            val chosenColorFormat = pickColorFormat(mimeType)
                ?: return BenchmarkResult(
                    id = id,
                    label = label,
                    category = "competitor",
                    available = false,
                    license = "Android OS",
                    error = "Formato YUV420 no soportado por el encoder $mimeType",
                )

            val format = MediaFormat.createVideoFormat(mimeType, w, h).apply {
                setInteger(MediaFormat.KEY_COLOR_FORMAT, chosenColorFormat)
                // Bitrate alto para competir en calidad visual cercana a lossless dentro de MediaCodec.
                val bitrate = (w * h * fps * 2).coerceIn(1_500_000, 20_000_000)
                setInteger(MediaFormat.KEY_BIT_RATE, bitrate)
                setInteger(MediaFormat.KEY_FRAME_RATE, fps)
                setInteger(MediaFormat.KEY_I_FRAME_INTERVAL, 1)
            }

            encoder = MediaCodec.createEncoderByType(mimeType)
            encoder.configure(format, null, null, MediaCodec.CONFIGURE_FLAG_ENCODE)
            encoder.start()
            muxer = MediaMuxer(outFile.absolutePath, muxerFormat)

            val isSemiPlanar = chosenColorFormat ==
                MediaCodecInfo.CodecCapabilities.COLOR_FormatYUV420SemiPlanar
            val yuvBuf = ByteArray(w * h * 3 / 2)
            val info = MediaCodec.BufferInfo()
            val frameUs = 1_000_000L / fps.coerceAtLeast(1)

            val tEncStart = SystemClock.elapsedRealtimeNanos()
            for (i in 0 until frameCount) {
                if (!getFrame(i, frameRgba)) break
                rgbaToYuv420(frameRgba, width, height, w, h, yuvBuf, isSemiPlanar)

                val inIdx = encoder.dequeueInputBuffer(20_000)
                if (inIdx >= 0) {
                    val inBuf = encoder.getInputBuffer(inIdx)
                    if (inBuf != null) {
                        inBuf.clear()
                        inBuf.put(yuvBuf)
                        encoder.queueInputBuffer(inIdx, 0, yuvBuf.size, i * frameUs, 0)
                    }
                }
                drainEncoder(encoder, muxer, info, false, muxerStarted, trackIndex) { started, idx ->
                    muxerStarted = started
                    trackIndex = idx
                }
            }

            val eosIdx = encoder.dequeueInputBuffer(20_000)
            if (eosIdx >= 0) {
                encoder.queueInputBuffer(
                    eosIdx, 0, 0, frameCount * frameUs, MediaCodec.BUFFER_FLAG_END_OF_STREAM,
                )
            }
            drainEncoder(encoder, muxer, info, true, muxerStarted, trackIndex) { started, idx ->
                muxerStarted = started
                trackIndex = idx
            }
            val encodeMs = (SystemClock.elapsedRealtimeNanos() - tEncStart) / 1_000_000.0

            encoder.stop()
            encoder.release()
            encoder = null
            if (muxerStarted) {
                muxer.stop()
            }
            muxer.release()
            muxer = null

            val encodedBytes = outFile.length()
            if (encodedBytes <= 0L) {
                return BenchmarkResult(
                    id = id,
                    label = label,
                    category = "competitor",
                    available = false,
                    license = "Android OS",
                    error = "El encoder $mimeType no generó bytes de salida",
                )
            }

            // Decodificación real con MediaMetadataRetriever para medir tiempo y error vs original.
            val tDecStart = SystemClock.elapsedRealtimeNanos()
            val retriever = MediaMetadataRetriever()
            var sumAbs = 0.0
            var sumSq = 0.0
            var maxErr = 0
            var totalSamples = 0L
            val decRgba = ByteArray(w * h * 4)
            val decBuf = ByteBuffer.wrap(decRgba)
            try {
                retriever.setDataSource(outFile.absolutePath)
                for (i in 0 until frameCount) {
                    val bmp = retriever.getFrameAtTime(
                        i * frameUs,
                        MediaMetadataRetriever.OPTION_CLOSEST,
                    ) ?: continue
                    val argb = if (bmp.config != Bitmap.Config.ARGB_8888) {
                        val c = bmp.copy(Bitmap.Config.ARGB_8888, false)
                        bmp.recycle()
                        c
                    } else bmp
                    val scaled = if (argb.width != w || argb.height != h) {
                        val s = Bitmap.createScaledBitmap(argb, w, h, false)
                        argb.recycle()
                        s
                    } else argb
                    decBuf.rewind()
                    scaled.copyPixelsToBuffer(decBuf)
                    scaled.recycle()

                    if (getFrame(i, frameRgba)) {
                        if (SelloNative.isLoaded && width == w && height == h) {
                            val metrics = SelloNative.nativeCompareRgba(frameRgba, decRgba)
                            val n = decRgba.size.toLong()
                            sumAbs += metrics[0] * n
                            if (metrics[1].toInt() > maxErr) maxErr = metrics[1].toInt()
                            val mse = if (metrics[2] < 0.0) 0.0 else {
                                Math.pow(10.0, -metrics[2] / 10.0) * (255.0 * 255.0)
                            }
                            sumSq += mse * n
                            totalSamples += n
                        } else {
                            for (p in 0 until decRgba.size) {
                                val d = kotlin.math.abs((frameRgba[p].toInt() and 0xFF) - (decRgba[p].toInt() and 0xFF))
                                if (d > maxErr) maxErr = d
                                sumAbs += d
                                sumSq += d.toDouble() * d.toDouble()
                                totalSamples++
                            }
                        }
                    }
                }
            } finally {
                try {
                    retriever.release()
                } catch (_: Throwable) {
                }
            }
            val decodeMs = (SystemClock.elapsedRealtimeNanos() - tDecStart) / 1_000_000.0

            val mae = if (totalSamples > 0) sumAbs / totalSamples else 0.0
            val mse = if (totalSamples > 0) sumSq / totalSamples else 0.0
            val psnr = if (mse == 0.0) -1.0 else 10.0 * kotlin.math.log10((255.0 * 255.0) / mse)
            val ratio = if (encodedBytes > 0) rawBytes.toDouble() / encodedBytes.toDouble() else 0.0

            BenchmarkResult(
                id = id,
                label = label,
                category = "competitor",
                available = true,
                bytes = encodedBytes,
                rawBytes = rawBytes,
                ratio = ratio,
                encodeMs = encodeMs,
                decodeMs = decodeMs,
                bitExact = maxErr == 0,
                maxError = maxErr,
                mae = mae,
                psnrDb = psnr,
                hasAudio = false,
                license = "Android OS (sin GPL)",
                note = "Hardware/OS con pérdida (alta tasa, sin alfa)",
            )
        } catch (t: Throwable) {
            BenchmarkResult(
                id = id,
                label = label,
                category = "competitor",
                available = false,
                license = "Android OS",
                error = t.message ?: t.javaClass.simpleName,
            )
        } finally {
            try {
                encoder?.stop()
                encoder?.release()
            } catch (_: Throwable) {
            }
            try {
                if (muxerStarted) muxer?.stop()
                muxer?.release()
            } catch (_: Throwable) {
            }
            outFile.delete()
        }
    }

    private fun pickColorFormat(mimeType: String): Int? {
        val list = MediaCodecList(MediaCodecList.ALL_CODECS)
        for (info in list.codecInfos) {
            if (!info.isEncoder) continue
            if (info.supportedTypes.none { it.equals(mimeType, ignoreCase = true) }) continue
            val caps = try {
                info.getCapabilitiesForType(mimeType)
            } catch (_: Throwable) {
                continue
            }
            if (caps.colorFormats.contains(MediaCodecInfo.CodecCapabilities.COLOR_FormatYUV420SemiPlanar)) {
                return MediaCodecInfo.CodecCapabilities.COLOR_FormatYUV420SemiPlanar
            }
            if (caps.colorFormats.contains(MediaCodecInfo.CodecCapabilities.COLOR_FormatYUV420Planar)) {
                return MediaCodecInfo.CodecCapabilities.COLOR_FormatYUV420Planar
            }
        }
        return null
    }

    private fun drainEncoder(
        encoder: MediaCodec,
        muxer: MediaMuxer,
        info: MediaCodec.BufferInfo,
        endOfStream: Boolean,
        initialStarted: Boolean,
        initialTrackIndex: Int,
        onMuxerState: (started: Boolean, trackIndex: Int) -> Unit,
    ) {
        var started = initialStarted
        var trackIndex = initialTrackIndex
        var attempts = 0
        while (true) {
            val status = encoder.dequeueOutputBuffer(info, if (endOfStream) 10_000 else 0)
            when {
                status == MediaCodec.INFO_TRY_AGAIN_LATER -> {
                    if (!endOfStream || attempts++ > 40) break
                }
                status == MediaCodec.INFO_OUTPUT_FORMAT_CHANGED -> {
                    if (!started) {
                        trackIndex = muxer.addTrack(encoder.outputFormat)
                        muxer.start()
                        started = true
                        onMuxerState(started, trackIndex)
                    }
                }
                status >= 0 -> {
                    val encodedData = encoder.getOutputBuffer(status)
                    if (encodedData != null && (info.flags and MediaCodec.BUFFER_FLAG_CODEC_CONFIG) == 0 && info.size > 0 && started) {
                        encodedData.position(info.offset)
                        encodedData.limit(info.offset + info.size)
                        muxer.writeSampleData(trackIndex, encodedData, info)
                    }
                    encoder.releaseOutputBuffer(status, false)
                    if ((info.flags and MediaCodec.BUFFER_FLAG_END_OF_STREAM) != 0) break
                }
            }
        }
    }

    /** Conversión entera rápida RGBA8 -> YUV420 (NV12 semiplanar o I420 planar). */
    private fun rgbaToYuv420(
        rgba: ByteArray,
        srcW: Int,
        srcH: Int,
        dstW: Int,
        dstH: Int,
        out: ByteArray,
        semiPlanar: Boolean,
    ) {
        val frameSize = dstW * dstH
        var yIdx = 0
        var uvIdx = frameSize
        val vOffset = frameSize + frameSize / 4

        for (j in 0 until dstH) {
            val sj = j.coerceAtMost(srcH - 1)
            for (i in 0 until dstW) {
                val si = i.coerceAtMost(srcW - 1)
                val p = (sj * srcW + si) * 4
                val r = rgba[p].toInt() and 0xFF
                val g = rgba[p + 1].toInt() and 0xFF
                val b = rgba[p + 2].toInt() and 0xFF

                val y = ((66 * r + 129 * g + 25 * b + 128) shr 8) + 16
                out[yIdx++] = y.coerceIn(0, 255).toByte()

                if (j % 2 == 0 && i % 2 == 0) {
                    val u = ((-38 * r - 74 * g + 112 * b + 128) shr 8) + 128
                    val v = ((112 * r - 94 * g - 18 * b + 128) shr 8) + 128
                    if (semiPlanar) {
                        out[uvIdx++] = u.coerceIn(0, 255).toByte()
                        out[uvIdx++] = v.coerceIn(0, 255).toByte()
                    } else {
                        val cIdx = (j / 2) * (dstW / 2) + (i / 2)
                        out[frameSize + cIdx] = u.coerceIn(0, 255).toByte()
                        out[vOffset + cIdx] = v.coerceIn(0, 255).toByte()
                    }
                }
            }
        }
    }
}
