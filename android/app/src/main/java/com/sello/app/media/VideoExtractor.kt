package com.sello.app.media

import android.content.Context
import android.graphics.Bitmap
import android.media.MediaCodec
import android.media.MediaExtractor
import android.media.MediaFormat
import android.media.MediaMetadataRetriever
import android.net.Uri
import android.os.Build
import java.nio.ByteBuffer
import kotlin.math.min
import kotlin.math.roundToInt

/** Metadatos rápidos de un video seleccionado desde la galería del teléfono. */
data class SelectedVideoInfo(
    val uri: Uri,
    val displayName: String,
    val width: Int,
    val height: Int,
    val durationMs: Long,
    val frameRate: Int,
    val hasAudio: Boolean,
    val sampleRate: Int,
    val channels: Int,
)

/** Audio PCM16 extraído de un video real con `MediaCodec` (sin GPL ni FFmpeg). */
data class ExtractedAudio(
    val sampleRate: Int,
    val channels: Int,
    val samples: ShortArray,
)

/**
 * Extractor nativo Android (`MediaMetadataRetriever` + `MediaExtractor` + `MediaCodec`)
 * compatible desde `minSdk = 24`, sin dependencias copyleft ni FFmpeg incrustado.
 */
object VideoExtractor {

    fun inspectVideo(context: Context, uri: Uri, displayName: String): SelectedVideoInfo? {
        val retriever = MediaMetadataRetriever()
        return try {
            retriever.setDataSource(context, uri)
            val w = retriever.extractMetadata(MediaMetadataRetriever.METADATA_KEY_VIDEO_WIDTH)
                ?.toIntOrNull() ?: 0
            val h = retriever.extractMetadata(MediaMetadataRetriever.METADATA_KEY_VIDEO_HEIGHT)
                ?.toIntOrNull() ?: 0
            val dur = retriever.extractMetadata(MediaMetadataRetriever.METADATA_KEY_DURATION)
                ?.toLongOrNull() ?: 0L
            val rot = retriever.extractMetadata(MediaMetadataRetriever.METADATA_KEY_VIDEO_ROTATION)
                ?.toIntOrNull() ?: 0
            val (rw, rh) = if (rot == 90 || rot == 270) h to w else w to h

            var hasAudio = false
            var sampleRate = 0
            var channels = 0
            var detectedFps = 0
            val extractor = MediaExtractor()
            try {
                extractor.setDataSource(context, uri, null)
                for (i in 0 until extractor.trackCount) {
                    val fmt = extractor.getTrackFormat(i)
                    val mime = fmt.getString(MediaFormat.KEY_MIME) ?: continue
                    if (mime.startsWith("video/") && detectedFps <= 0) {
                        detectedFps = readFrameRate(fmt)
                    } else if (mime.startsWith("audio/") && !hasAudio) {
                        hasAudio = true
                        sampleRate = if (fmt.containsKey(MediaFormat.KEY_SAMPLE_RATE)) {
                            fmt.getInteger(MediaFormat.KEY_SAMPLE_RATE)
                        } else 0
                        channels = if (fmt.containsKey(MediaFormat.KEY_CHANNEL_COUNT)) {
                            fmt.getInteger(MediaFormat.KEY_CHANNEL_COUNT).coerceIn(1, 2)
                        } else 0
                    }
                }
            } finally {
                extractor.release()
            }

            if (detectedFps <= 0 && dur > 0L && Build.VERSION.SDK_INT >= Build.VERSION_CODES.P) {
                val frameCount = retriever.extractMetadata(MediaMetadataRetriever.METADATA_KEY_VIDEO_FRAME_COUNT)
                    ?.toLongOrNull() ?: 0L
                if (frameCount > 1L) {
                    detectedFps = ((frameCount * 1000.0) / dur.toDouble()).roundToInt().coerceIn(1, 60)
                }
            }

            if (rw <= 0 || rh <= 0) null
            else SelectedVideoInfo(uri, displayName, rw, rh, dur, detectedFps, hasAudio, sampleRate, channels)
        } catch (_: Throwable) {
            null
        } finally {
            try {
                retriever.release()
            } catch (_: Throwable) {
            }
        }
    }

