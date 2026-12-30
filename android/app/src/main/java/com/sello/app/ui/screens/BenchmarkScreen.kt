package com.sello.app.ui.screens

import android.media.MediaFormat
import android.media.MediaMuxer
import android.net.Uri
import android.provider.OpenableColumns
import androidx.activity.compose.rememberLauncherForActivityResult
import androidx.activity.result.contract.ActivityResultContracts
import androidx.compose.foundation.horizontalScroll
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
import androidx.compose.foundation.lazy.items
import androidx.compose.foundation.rememberScrollState
import androidx.compose.material.icons.Icons
import androidx.compose.material.icons.rounded.Bolt
import androidx.compose.material.icons.rounded.Share
import androidx.compose.material.icons.rounded.Speed
import androidx.compose.material.icons.rounded.Verified
import androidx.compose.material.icons.rounded.VideoLibrary
import androidx.compose.material3.Button
import androidx.compose.material3.ButtonDefaults
import androidx.compose.material3.Checkbox
import androidx.compose.material3.FilterChip
import androidx.compose.material3.Icon
import androidx.compose.material3.LinearProgressIndicator
import androidx.compose.material3.OutlinedButton
import androidx.compose.material3.Slider
import androidx.compose.material3.SliderDefaults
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
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.platform.LocalContext
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import com.sello.app.data.SelloRepository
import com.sello.app.media.MediaCodecBenchmark
import com.sello.app.media.SelectedVideoInfo
import com.sello.app.media.VideoExtractor
import com.sello.app.model.BenchmarkMetric
import com.sello.app.model.BenchmarkResult
import com.sello.app.model.BenchmarkSource
import com.sello.app.model.formatBytes
import com.sello.app.model.formatPsnr
import com.sello.app.nativebridge.SelloNative
import com.sello.app.nativebridge.WebpBenchNative
import com.sello.app.ui.components.HorizontalBarRow
import com.sello.app.ui.components.KeyValueRow
import com.sello.app.ui.components.MetricChip
import com.sello.app.ui.components.SectionHeader
import com.sello.app.ui.components.StudioCard
import com.sello.app.ui.theme.SelloAmber
import com.sello.app.ui.theme.SelloCoral
import com.sello.app.ui.theme.SelloEmerald
import com.sello.app.ui.theme.SelloIndigo
import com.sello.app.ui.theme.SelloTeal
import com.sello.app.ui.theme.SelloTextMuted
import com.sello.app.ui.theme.SelloTextPrimary
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.launch
import kotlinx.coroutines.withContext
import java.util.Locale
import kotlin.math.roundToInt

