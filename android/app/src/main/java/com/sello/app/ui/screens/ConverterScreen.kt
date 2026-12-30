package com.sello.app.ui.screens

import android.net.Uri
import android.provider.OpenableColumns
import androidx.activity.compose.rememberLauncherForActivityResult
import androidx.activity.result.contract.ActivityResultContracts
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.PaddingValues
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.layout.width
import androidx.compose.foundation.lazy.LazyColumn
import androidx.compose.material.icons.Icons
import androidx.compose.material.icons.rounded.MovieCreation
import androidx.compose.material.icons.rounded.PlayArrow
import androidx.compose.material.icons.rounded.Transform
import androidx.compose.material.icons.rounded.VideoLibrary
import androidx.compose.material3.Button
import androidx.compose.material3.ButtonDefaults
import androidx.compose.material3.FilterChip
import androidx.compose.material3.Icon
import androidx.compose.material3.LinearProgressIndicator
import androidx.compose.material3.OutlinedButton
import androidx.compose.material3.OutlinedTextField
import androidx.compose.material3.Slider
import androidx.compose.material3.SliderDefaults
import androidx.compose.material3.Switch
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableFloatStateOf
import androidx.compose.runtime.mutableIntStateOf
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.rememberCoroutineScope
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.platform.LocalContext
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import com.sello.app.data.SelloRepository
import com.sello.app.media.SelectedVideoInfo
import com.sello.app.media.VideoExtractor
import com.sello.app.model.formatBytes
import com.sello.app.model.formatDuration
import com.sello.app.nativebridge.SelloNative
import com.sello.app.ui.components.KeyValueRow
import com.sello.app.ui.components.MetricChip
import com.sello.app.ui.components.SectionHeader
import com.sello.app.ui.components.StudioCard
import com.sello.app.ui.theme.SelloAmber
import com.sello.app.ui.theme.SelloCoral
import com.sello.app.ui.theme.SelloEmerald
import com.sello.app.ui.theme.SelloTeal
import com.sello.app.ui.theme.SelloTextMuted
import com.sello.app.ui.theme.SelloTextPrimary
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.launch
import kotlinx.coroutines.withContext
import org.json.JSONObject
import java.io.File
import kotlin.math.roundToInt

