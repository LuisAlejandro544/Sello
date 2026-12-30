package com.sello.app.ui.screens

import android.graphics.Bitmap
import android.media.AudioAttributes
import android.media.AudioFormat
import android.media.AudioTrack
import androidx.compose.foundation.Image
import androidx.compose.foundation.background
import androidx.compose.foundation.border
import androidx.compose.foundation.clickable
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.PaddingValues
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.aspectRatio
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.layout.width
import androidx.compose.foundation.lazy.LazyColumn
import androidx.compose.foundation.shape.CircleShape
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.material.icons.Icons
import androidx.compose.material.icons.rounded.ArrowBack
import androidx.compose.material.icons.rounded.GraphicEq
import androidx.compose.material.icons.rounded.Info
import androidx.compose.material.icons.rounded.Pause
import androidx.compose.material.icons.rounded.PlayArrow
import androidx.compose.material.icons.rounded.Repeat
import androidx.compose.material.icons.rounded.SkipNext
import androidx.compose.material.icons.rounded.SkipPrevious
import androidx.compose.material.icons.rounded.VolumeOff
import androidx.compose.material.icons.rounded.VolumeUp
import androidx.compose.material3.Button
import androidx.compose.material3.ButtonDefaults
import androidx.compose.material3.CircularProgressIndicator
import androidx.compose.material3.FilterChip
import androidx.compose.material3.Icon
import androidx.compose.material3.IconButton
import androidx.compose.material3.Slider
import androidx.compose.material3.SliderDefaults
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.DisposableEffect
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableDoubleStateOf
import androidx.compose.runtime.mutableFloatStateOf
import androidx.compose.runtime.mutableIntStateOf
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.FilterQuality
import androidx.compose.ui.graphics.asImageBitmap
import androidx.compose.ui.layout.ContentScale
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import com.sello.app.data.SelloRepository
import com.sello.app.model.PlayerHeader
import com.sello.app.model.formatBytes
import com.sello.app.model.formatDuration
import com.sello.app.nativebridge.SelloNative
import com.sello.app.ui.components.CheckerboardBackground
import com.sello.app.ui.components.KeyValueRow
import com.sello.app.ui.components.MetricChip
import com.sello.app.ui.components.StudioCard
import com.sello.app.ui.theme.SelloAmber
import com.sello.app.ui.theme.SelloCoral
import com.sello.app.ui.theme.SelloEmerald
import com.sello.app.ui.theme.SelloIndigo
import com.sello.app.ui.theme.SelloTeal
import com.sello.app.ui.theme.SelloTextMuted
import com.sello.app.ui.theme.SelloTextPrimary
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.channels.Channel
import kotlinx.coroutines.delay
import kotlinx.coroutines.isActive
import kotlinx.coroutines.launch
import kotlinx.coroutines.withContext
import java.io.File
import java.nio.ByteBuffer
import java.util.Locale

private enum class CanvasBackdrop(val label: String, val color: Color) {
    CHECKER("Tablero", Color.Transparent),
    DARK("Oscuro", Color(0xFF0A0D14)),
    LIGHT("Claro", Color(0xFFE2E8F0)),
    BLUE("Azul", Color(0xFF0F2942)),
}