@Composable
fun BenchmarkScreen(
    repository: SelloRepository,
) {
    val context = LocalContext.current
    val scope = rememberCoroutineScope()

    var source by remember { mutableStateOf(BenchmarkSource.SYNTH_GRAPHIC) }
    var selectedVideo by remember { mutableStateOf<SelectedVideoInfo?>(null) }
    var resolution by remember { mutableIntStateOf(256) }
    var frameCount by remember { mutableFloatStateOf(20f) }
    var fps by remember { mutableIntStateOf(30) }
    var webpMethod by remember { mutableIntStateOf(4) } // 4 rápido vs 6 máxima compresión

    // Competidores seleccionables
    var runSelloLossless by remember { mutableStateOf(true) }
    var runSelloClean by remember { mutableStateOf(true) }
    var runSelloNear1 by remember { mutableStateOf(true) }
    var runWebp by remember { mutableStateOf(true) }
    var runApng by remember { mutableStateOf(true) }
    var runGif by remember { mutableStateOf(true) }
    var runH264 by remember { mutableStateOf(true) }
    var runVp9 by remember { mutableStateOf(true) }

    var running by remember { mutableStateOf(false) }
    var currentStep by remember { mutableStateOf("") }
    var progress by remember { mutableFloatStateOf(0f) }
    var errorMsg by remember { mutableStateOf<String?>(null) }
    var results by remember { mutableStateOf<List<BenchmarkResult>>(emptyList()) }
    var chartMetric by remember { mutableStateOf(BenchmarkMetric.SIZE) }

    val videoPicker = rememberLauncherForActivityResult(
        contract = ActivityResultContracts.OpenDocument(),
    ) { uri: Uri? ->
        if (uri == null) return@rememberLauncherForActivityResult
        scope.launch {
            val name = queryBenchVideoName(context, uri) ?: "video.mp4"
            val info = withContext(Dispatchers.IO) { VideoExtractor.inspectVideo(context, uri, name) }
            if (info == null) {
                errorMsg = "No se pudo inspeccionar el video"
            } else {
                selectedVideo = info
                source = BenchmarkSource.REAL_VIDEO
                errorMsg = null
            }
        }
    }

    fun buildShareReport(): String {
        val sb = StringBuilder()
        sb.appendLine("# Benchmark Sello Studio (.sllo)")
        sb.appendLine("Origen: ${source.label} | ${resolution}px | ${frameCount.roundToInt()} frames @ $fps fps")
        sb.appendLine()
        sb.appendLine("| Códec | Tamaño | Ratio | Encode | Decode | Error Máx | PSNR |")
        sb.appendLine("| --- | --- | --- | --- | --- | --- | --- |")
        results.forEach { r ->
            if (!r.available) {
                sb.appendLine("| ${r.label} | N/D | - | - | - | - | ${r.error ?: "No disponible"} |")
            } else {
                sb.appendLine(
                    "| ${r.label} | ${formatBytes(r.bytes)} | ${String.format(Locale.US, "%.2fx", r.ratio)} | " +
                        "${String.format(Locale.US, "%.1f ms", r.encodeMs)} | ${String.format(Locale.US, "%.1f ms", r.decodeMs)} | " +
                        "${r.maxError} | ${formatPsnr(r.psnrDb)} |",
                )
            }
        }
        return sb.toString()
    }

    LazyColumn(
        modifier = Modifier.fillMaxSize(),
        contentPadding = PaddingValues(16.dp),
        verticalArrangement = Arrangement.spacedBy(12.dp),
    ) {
        item {
            SectionHeader(
                title = "Arena de Benchmarks",
                subtitle = "Todos los códecs reciben exactamente los mismos fotogramas RGBA8. Cero GPL: WebP (BSD-3), APNG/GIF (MIT), H.264/VP9 (MediaCodec OS).",
            )
        }

        // Configuración de entrada
        item {
            StudioCard {
                Column(modifier = Modifier.padding(16.dp), verticalArrangement = Arrangement.spacedBy(10.dp)) {
                    Text("Origen de prueba", color = SelloTextPrimary, fontWeight = FontWeight.Bold, fontSize = 14.sp)
                    Row(
                        modifier = Modifier
                            .fillMaxWidth()
                            .horizontalScroll(rememberScrollState()),
                        horizontalArrangement = Arrangement.spacedBy(8.dp),
                    ) {
                        BenchmarkSource.entries.forEach { s ->
                            FilterChip(
                                selected = source == s,
                                onClick = {
                                    if (s == BenchmarkSource.REAL_VIDEO && selectedVideo == null) {
                                        videoPicker.launch(arrayOf("video/*"))
                                    } else {
                                        source = s
                                    }
                                },
                                label = { Text(s.label, fontSize = 12.sp) },
                            )
                        }
                    }

                    if (source == BenchmarkSource.REAL_VIDEO) {
                        OutlinedButton(
                            onClick = { videoPicker.launch(arrayOf("video/*")) },
                            modifier = Modifier.fillMaxWidth(),
                        ) {
                            Icon(Icons.Rounded.VideoLibrary, contentDescription = null, modifier = Modifier.size(18.dp))
                            Spacer(modifier = Modifier.width(6.dp))
                            Text(selectedVideo?.displayName ?: "Elegir video de galería", maxLines = 1)
                        }
                    }

                    Row(horizontalArrangement = Arrangement.spacedBy(8.dp), verticalAlignment = Alignment.CenterVertically) {
                        Text("Tamaño:", color = SelloTextMuted, fontSize = 12.sp)
                        listOf(256, 512).forEach { dim ->
                            FilterChip(
                                selected = resolution == dim,
                                onClick = { resolution = dim },
                                label = { Text("${dim}px", fontSize = 12.sp) },
                            )
                        }
                        Spacer(modifier = Modifier.width(6.dp))
                        listOf(30, 60).forEach { f ->
                            FilterChip(
                                selected = fps == f,
                                onClick = { fps = f },
                                label = { Text("$f fps", fontSize = 12.sp) },
                            )
                        }
                    }

                    Text("Fotogramas: ${frameCount.roundToInt()} (recomendado 16–30 en móvil)", color = SelloTextMuted, fontSize = 12.sp)
                    Slider(
                        value = frameCount,
                        onValueChange = { frameCount = it },
                        valueRange = 8f..60f,
                        colors = SliderDefaults.colors(thumbColor = SelloTeal, activeTrackColor = SelloTeal),
                    )

                    if (runWebp) {
                        Row(horizontalArrangement = Arrangement.spacedBy(8.dp), verticalAlignment = Alignment.CenterVertically) {
                            Text("WebP esfuerzo:", color = SelloTextMuted, fontSize = 12.sp)
                            FilterChip(
                                selected = webpMethod == 4,
                                onClick = { webpMethod = 4 },
                                label = { Text("Rápido (m=4)", fontSize = 11.sp) },
                            )
                            FilterChip(
                                selected = webpMethod == 6,
                                onClick = { webpMethod = 6 },
                                label = { Text("Máximo (m=6)", fontSize = 11.sp) },
                            )
                        }
                    }
                }
            }
        }

        // Selección de competidores
        item {
            StudioCard {
                Column(modifier = Modifier.padding(14.dp), verticalArrangement = Arrangement.spacedBy(2.dp)) {
                    Text("Competidores reales", color = SelloTextPrimary, fontWeight = FontWeight.Bold, fontSize = 14.sp)
                    Spacer(modifier = Modifier.height(4.dp))
                    CompetitorCheckRow("Sello Lossless (ε=0)", "MIT/Apache · exacto + audio", SelloTeal, runSelloLossless) { runSelloLossless = it }
                    CompetitorCheckRow("Sello Clean-Alpha (ε=0)", "MIT/Apache · RGB=0 bajo A=0", SelloTeal, runSelloClean) { runSelloClean = it }
                    CompetitorCheckRow("Sello Near-Lossless (ε=1)", "MIT/Apache · |Δ| <= 1", SelloAmber, runSelloNear1) { runSelloNear1 = it }
                    CompetitorCheckRow("WebP Animado Lossless", "libwebp v1.6.0 (BSD-3-Clause)", SelloIndigo, runWebp) { runWebp = it }
                    CompetitorCheckRow("APNG Lossless", "png 0.18.1 (MIT/Apache)", SelloIndigo, runApng) { runApng = it }
                    CompetitorCheckRow("GIF Animado", "gif 0.14.2 LZW (MIT/Apache)", SelloCoral, runGif) { runGif = it }
                    CompetitorCheckRow("MP4 H.264", "Android MediaCodec OS", SelloEmerald, runH264) { runH264 = it }
                    CompetitorCheckRow("WebM VP9", "Android MediaCodec OS", SelloEmerald, runVp9) { runVp9 = it }
                }
            }
        }

        // Botón ejecutar
        item {
            Button(
                onClick = {
                    scope.launch {
                        running = true
                        errorMsg = null
                        results = emptyList()
                        progress = 0f
                        val newResults = mutableListOf<BenchmarkResult>()

                        withContext(Dispatchers.IO) {
                            if (!SelloNative.isLoaded) {
                                errorMsg = SelloNative.loadError ?: "libsello_jni.so no cargada"
                                return@withContext
                            }

                            val targetFrames = frameCount.roundToInt().coerceIn(8, 60)
                            var benchW = resolution
                            var benchH = resolution
                            val sessionHandle: Long

                            if (source == BenchmarkSource.REAL_VIDEO) {
                                val vid = selectedVideo
                                if (vid == null) {
                                    errorMsg = "Selecciona un video de la galería primero"
                                    return@withContext
                                }
                                currentStep = "Extrayendo fotogramas RGBA8 del video..."
                                val (sw, sh) = VideoExtractor.computeScaledSize(vid.width, vid.height, resolution)
                                benchW = sw
                                benchH = sh
                                val audio = if (vid.hasAudio) {
                                    VideoExtractor.extractAudioPcm16(context, vid.uri, 0L, (targetFrames * 1000L) / fps)
                                } else null
                                sessionHandle = SelloNative.nativeCreateEmptyBenchSession(
                                    width = benchW,
                                    height = benchH,
                                    fpsNum = fps,
                                    fpsDen = 1,
                                    audioChannels = audio?.channels ?: 0,
                                    audioSampleRate = audio?.sampleRate ?: 0,
                                    audioSamples = audio?.samples,
                                )
                                VideoExtractor.extractFramesRgba(
                                    context = context,
                                    uri = vid.uri,
                                    targetW = benchW,
                                    targetH = benchH,
                                    fps = fps,
                                    startMs = 0L,
                                    maxDurationMs = ((targetFrames + 1) * 1000L) / fps,
                                    maxFrames = targetFrames,
                                ) { _, _, rgba ->
                                    SelloNative.nativeAddBenchFrame(sessionHandle, rgba)
                                }
                            } else {
                                currentStep = "Generando escena sintética determinista..."
                                val sceneId = if (source == BenchmarkSource.SYNTH_GRAPHIC) 0 else 1
                                sessionHandle = SelloNative.nativeCreateSyntheticBenchSession(
                                    scene = sceneId,
                                    width = benchW,
                                    height = benchH,
                                    frames = targetFrames,
                                    fps = fps,
                                    withAudio = true,
                                )
                            }

                            try {
                                val actualCount = SelloNative.nativeGetBenchFrameCount(sessionHandle)
                                if (actualCount <= 0) {
                                    errorMsg = "No hay fotogramas para ejecutar el benchmark"
                                    return@withContext
                                }

                                val steps = listOf(
                                    runSelloLossless, runSelloClean, runSelloNear1,
                                    runWebp, runApng, runGif, runH264, runVp9,
                                ).count { it }.coerceAtLeast(1)
                                var done = 0

                                fun push(r: BenchmarkResult) {
                                    newResults.add(r)
                                    results = newResults.toList()
                                    done++
                                    progress = done.toFloat() / steps
                                }

                                if (runSelloLossless) {
                                    currentStep = "Probando Sello Lossless (ε=0)..."
                                    val j = SelloNative.nativeBenchSello(sessionHandle, 0, false, 30, true)
                                    push(repository.parseBenchJson("sello_lossless", "Sello Lossless (ε=0)", j))
                                }
                                if (runSelloClean) {
                                    currentStep = "Probando Sello Clean-Alpha..."
                                    val j = SelloNative.nativeBenchSello(sessionHandle, 0, true, 30, true)
                                    push(repository.parseBenchJson("sello_clean_alpha", "Sello Clean-Alpha", j))
                                }
                                if (runSelloNear1) {
                                    currentStep = "Probando Sello Near-Lossless (ε=1)..."
                                    val j = SelloNative.nativeBenchSello(sessionHandle, 1, true, 30, true)
                                    push(repository.parseBenchJson("sello_near_1", "Sello Near-Lossless (ε=1)", j))
                                }
                                if (runWebp) {
                                    currentStep = "Probando WebP animado lossless (m=$webpMethod)..."
                                    if (!WebpBenchNative.isLoaded) {
                                        push(
                                            BenchmarkResult(
                                                id = "webp",
                                                label = "WebP Lossless (m=$webpMethod)",
                                                category = "competitor",
                                                available = false,
                                                license = "BSD-3-Clause",
                                                error = WebpBenchNative.loadError ?: "libsello_webp.so no cargada",
                                            ),
                                        )
                                    } else {
                                        val frameBytes = benchW * benchH * 4
                                        val allFrames = ByteArray(frameBytes * actualCount)
                                        val single = ByteArray(frameBytes)
                                        for (i in 0 until actualCount) {
                                            SelloNative.nativeGetBenchFrame(sessionHandle, i, single)
                                            System.arraycopy(single, 0, allFrames, i * frameBytes, frameBytes)
                                        }
                                        val j = WebpBenchNative.nativeBenchWebpLossless(
                                            allFrames, benchW, benchH, actualCount, fps, 1, webpMethod,
                                        )
                                        push(repository.parseBenchJson("webp", "WebP Lossless (m=$webpMethod)", j))
                                    }
                                }
                                if (runApng) {
                                    currentStep = "Probando APNG Lossless..."
                                    val j = SelloNative.nativeBenchApng(sessionHandle)
                                    push(repository.parseBenchJson("apng_lossless", "APNG Lossless", j))
                                }
                                if (runGif) {
                                    currentStep = "Probando GIF Animado..."
                                    val j = SelloNative.nativeBenchGif(sessionHandle)
                                    push(repository.parseBenchJson("gif_lzw", "GIF Animado", j))
                                }
                                if (runH264) {
                                    currentStep = "Probando MP4 H.264 (MediaCodec OS)..."
                                    val r = MediaCodecBenchmark.runCodec(
                                        context = context,
                                        id = "mp4_h264",
                                        label = "MP4 H.264 (OS)",
                                        mimeType = MediaFormat.MIMETYPE_VIDEO_AVC,
                                        muxerFormat = MediaMuxer.OutputFormat.MUXER_OUTPUT_MPEG_4,
                                        extension = "mp4",
                                        width = benchW,
                                        height = benchH,
                                        fps = fps,
                                        frameCount = actualCount,
                                    ) { i, buf -> SelloNative.nativeGetBenchFrame(sessionHandle, i, buf) }
                                    push(r)
                                }
                                if (runVp9) {
                                    currentStep = "Probando WebM VP9 (MediaCodec OS)..."
                                    val r = MediaCodecBenchmark.runCodec(
                                        context = context,
                                        id = "webm_vp9",
                                        label = "WebM VP9 (OS)",
                                        mimeType = MediaFormat.MIMETYPE_VIDEO_VP9,
                                        muxerFormat = MediaMuxer.OutputFormat.MUXER_OUTPUT_WEBM,
                                        extension = "webm",
                                        width = benchW,
                                        height = benchH,
                                        fps = fps,
                                        frameCount = actualCount,
                                    ) { i, buf -> SelloNative.nativeGetBenchFrame(sessionHandle, i, buf) }
                                    push(r)
                                }
                            } finally {
                                SelloNative.nativeFreeBenchSession(sessionHandle)
                            }
                        }

                        running = false
                        currentStep = ""
                    }
                },
                enabled = !running,
                colors = ButtonDefaults.buttonColors(containerColor = SelloTeal),
                modifier = Modifier
                    .fillMaxWidth()
                    .height(52.dp),
            ) {
                Icon(Icons.Rounded.Speed, contentDescription = null)
                Spacer(modifier = Modifier.width(8.dp))
                Text(if (running) "Ejecutando arena..." else "Ejecutar benchmark completo", fontWeight = FontWeight.Bold)
            }
        }

        if (running) {
            item {
                StudioCard {
                    Column(modifier = Modifier.padding(14.dp), verticalArrangement = Arrangement.spacedBy(8.dp)) {
                        LinearProgressIndicator(progress = { progress }, modifier = Modifier.fillMaxWidth(), color = SelloTeal)
                        Text(currentStep, color = SelloTextMuted, fontSize = 12.sp)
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

        // Gráfica interactiva de resultados
        if (results.isNotEmpty()) {
            item {
                StudioCard {
                    Column(modifier = Modifier.padding(16.dp), verticalArrangement = Arrangement.spacedBy(12.dp)) {
                        Row(
                            modifier = Modifier.fillMaxWidth(),
                            horizontalArrangement = Arrangement.SpaceBetween,
                            verticalAlignment = Alignment.CenterVertically,
                        ) {
                            Text("Comparativa visual", color = SelloTextPrimary, fontWeight = FontWeight.Bold, fontSize = 15.sp)
                            OutlinedButton(onClick = { repository.shareTextReport("Benchmark Sello", buildShareReport()) }) {
                                Icon(Icons.Rounded.Share, contentDescription = null, modifier = Modifier.size(16.dp))
                                Spacer(modifier = Modifier.width(6.dp))
                                Text("Compartir", fontSize = 12.sp)
                            }
                        }

                        Row(
                            modifier = Modifier
                                .fillMaxWidth()
                                .horizontalScroll(rememberScrollState()),
                            horizontalArrangement = Arrangement.spacedBy(8.dp),
                        ) {
                            BenchmarkMetric.entries.forEach { m ->
                                FilterChip(
                                    selected = chartMetric == m,
                                    onClick = { chartMetric = m },
                                    label = { Text(m.label, fontSize = 11.sp) },
                                )
                            }
                        }

                        val available = results.filter { it.available }
                        val maxVal = when (chartMetric) {
                            BenchmarkMetric.SIZE -> available.maxOfOrNull { it.bytes.toDouble() } ?: 1.0
                            BenchmarkMetric.ENCODE -> available.maxOfOrNull { it.encodeMs } ?: 1.0
                            BenchmarkMetric.DECODE -> available.maxOfOrNull { it.decodeMs } ?: 1.0
                            BenchmarkMetric.PSNR -> 70.0
                        }.coerceAtLeast(1.0)

                        val sorted = when (chartMetric) {
                            BenchmarkMetric.SIZE -> available.sortedBy { it.bytes }
                            BenchmarkMetric.ENCODE -> available.sortedBy { it.encodeMs }
                            BenchmarkMetric.DECODE -> available.sortedBy { it.decodeMs }
                            BenchmarkMetric.PSNR -> available.sortedByDescending { if (it.psnrDb < 0.0) 999.0 else it.psnrDb }
                        }

                        sorted.forEachIndexed { idx, r ->
                            val (valNum, valText) = when (chartMetric) {
                                BenchmarkMetric.SIZE -> r.bytes.toDouble() to formatBytes(r.bytes)
                                BenchmarkMetric.ENCODE -> r.encodeMs to String.format(Locale.US, "%.1f ms", r.encodeMs)
                                BenchmarkMetric.DECODE -> r.decodeMs to String.format(Locale.US, "%.1f ms", r.decodeMs)
                                BenchmarkMetric.PSNR -> (if (r.psnrDb < 0.0) 70.0 else r.psnrDb.coerceIn(0.0, 70.0)) to formatPsnr(r.psnrDb)
                            }
                            val barColor = if (r.category == "sello") SelloTeal else if (idx == 0) SelloAmber else SelloIndigo
                            HorizontalBarRow(
                                label = r.label,
                                valueText = valText,
                                fraction = (valNum / maxVal).toFloat(),
                                color = barColor,
                                badge = if (idx == 0) "#1" else null,
                            )
                        }
                    }
                }
            }

            // Tarjetas detalladas por códec
            items(results, key = { it.id }) { r ->
                StudioCard {
                    Column(modifier = Modifier.padding(14.dp), verticalArrangement = Arrangement.spacedBy(4.dp)) {
                        Row(
                            modifier = Modifier.fillMaxWidth(),
                            horizontalArrangement = Arrangement.SpaceBetween,
                            verticalAlignment = Alignment.CenterVertically,
                        ) {
                            Row(verticalAlignment = Alignment.CenterVertically, horizontalArrangement = Arrangement.spacedBy(6.dp)) {
                                Icon(
                                    imageVector = if (r.category == "sello") Icons.Rounded.Bolt else Icons.Rounded.Verified,
                                    contentDescription = null,
                                    tint = if (r.category == "sello") SelloTeal else SelloIndigo,
                                    modifier = Modifier.size(18.dp),
                                )
                                Text(r.label, color = SelloTextPrimary, fontWeight = FontWeight.Bold, fontSize = 14.sp)
                            }
                            if (r.available && r.bitExact) {
                                MetricChip("EXACTO", SelloEmerald)
                            } else if (r.available && r.hasAudio) {
                                MetricChip("+ AUDIO", SelloAmber)
                            }
                        }
                        if (!r.available) {
                            Text(r.error ?: "No disponible en este dispositivo", color = SelloCoral, fontSize = 12.sp)
                        } else {
                            KeyValueRow("Tamaño / Ratio", "${formatBytes(r.bytes)} (${String.format(Locale.US, "%.2fx", r.ratio)})", if (r.category == "sello") SelloTeal else SelloTextPrimary)
                            KeyValueRow("Encode / Decode", "${String.format(Locale.US, "%.1f ms", r.encodeMs)} / ${String.format(Locale.US, "%.1f ms", r.decodeMs)}")
                            KeyValueRow("Fidelidad", "MaxErr=${r.maxError} · ${formatPsnr(r.psnrDb)}", if (r.maxError == 0) SelloEmerald else SelloAmber)
                            Text("${r.license} · ${r.note}", color = SelloTextMuted, fontSize = 11.sp)
                        }
                    }
                }
            }
        }
    }
}

@Composable
private fun CompetitorCheckRow(
    title: String,
    subtitle: String,
    accent: Color,
    checked: Boolean,
    onCheckedChange: (Boolean) -> Unit,
) {
    Row(
        modifier = Modifier
            .fillMaxWidth()
            .padding(vertical = 2.dp),
        verticalAlignment = Alignment.CenterVertically,
    ) {
        Checkbox(checked = checked, onCheckedChange = onCheckedChange)
        Column(modifier = Modifier.weight(1f)) {
            Text(title, color = if (checked) accent else SelloTextPrimary, fontWeight = FontWeight.SemiBold, fontSize = 13.sp)
            Text(subtitle, color = SelloTextMuted, fontSize = 11.sp)
        }
    }
}

private fun queryBenchVideoName(context: android.content.Context, uri: Uri): String? {
    return try {
        context.contentResolver.query(uri, arrayOf(OpenableColumns.DISPLAY_NAME), null, null, null)
            ?.use { c -> if (c.moveToFirst()) c.getString(0) else null }
    } catch (_: Throwable) {
        null
    }
}