@Composable
fun ConverterScreen(
    repository: SelloRepository,
    onOpenPlayer: (String) -> Unit,
) {
    val context = LocalContext.current
    val scope = rememberCoroutineScope()

    var selectedVideo by remember { mutableStateOf<SelectedVideoInfo?>(null) }
    var outputName by remember { mutableStateOf("mi_sticker") }
    var presetDim by remember { mutableIntStateOf(512) }
    var targetFps by remember { mutableFloatStateOf(30f) }
    var startSec by remember { mutableFloatStateOf(0f) }
    var durationSec by remember { mutableFloatStateOf(4f) }
    var epsilon by remember { mutableFloatStateOf(0f) }
    var gopSize by remember { mutableFloatStateOf(30f) }
    var cleanAlpha by remember { mutableStateOf(true) }
    var includeAudio by remember { mutableStateOf(true) }

    var converting by remember { mutableStateOf(false) }
    var progress by remember { mutableFloatStateOf(0f) }
    var statusText by remember { mutableStateOf("") }
    var errorMsg by remember { mutableStateOf<String?>(null) }
    var resultPath by remember { mutableStateOf<String?>(null) }
    var resultSummary by remember { mutableStateOf<String?>(null) }

    val videoPicker = rememberLauncherForActivityResult(
        contract = ActivityResultContracts.OpenDocument(),
    ) { uri: Uri? ->
        if (uri == null) return@rememberLauncherForActivityResult
        scope.launch {
            errorMsg = null
            resultPath = null
            resultSummary = null
            val name = queryVideoName(context, uri) ?: "video.mp4"
            val info = withContext(Dispatchers.IO) { VideoExtractor.inspectVideo(context, uri, name) }
            if (info == null) {
                errorMsg = "No se pudo leer el video seleccionado"
            } else {
                selectedVideo = info
                outputName = info.displayName.substringBeforeLast('.').replace(Regex("[^a-zA-Z0-9_-]"), "_").take(24)
                durationSec = (info.durationMs / 1000f).coerceIn(1f, 15f)
                if (info.frameRate > 0) {
                    targetFps = VideoExtractor.clampTargetFps(info.frameRate, targetFps.roundToInt()).toFloat()
                }
            }
        }
    }

    LazyColumn(
        modifier = Modifier.fillMaxSize(),
        contentPadding = PaddingValues(16.dp),
        verticalArrangement = Arrangement.spacedBy(12.dp),
    ) {
        item {
            SectionHeader(
                title = "Convertidor a .sllo (sin GPL)",
                subtitle = "Extrae frames y audio con MediaCodec del sistema y codifica en streaming directo en Rust.",
            )
        }

        // Selección de video
        item {
            StudioCard {
                Column(modifier = Modifier.padding(16.dp), verticalArrangement = Arrangement.spacedBy(10.dp)) {
                    Button(
                        onClick = { videoPicker.launch(arrayOf("video/*")) },
                        enabled = !converting,
                        colors = ButtonDefaults.buttonColors(containerColor = SelloTeal),
                        modifier = Modifier.fillMaxWidth(),
                    ) {
                        Icon(Icons.Rounded.VideoLibrary, contentDescription = null)
                        Spacer(modifier = Modifier.width(8.dp))
                        Text(if (selectedVideo == null) "Elegir video de la galería" else "Cambiar video")
                    }

                    val vid = selectedVideo
                    if (vid != null) {
                        val (sw, sh) = VideoExtractor.computeScaledSize(vid.width, vid.height, presetDim)
                        val effPreviewFps = VideoExtractor.clampTargetFps(vid.frameRate, targetFps.roundToInt())
                        KeyValueRow("Archivo", vid.displayName)
                        KeyValueRow("Resolución original", "${vid.width}×${vid.height}")
                        KeyValueRow(
                            "FPS original",
                            if (vid.frameRate > 0) "${vid.frameRate} fps (tope sin duplicar)" else "Desconocido (máx. 60)",
                            if (vid.frameRate > 0) SelloAmber else SelloTextMuted,
                        )
                        KeyValueRow("Salida .sllo", "${sw}×${sh} · $effPreviewFps fps", SelloTeal)
                        KeyValueRow("Duración", formatDuration(vid.durationMs))
                        KeyValueRow("Audio detectado", if (vid.hasAudio) "${vid.sampleRate} Hz · ${vid.channels} ch" else "No", if (vid.hasAudio) SelloEmerald else SelloTextMuted)
                    } else {
                        Text(
                            "El pipeline es 100% nativo Android + Rust (no usa FFmpeg ni x264).",
                            color = SelloTextMuted,
                            fontSize = 12.sp,
                        )
                    }
                }
            }
        }

        // Parámetros de codificación
        item {
            StudioCard {
                Column(modifier = Modifier.padding(16.dp), verticalArrangement = Arrangement.spacedBy(10.dp)) {
                    Text("Perfil y parámetros", color = SelloTextPrimary, fontWeight = FontWeight.Bold, fontSize = 14.sp)

                    OutlinedTextField(
                        value = outputName,
                        onValueChange = { outputName = it.replace(Regex("[^a-zA-Z0-9_-]"), "_") },
                        label = { Text("Nombre de salida (.sllo)") },
                        singleLine = true,
                        modifier = Modifier.fillMaxWidth(),
                    )

                    Text("Resolución máxima:", color = SelloTextMuted, fontSize = 12.sp)
                    Row(horizontalArrangement = Arrangement.spacedBy(8.dp)) {
                        listOf(256 to "256 Pequeño", 512 to "512 Típico", 1024 to "1024 Grande").forEach { (dim, label) ->
                            FilterChip(
                                selected = presetDim == dim,
                                onClick = { presetDim = dim },
                                label = { Text(label, fontSize = 11.sp) },
                            )
                        }
                    }

                    val sourceFps = selectedVideo?.frameRate ?: 0
                    val maxSliderFps = if (sourceFps in 1..60) sourceFps else 60
                    val effSliderFps = VideoExtractor.clampTargetFps(sourceFps, targetFps.roundToInt())
                    Text(
                        if (sourceFps in 1..60) "FPS objetivo: $effSliderFps (máx. real: $sourceFps)"
                        else "FPS objetivo: $effSliderFps",
                        color = SelloTextMuted,
                        fontSize = 12.sp,
                    )
                    if (maxSliderFps > 10) {
                        Slider(
                            value = targetFps.coerceIn(10f, maxSliderFps.toFloat()),
                            onValueChange = { targetFps = it },
                            valueRange = 10f..maxSliderFps.toFloat(),
                            steps = (maxSliderFps - 10 - 1).coerceAtLeast(0),
                            colors = SliderDefaults.colors(thumbColor = SelloTeal, activeTrackColor = SelloTeal),
                        )
                    } else if (sourceFps in 1..10) {
                        Text(
                            "El video original es de $sourceFps fps; no se duplicará para evitar inflar el tamaño.",
                            color = SelloAmber,
                            fontSize = 11.sp,
                        )
                    }

                    val maxStart = ((selectedVideo?.durationMs ?: 10_000L) / 1000f - 1f).coerceAtLeast(0f)
                    if (maxStart > 0.5f) {
                        Text("Inicio: ${startSec.roundToInt()} s", color = SelloTextMuted, fontSize = 12.sp)
                        Slider(
                            value = startSec.coerceIn(0f, maxStart),
                            onValueChange = { startSec = it },
                            valueRange = 0f..maxStart,
                        )
                    }

                    Text("Duración: ${durationSec.roundToInt()} s (máx. 60 s)", color = SelloTextMuted, fontSize = 12.sp)
                    Slider(
                        value = durationSec,
                        onValueChange = { durationSec = it },
                        valueRange = 1f..60f,
                    )

                    Text(
                        if (epsilon.roundToInt() == 0) "Calidad: Lossless exacto (ε = 0)"
                        else "Calidad: Near-lossless acotado (ε = ${epsilon.roundToInt()})",
                        color = if (epsilon.roundToInt() == 0) SelloEmerald else SelloAmber,
                        fontSize = 12.sp,
                        fontWeight = FontWeight.SemiBold,
                    )
                    Slider(
                        value = epsilon,
                        onValueChange = { epsilon = it },
                        valueRange = 0f..8f,
                        steps = 7,
                        colors = SliderDefaults.colors(thumbColor = SelloAmber, activeTrackColor = SelloAmber),
                    )

                    Text("GOP (distancia entre I-frames): ${gopSize.roundToInt()}", color = SelloTextMuted, fontSize = 12.sp)
                    Slider(
                        value = gopSize,
                        onValueChange = { gopSize = it },
                        valueRange = 5f..60f,
                    )

                    Row(
                        modifier = Modifier.fillMaxWidth(),
                        horizontalArrangement = Arrangement.SpaceBetween,
                        verticalAlignment = Alignment.CenterVertically,
                    ) {
                        Column(modifier = Modifier.weight(1f)) {
                            Text("Limpiar RGB bajo alpha=0", color = SelloTextPrimary, fontSize = 13.sp)
                            Text("Elimina entropía invisible sin cambiar lo visible", color = SelloTextMuted, fontSize = 11.sp)
                        }
                        Switch(checked = cleanAlpha, onCheckedChange = { cleanAlpha = it })
                    }

                    Row(
                        modifier = Modifier.fillMaxWidth(),
                        horizontalArrangement = Arrangement.SpaceBetween,
                        verticalAlignment = Alignment.CenterVertically,
                    ) {
                        Column(modifier = Modifier.weight(1f)) {
                            Text("Incluir audio PCM16 propio", color = SelloTextPrimary, fontSize = 13.sp)
                            Text("Mid/Side + predictor lineal entero en Rust", color = SelloTextMuted, fontSize = 11.sp)
                        }
                        Switch(checked = includeAudio, onCheckedChange = { includeAudio = it })
                    }
                }
            }
        }

        // Botón de conversión y progreso
        item {
            Button(
                onClick = {
                    val vid = selectedVideo ?: return@Button
                    scope.launch {
                        converting = true
                        errorMsg = null
                        resultPath = null
                        resultSummary = null
                        progress = 0f
                        statusText = "Preparando codificador streaming en Rust..."

                        withContext(Dispatchers.IO) {
                            if (!SelloNative.isLoaded) {
                                errorMsg = SelloNative.loadError ?: "libsello_jni.so no cargada"
                                return@withContext
                            }
                            val (tw, th) = VideoExtractor.computeScaledSize(vid.width, vid.height, presetDim)
                            val fps = VideoExtractor.clampTargetFps(vid.frameRate, targetFps.roundToInt())
                            val sMs = (startSec * 1000f).toLong()
                            val dMs = (durationSec * 1000f).toLong()
                            val outFile = File(repository.stickersDir, "${outputName.ifBlank { "sticker" }}.sllo")

                            val extractedAudio = if (includeAudio && vid.hasAudio) {
                                statusText = "Extrayendo audio PCM16 con MediaCodec..."
                                VideoExtractor.extractAudioPcm16(context, vid.uri, sMs, dMs)
                            } else null

                            val handle = SelloNative.nativeEncodeStart(
                                outputPath = outFile.absolutePath,
                                width = tw,
                                height = th,
                                fpsNum = fps,
                                fpsDen = 1,
                                epsilon = epsilon.roundToInt(),
                                gopSize = gopSize.roundToInt(),
                                cleanAlpha = cleanAlpha,
                                loopPlayback = true,
                                audioChannels = extractedAudio?.channels ?: 0,
                                audioSampleRate = extractedAudio?.sampleRate ?: 0,
                                audioSamples = extractedAudio?.samples,
                            )
                            if (handle == 0L) {
                                errorMsg = "No se pudo inicializar StreamEncoder en Rust"
                                return@withContext
                            }

                            var finished = false
                            try {
                                val t0 = System.currentTimeMillis()
                                val count = VideoExtractor.extractFramesRgba(
                                    context = context,
                                    uri = vid.uri,
                                    targetW = tw,
                                    targetH = th,
                                    fps = fps,
                                    startMs = sMs,
                                    maxDurationMs = dMs,
                                    maxFrames = (fps * 60).coerceAtMost(3600),
                                ) { idx, total, rgba ->
                                    val ok = SelloNative.nativeEncodePushFrame(handle, rgba)
                                    progress = (idx + 1).toFloat() / total.coerceAtLeast(1)
                                    statusText = "Codificando frame ${idx + 1} / $total..."
                                    ok
                                }
                                if (count == 0) {
                                    errorMsg = "No se extrajeron fotogramas del video"
                                    return@withContext
                                }
                                val resJson = SelloNative.nativeEncodeFinish(handle)
                                finished = true
                                val obj = JSONObject(resJson)
                                if (!obj.optBoolean("ok", false)) {
                                    errorMsg = obj.optString("error", "Error finalizando .sllo")
                                } else {
                                    val elapsed = (System.currentTimeMillis() - t0) / 1000.0
                                    val bytes = obj.optLong("totalBytes")
                                    val kf = obj.optInt("keyframeCount")
                                    val df = obj.optInt("deltaFrameCount")
                                    resultPath = outFile.absolutePath
                                    resultSummary = "${formatBytes(bytes)} · ${count}f ($kf I / $df P) · ${String.format(java.util.Locale.US, "%.1f", elapsed)} s"
                                }
                            } finally {
                                if (!finished) SelloNative.nativeEncodeCancel(handle)
                            }
                        }
                        converting = false
                        statusText = ""
                    }
                },
                enabled = selectedVideo != null && !converting,
                colors = ButtonDefaults.buttonColors(containerColor = SelloTeal),
                modifier = Modifier
                    .fillMaxWidth()
                    .height(52.dp),
            ) {
                Icon(Icons.Rounded.Transform, contentDescription = null)
                Spacer(modifier = Modifier.width(8.dp))
                Text(if (converting) "Convirtiendo..." else "Convertir a .sllo", fontWeight = FontWeight.Bold)
            }
        }

        if (converting) {
            item {
                StudioCard {
                    Column(modifier = Modifier.padding(14.dp), verticalArrangement = Arrangement.spacedBy(8.dp)) {
                        LinearProgressIndicator(
                            progress = { progress },
                            modifier = Modifier.fillMaxWidth(),
                            color = SelloTeal,
                        )
                        Text(statusText, color = SelloTextMuted, fontSize = 12.sp)
                    }
                }
            }
        }

        if (errorMsg != null) {
            item {
                StudioCard {
                    Text(errorMsg!!, color = SelloCoral, modifier = Modifier.padding(14.dp), fontSize = 13.sp)
                }
            }
        }

        if (resultPath != null && resultSummary != null) {
            item {
                StudioCard {
                    Column(modifier = Modifier.padding(16.dp), verticalArrangement = Arrangement.spacedBy(10.dp)) {
                        Row(verticalAlignment = Alignment.CenterVertically, horizontalArrangement = Arrangement.spacedBy(8.dp)) {
                            Icon(Icons.Rounded.MovieCreation, contentDescription = null, tint = SelloEmerald)
                            Text("Sticker creado correctamente", color = SelloTextPrimary, fontWeight = FontWeight.Bold)
                        }
                        MetricChip(resultSummary!!, SelloEmerald)
                        OutlinedButton(
                            onClick = { onOpenPlayer(resultPath!!) },
                            modifier = Modifier.fillMaxWidth(),
                        ) {
                            Icon(Icons.Rounded.PlayArrow, contentDescription = null)
                            Spacer(modifier = Modifier.width(6.dp))
                            Text("Abrir en el Reproductor")
                        }
                    }
                }
            }
        }
    }
}

private fun queryVideoName(context: android.content.Context, uri: Uri): String? {
    return try {
        context.contentResolver.query(uri, arrayOf(OpenableColumns.DISPLAY_NAME), null, null, null)
            ?.use { c -> if (c.moveToFirst()) c.getString(0) else null }
    } catch (_: Throwable) {
        null
    }
}