@Composable
fun PlayerScreen(
    repository: SelloRepository,
    filePath: String?,
    onBack: () -> Unit,
    onOpenInspector: (String) -> Unit,
) {
    val file = remember(filePath) { filePath?.let { File(it) } }
    var header by remember { mutableStateOf<PlayerHeader?>(null) }
    var currentBitmap by remember { mutableStateOf<Bitmap?>(null) }
    var currentFrame by remember { mutableIntStateOf(0) }
    var currentTimestampMs by remember { mutableIntStateOf(0) }
    var isCurrentKeyframe by remember { mutableStateOf(true) }
    var isPlaying by remember { mutableStateOf(true) }
    var loopEnabled by remember { mutableStateOf(true) }
    var audioEnabled by remember { mutableStateOf(true) }
    var speed by remember { mutableFloatStateOf(1f) }
    var backdrop by remember { mutableStateOf(CanvasBackdrop.CHECKER) }
    var lastDecodeMs by remember { mutableDoubleStateOf(0.0) }
    var actualFps by remember { mutableDoubleStateOf(0.0) }
    var errorMsg by remember { mutableStateOf<String?>(null) }
    var pendingSeekFrame by remember { mutableStateOf<Int?>(null) }
    var stepRequest by remember { mutableIntStateOf(0) }

    if (file == null || !file.exists()) {
        Box(
            modifier = Modifier
                .fillMaxSize()
                .padding(24.dp),
            contentAlignment = Alignment.Center,
        ) {
            StudioCard {
                Column(
                    modifier = Modifier.padding(24.dp),
                    horizontalAlignment = Alignment.CenterHorizontally,
                    verticalArrangement = Arrangement.spacedBy(12.dp),
                ) {
                    Text("Selecciona un sticker .sllo desde la Galería", color = SelloTextPrimary, fontWeight = FontWeight.Bold)
                    Text(
                        "El reproductor decodifica video y audio PCM16 en streaming directamente con nuestro núcleo Rust.",
                        color = SelloTextMuted,
                        fontSize = 13.sp,
                    )
                    Button(onClick = onBack, colors = ButtonDefaults.buttonColors(containerColor = SelloTeal)) {
                        Text("Ir a Galería")
                    }
                }
            }
        }
        return
    }

    // Bucle de reproducción real en hilo IO usando `StreamingDecoder` + `AudioTrack`.
    LaunchedEffect(file.absolutePath) {
        if (!SelloNative.isLoaded) {
            errorMsg = SelloNative.loadError ?: "libsello_jni.so no cargada"
            return@LaunchedEffect
        }
        withContext(Dispatchers.IO) {
            val handle = SelloNative.nativeOpenPlayer(file.absolutePath)
            if (handle == 0L) {
                errorMsg = "No se pudo abrir ${file.name} (cabecera o CRC32 inválido)"
                return@withContext
            }

            var audioTrack: AudioTrack? = null
            var audioQueue: Channel<ShortArray>? = null
            var audioJob: kotlinx.coroutines.Job? = null
            try {
                val hdrJson = SelloNative.nativeGetPlayerHeader(handle)
                val hdr = repository.parsePlayerHeader(hdrJson)
                if (hdr == null) {
                    errorMsg = "Cabecera .sllo ilegible"
                    return@withContext
                }
                header = hdr

                val rgbaBuf = ByteArray(hdr.width * hdr.height * 4)
                val audioBuf = ShortArray(16384)
                val metaBuf = IntArray(4)
                val bitmaps = arrayOf(
                    Bitmap.createBitmap(hdr.width, hdr.height, Bitmap.Config.ARGB_8888),
                    Bitmap.createBitmap(hdr.width, hdr.height, Bitmap.Config.ARGB_8888),
                )
                var bmpIdx = 0

                if (hdr.hasAudio && hdr.audioChannels > 0 && hdr.audioSampleRate > 0) {
                    val chConfig = if (hdr.audioChannels == 1) {
                        AudioFormat.CHANNEL_OUT_MONO
                    } else {
                        AudioFormat.CHANNEL_OUT_STEREO
                    }
                    val minBuf = AudioTrack.getMinBufferSize(
                        hdr.audioSampleRate,
                        chConfig,
                        AudioFormat.ENCODING_PCM_16BIT,
                    ).coerceAtLeast(4096)
                    val track = AudioTrack.Builder()
                        .setAudioAttributes(
                            AudioAttributes.Builder()
                                .setUsage(AudioAttributes.USAGE_MEDIA)
                                .setContentType(AudioAttributes.CONTENT_TYPE_MUSIC)
                                .build(),
                        )
                        .setAudioFormat(
                            AudioFormat.Builder()
                                .setEncoding(AudioFormat.ENCODING_PCM_16BIT)
                                .setSampleRate(hdr.audioSampleRate)
                                .setChannelMask(chConfig)
                                .build(),
                        )
                        .setBufferSizeInBytes(minBuf * 4)
                        .setTransferMode(AudioTrack.MODE_STREAM)
                        .build()
                    track.play()
                    audioTrack = track

                    // Cola dedicada e hilo propio para que decodificación/delay de video nunca corten el audio.
                    val queue = Channel<ShortArray>(capacity = 32)
                    audioQueue = queue
                    audioJob = launch(Dispatchers.IO) {
                        for (pcm in queue) {
                            if (!isActive) break
                            if (audioEnabled && isPlaying && pcm.isNotEmpty()) {
                                if (track.playState != AudioTrack.PLAYSTATE_PLAYING) {
                                    track.play()
                                }
                                track.write(pcm, 0, pcm.size)
                            }
                        }
                    }
                }

                var fpsWindowStart = System.nanoTime()
                var fpsWindowFrames = 0
                var lastFrameShownNs = 0L

                while (isActive) {
                    val reqSeek = pendingSeekFrame
                    if (reqSeek != null) {
                        pendingSeekFrame = null
                        SelloNative.nativeSeekFrame(handle, reqSeek.coerceIn(0, (hdr.frameCount - 1).coerceAtLeast(0)))
                        while (audioQueue?.tryReceive()?.isSuccess == true) {
                            // Descarta chunks de audio anteriores al salto.
                        }
                        audioTrack?.pause()
                        audioTrack?.flush()
                        if (isPlaying && audioEnabled) audioTrack?.play()
                        lastFrameShownNs = 0L
                    }

                    val step = stepRequest
                    if (!isPlaying && step == 0) {
                        if (audioTrack?.playState == AudioTrack.PLAYSTATE_PLAYING) {
                            audioTrack.pause()
                        }
                        delay(25)
                        continue
                    }
                    if (step < 0) {
                        stepRequest = 0
                        val target = (currentFrame - 1).coerceAtLeast(0)
                        SelloNative.nativeSeekFrame(handle, target)
                    } else if (step > 0) {
                        stepRequest = 0
                    }

                    val tDec0 = System.nanoTime()
                    val evType = SelloNative.nativeNextEvent(handle, rgbaBuf, audioBuf, metaBuf)
                    val decMs = (System.nanoTime() - tDec0) / 1_000_000.0

                    when (evType) {
                        1 -> {
                            val targetBmp = bitmaps[bmpIdx]
                            bmpIdx = 1 - bmpIdx
                            targetBmp.copyPixelsFromBuffer(ByteBuffer.wrap(rgbaBuf))

                            val frameIntervalNs =
                                ((1_000_000_000.0 * hdr.fpsDen) / (hdr.fpsNum.coerceAtLeast(1) * speed.coerceAtLeast(0.25f))).toLong()
                            val now = System.nanoTime()
                            if (lastFrameShownNs > 0 && isPlaying) {
                                val waitMs = (frameIntervalNs - (now - lastFrameShownNs)) / 1_000_000L
                                if (waitMs > 1L) delay(waitMs)
                            }
                            lastFrameShownNs = System.nanoTime()

                            fpsWindowFrames++
                            val winElapsedSec = (lastFrameShownNs - fpsWindowStart) / 1_000_000_000.0
                            if (winElapsedSec >= 0.5) {
                                actualFps = fpsWindowFrames / winElapsedSec
                                fpsWindowFrames = 0
                                fpsWindowStart = lastFrameShownNs
                            }

                            currentBitmap = targetBmp
                            currentFrame = metaBuf[0]
                            currentTimestampMs = metaBuf[1]
                            isCurrentKeyframe = metaBuf[2] == 1
                            lastDecodeMs = decMs
                        }
                        2 -> {
                            val count = metaBuf[1]
                            if (audioEnabled && isPlaying && count > 0 && audioQueue != null) {
                                audioQueue.trySend(audioBuf.copyOf(count))
                            }
                        }
                        0 -> {
                            if (loopEnabled || hdr.loop) {
                                SelloNative.nativeSeekFrame(handle, 0)
                                lastFrameShownNs = 0L
                            } else {
                                isPlaying = false
                                SelloNative.nativeSeekFrame(handle, 0)
                            }
                        }
                        else -> {
                            errorMsg = "Error decodificando chunk (CRC32 o stream corrupto)"
                            break
                        }
                    }
                }
            } finally {
                audioQueue?.close()
                audioJob?.cancel()
                try {
                    audioTrack?.stop()
                    audioTrack?.release()
                } catch (_: Throwable) {
                }
                SelloNative.nativeClosePlayer(handle)
            }
        }
    }

    DisposableEffect(Unit) {
        onDispose { isPlaying = false }
    }

    LazyColumn(
        modifier = Modifier.fillMaxSize(),
        contentPadding = PaddingValues(16.dp),
        verticalArrangement = Arrangement.spacedBy(12.dp),
    ) {
        item {
            Row(
                modifier = Modifier.fillMaxWidth(),
                verticalAlignment = Alignment.CenterVertically,
                horizontalArrangement = Arrangement.SpaceBetween,
            ) {
                Row(verticalAlignment = Alignment.CenterVertically, modifier = Modifier.weight(1f)) {
                    IconButton(onClick = onBack) {
                        Icon(Icons.Rounded.ArrowBack, contentDescription = "Volver", tint = SelloTextPrimary)
                    }
                    Column {
                        Text(
                            text = file.nameWithoutExtension,
                            color = SelloTextPrimary,
                            fontWeight = FontWeight.Bold,
                            fontSize = 16.sp,
                            maxLines = 1,
                        )
                        Text(
                            text = header?.let {
                                "${it.width}×${it.height} · ${String.format(Locale.US, "%.0f", it.fps)} fps · ${formatBytes(file.length())}"
                            } ?: "Abriendo stream Rust...",
                            color = SelloTextMuted,
                            fontSize = 12.sp,
                        )
                    }
                }
                IconButton(onClick = { onOpenInspector(file.absolutePath) }) {
                    Icon(Icons.Rounded.Info, contentDescription = "Inspeccionar", tint = SelloTeal)
                }
            }
        }

        if (errorMsg != null) {
            item {
                StudioCard {
                    Text(errorMsg!!, color = SelloCoral, modifier = Modifier.padding(16.dp), fontSize = 13.sp)
                }
            }
        }

        // Lienzo principal de reproducción
        item {
            val aspect = header?.let { it.width.toFloat() / it.height.coerceAtLeast(1).toFloat() } ?: 1f
            Box(
                modifier = Modifier
                    .fillMaxWidth()
                    .aspectRatio(aspect.coerceIn(0.65f, 1.5f))
                    .clip(RoundedCornerShape(20.dp))
                    .border(1.dp, Color(0xFF2B3850), RoundedCornerShape(20.dp))
                    .background(backdrop.color)
                    .clickable { isPlaying = !isPlaying },
                contentAlignment = Alignment.Center,
            ) {
                if (backdrop == CanvasBackdrop.CHECKER) {
                    CheckerboardBackground(modifier = Modifier.fillMaxSize(), cellSize = 14.dp)
                }
                val bmp = currentBitmap
                if (bmp != null) {
                    Image(
                        bitmap = bmp.asImageBitmap(),
                        contentDescription = "Fotograma .sllo",
                        contentScale = ContentScale.Fit,
                        filterQuality = FilterQuality.None,
                        modifier = Modifier.fillMaxSize(),
                    )
                } else {
                    CircularProgressIndicator(color = SelloTeal)
                }

                // Etiqueta superior discreta I/P frame
                Row(
                    modifier = Modifier
                        .align(Alignment.TopStart)
                        .padding(10.dp),
                    horizontalArrangement = Arrangement.spacedBy(6.dp),
                ) {
                    MetricChip(
                        text = if (isCurrentKeyframe) "I-FRAME" else "P-FRAME",
                        accent = if (isCurrentKeyframe) SelloAmber else SelloTeal,
                    )
                    MetricChip(
                        text = "${String.format(Locale.US, "%.1f", actualFps)} fps",
                        accent = SelloEmerald,
                    )
                }
            }
        }

        // Selector de fondo para inspeccionar transparencia
        item {
            Row(
                modifier = Modifier.fillMaxWidth(),
                horizontalArrangement = Arrangement.spacedBy(8.dp),
            ) {
                CanvasBackdrop.entries.forEach { bg ->
                    FilterChip(
                        selected = backdrop == bg,
                        onClick = { backdrop = bg },
                        label = { Text(bg.label, fontSize = 11.sp) },
                        modifier = Modifier.weight(1f),
                    )
                }
            }
        }

        // Controles de reproducción y seek IDX1
        item {
            StudioCard {
                Column(modifier = Modifier.padding(14.dp), verticalArrangement = Arrangement.spacedBy(8.dp)) {
                    val totalFrames = (header?.frameCount ?: 1).coerceAtLeast(1)
                    Slider(
                        value = currentFrame.toFloat().coerceIn(0f, (totalFrames - 1).coerceAtLeast(0).toFloat()),
                        onValueChange = { pendingSeekFrame = it.toInt() },
                        valueRange = 0f..(totalFrames - 1).coerceAtLeast(1).toFloat(),
                        colors = SliderDefaults.colors(thumbColor = SelloTeal, activeTrackColor = SelloTeal),
                    )
                    Row(
                        modifier = Modifier.fillMaxWidth(),
                        horizontalArrangement = Arrangement.SpaceBetween,
                    ) {
                        Text(
                            "Frame ${currentFrame + 1} / $totalFrames",
                            color = SelloTextMuted,
                            fontSize = 11.sp,
                        )
                        Text(
                            "${formatDuration(currentTimestampMs.toLong())} / ${formatDuration(header?.durationMs ?: 0L)}",
                            color = SelloTextMuted,
                            fontSize = 11.sp,
                        )
                    }

                    Row(
                        modifier = Modifier.fillMaxWidth(),
                        horizontalArrangement = Arrangement.SpaceEvenly,
                        verticalAlignment = Alignment.CenterVertically,
                    ) {
                        IconButton(onClick = { loopEnabled = !loopEnabled }) {
                            Icon(
                                Icons.Rounded.Repeat,
                                contentDescription = "Bucle",
                                tint = if (loopEnabled) SelloTeal else SelloTextMuted,
                            )
                        }
                        IconButton(onClick = {
                            isPlaying = false
                            stepRequest = -1
                        }) {
                            Icon(Icons.Rounded.SkipPrevious, contentDescription = "Anterior", tint = SelloTextPrimary)
                        }
                        Box(
                            modifier = Modifier
                                .size(54.dp)
                                .clip(CircleShape)
                                .background(SelloTeal)
                                .clickable { isPlaying = !isPlaying },
                            contentAlignment = Alignment.Center,
                        ) {
                            Icon(
                                imageVector = if (isPlaying) Icons.Rounded.Pause else Icons.Rounded.PlayArrow,
                                contentDescription = if (isPlaying) "Pausar" else "Reproducir",
                                tint = Color(0xFF042F2E),
                                modifier = Modifier.size(30.dp),
                            )
                        }
                        IconButton(onClick = {
                            isPlaying = false
                            stepRequest = 1
                        }) {
                            Icon(Icons.Rounded.SkipNext, contentDescription = "Siguiente", tint = SelloTextPrimary)
                        }
                        IconButton(onClick = { audioEnabled = !audioEnabled }) {
                            Icon(
                                if (audioEnabled) Icons.Rounded.VolumeUp else Icons.Rounded.VolumeOff,
                                contentDescription = "Audio",
                                tint = if (audioEnabled && (header?.hasAudio == true)) SelloAmber else SelloTextMuted,
                            )
                        }
                    }

                    Row(
                        modifier = Modifier.fillMaxWidth(),
                        horizontalArrangement = Arrangement.spacedBy(8.dp),
                        verticalAlignment = Alignment.CenterVertically,
                    ) {
                        Text("Velocidad:", color = SelloTextMuted, fontSize = 12.sp)
                        listOf(0.5f, 1f, 2f).forEach { sp ->
                            FilterChip(
                                selected = speed == sp,
                                onClick = { speed = sp },
                                label = { Text("${sp}×", fontSize = 12.sp) },
                            )
                        }
                    }
                }
            }
        }

        // Telemetría de decodificación en vivo
        item {
            StudioCard {
                Column(modifier = Modifier.padding(14.dp)) {
                    Row(verticalAlignment = Alignment.CenterVertically, horizontalArrangement = Arrangement.spacedBy(6.dp)) {
                        Icon(Icons.Rounded.GraphicEq, contentDescription = null, tint = SelloTeal, modifier = Modifier.size(18.dp))
                        Text("Rendimiento del decodificador Rust", color = SelloTextPrimary, fontWeight = FontWeight.Bold, fontSize = 14.sp)
                    }
                    Spacer(modifier = Modifier.height(8.dp))
                    KeyValueRow("Tiempo último decode", String.format(Locale.US, "%.2f ms", lastDecodeMs), SelloTeal)
                    KeyValueRow("FPS real alcanzado", String.format(Locale.US, "%.1f fps", actualFps), SelloEmerald)
                    KeyValueRow("Modo", if ((header?.epsilon ?: 0) == 0) "Lossless bit a bit (ε=0)" else "Near-lossless (ε=${header?.epsilon})", SelloAmber)
                    KeyValueRow(
                        "Audio PCM16",
                        if (header?.hasAudio == true) "${header!!.audioSampleRate} Hz · ${header!!.audioChannels} ch" else "Sin pista de audio",
                        SelloIndigo,
                    )
                    KeyValueRow("Índice temporal IDX1", "${header?.indexEntries ?: 0} entradas verificadas (CRC32)", SelloEmerald)
                }
            }
        }
    }
}