    /** Lee `KEY_FRAME_RATE` tolerando implementaciones que lo guardan como `Int` o `Float`. */
    private fun readFrameRate(fmt: MediaFormat): Int {
        if (!fmt.containsKey(MediaFormat.KEY_FRAME_RATE)) return 0
        return try {
            fmt.getInteger(MediaFormat.KEY_FRAME_RATE).coerceIn(0, 60)
        } catch (_: Throwable) {
            try {
                fmt.getFloat(MediaFormat.KEY_FRAME_RATE).roundToInt().coerceIn(0, 60)
            } catch (_: Throwable) {
                0
            }
        }
    }

    /** Evita duplicar fotogramas cuando el usuario pide más FPS que los reales del origen. */
    fun clampTargetFps(sourceFps: Int, requestedFps: Int): Int {
        val req = requestedFps.coerceIn(1, 60)
        return if (sourceFps in 1..60 && req > sourceFps) sourceFps else req
    }

    /**
     * Calcula dimensiones escaladas que caben dentro de `maxDim × maxDim`
     * conservando la proporción y asegurando valores pares (`>= 16`).
     */
    fun computeScaledSize(srcW: Int, srcH: Int, maxDim: Int): Pair<Int, Int> {
        val clampedMax = maxDim.coerceIn(16, 1024)
        val scale = min(clampedMax.toFloat() / srcW.coerceAtLeast(1), clampedMax.toFloat() / srcH.coerceAtLeast(1))
        var w = (srcW * scale).roundToInt().coerceIn(16, clampedMax)
        var h = (srcH * scale).roundToInt().coerceIn(16, clampedMax)
        if (w % 2 != 0) w = (w - 1).coerceAtLeast(16)
        if (h % 2 != 0) h = (h - 1).coerceAtLeast(16)
        return w to h
    }

    /**
     * Extrae fotogramas `RGBA8` a un FPS objetivo usando `MediaMetadataRetriever`
     * (compatible desde API 24 y sin problemas de formato YUV propietario por fabricante).
     */
    fun extractFramesRgba(
        context: Context,
        uri: Uri,
        targetW: Int,
        targetH: Int,
        fps: Int,
        startMs: Long,
        maxDurationMs: Long,
        maxFrames: Int,
        onFrame: (index: Int, total: Int, rgba: ByteArray) -> Boolean,
    ): Int {
        val retriever = MediaMetadataRetriever()
        val outRgba = ByteArray(targetW * targetH * 4)
        val byteBuf = ByteBuffer.wrap(outRgba)
        var count = 0
        try {
            retriever.setDataSource(context, uri)
            val totalDurMs = retriever.extractMetadata(MediaMetadataRetriever.METADATA_KEY_DURATION)
                ?.toLongOrNull() ?: maxDurationMs
            val usableDur = (totalDurMs - startMs).coerceAtLeast(0L).coerceAtMost(maxDurationMs)
            val frameStepUs = 1_000_000L / fps.coerceIn(1, 60)
            val expectedFrames = (((usableDur * 1000L) / frameStepUs).toInt() + 1)
                .coerceIn(1, maxFrames)

            for (i in 0 until expectedFrames) {
                val timeUs = (startMs * 1000L) + i * frameStepUs
                val rawBmp = retriever.getFrameAtTime(timeUs, MediaMetadataRetriever.OPTION_CLOSEST)
                    ?: continue
                val argbBmp = if (rawBmp.config != Bitmap.Config.ARGB_8888) {
                    val copy = rawBmp.copy(Bitmap.Config.ARGB_8888, false)
                    rawBmp.recycle()
                    copy
                } else {
                    rawBmp
                }
                val scaled = if (argbBmp.width != targetW || argbBmp.height != targetH) {
                    val s = Bitmap.createScaledBitmap(argbBmp, targetW, targetH, true)
                    argbBmp.recycle()
                    s
                } else {
                    argbBmp
                }
                byteBuf.rewind()
                scaled.copyPixelsToBuffer(byteBuf)
                scaled.recycle()

                val keepGoing = onFrame(i, expectedFrames, outRgba)
                count++
                if (!keepGoing) break
            }
        } finally {
            try {
                retriever.release()
            } catch (_: Throwable) {
            }
        }
        return count
    }

    /**
     * Decodifica la pista de audio del video a `PCM16` (mono o estéreo) en el tramo `[startMs, startMs + durationMs]`.
     */
    fun extractAudioPcm16(
        context: Context,
        uri: Uri,
        startMs: Long,
        durationMs: Long,
    ): ExtractedAudio? {
        val extractor = MediaExtractor()
        var codec: MediaCodec? = null
        return try {
            extractor.setDataSource(context, uri, null)
            var audioTrackIndex = -1
            var format: MediaFormat? = null
            for (i in 0 until extractor.trackCount) {
                val fmt = extractor.getTrackFormat(i)
                val mime = fmt.getString(MediaFormat.KEY_MIME) ?: continue
                if (mime.startsWith("audio/")) {
                    audioTrackIndex = i
                    format = fmt
                    break
                }
            }
            if (audioTrackIndex < 0 || format == null) return null

            val mime = format.getString(MediaFormat.KEY_MIME) ?: return null
            val sampleRate = format.getInteger(MediaFormat.KEY_SAMPLE_RATE)
            val srcChannels = format.getInteger(MediaFormat.KEY_CHANNEL_COUNT).coerceAtLeast(1)
            val dstChannels = srcChannels.coerceIn(1, 2)

            extractor.selectTrack(audioTrackIndex)
            val startUs = startMs * 1000L
            val endUs = (startMs + durationMs) * 1000L
            if (startUs > 0) {
                extractor.seekTo(startUs, MediaExtractor.SEEK_TO_PREVIOUS_SYNC)
            }

            codec = MediaCodec.createDecoderByType(mime)
            codec.configure(format, null, null, 0)
            codec.start()

            val info = MediaCodec.BufferInfo()
            val outChunks = ArrayList<ShortArray>()
            var totalSamples = 0
            val maxSamples = ((sampleRate.toLong() * durationMs * dstChannels) / 1000L)
                .coerceAtMost(24L * 1024L * 1024L).toInt()
            var inputDone = false
            var outputDone = false

            while (!outputDone && totalSamples < maxSamples) {
                if (!inputDone) {
                    val inIdx = codec.dequeueInputBuffer(10_000)
                    if (inIdx >= 0) {
                        val inBuf = codec.getInputBuffer(inIdx)
                        if (inBuf != null) {
                            val sampleSize = extractor.readSampleData(inBuf, 0)
                            if (sampleSize < 0) {
                                codec.queueInputBuffer(
                                    inIdx, 0, 0, 0, MediaCodec.BUFFER_FLAG_END_OF_STREAM,
                                )
                                inputDone = true
                            } else {
                                val pts = extractor.sampleTime
                                codec.queueInputBuffer(inIdx, 0, sampleSize, pts, 0)
                                if (pts > endUs) {
                                    inputDone = true
                                }
                                extractor.advance()
                            }
                        }
                    }
                }

                val outIdx = codec.dequeueOutputBuffer(info, 10_000)
                if (outIdx >= 0) {
                    val outBuf = codec.getOutputBuffer(outIdx)
                    if (outBuf != null && info.size > 0 && info.presentationTimeUs >= startUs) {
                        outBuf.position(info.offset)
                        outBuf.limit(info.offset + info.size)
                        val shortBuf = outBuf.order(java.nio.ByteOrder.nativeOrder()).asShortBuffer()
                        val rawCount = shortBuf.remaining()
                        val rawShorts = ShortArray(rawCount)
                        shortBuf.get(rawShorts)

                        val converted = if (srcChannels == dstChannels) {
                            rawShorts
                        } else {
                            val frameCount = rawCount / srcChannels
                            val dst = ShortArray(frameCount * dstChannels)
                            for (f in 0 until frameCount) {
                                dst[f * dstChannels] = rawShorts[f * srcChannels]
                                if (dstChannels == 2) {
                                    dst[f * dstChannels + 1] = rawShorts[f * srcChannels + 1]
                                }
                            }
                            dst
                        }

                        val remaining = (maxSamples - totalSamples).coerceAtLeast(0)
                        val take = min(converted.size, remaining)
                        if (take > 0) {
                            outChunks.add(if (take == converted.size) converted else converted.copyOf(take))
                            totalSamples += take
                        }
                    }
                    codec.releaseOutputBuffer(outIdx, false)
                    if ((info.flags and MediaCodec.BUFFER_FLAG_END_OF_STREAM) != 0 ||
                        info.presentationTimeUs > endUs
                    ) {
                        outputDone = true
                    }
                }
            }

            if (totalSamples == 0) return null
            val merged = ShortArray(totalSamples)
            var offset = 0
            for (chunk in outChunks) {
                System.arraycopy(chunk, 0, merged, offset, chunk.size)
                offset += chunk.size
            }
            ExtractedAudio(sampleRate, dstChannels, merged)
        } catch (_: Throwable) {
            null
        } finally {
            try {
                codec?.stop()
                codec?.release()
            } catch (_: Throwable) {
            }
            extractor.release()
        }
    }
}
