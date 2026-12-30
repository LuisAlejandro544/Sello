package com.sello.app.ui.screens

import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.PaddingValues
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.lazy.LazyColumn
import androidx.compose.material.icons.Icons
import androidx.compose.material.icons.rounded.Memory
import androidx.compose.material.icons.rounded.Security
import androidx.compose.material.icons.rounded.Verified
import androidx.compose.material3.Icon
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import com.sello.app.data.SelloRepository
import com.sello.app.model.DeviceDiagnostics
import com.sello.app.model.StickerInspection
import com.sello.app.model.formatBytes
import com.sello.app.model.formatDuration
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
import java.util.Locale

@Composable
fun SystemScreen(
    repository: SelloRepository,
    inspectPath: String?,
) {
    var inspection by remember { mutableStateOf<StickerInspection?>(null) }
    val diagnostics: DeviceDiagnostics = remember { repository.getDeviceDiagnostics() }

    LaunchedEffect(inspectPath) {
        inspection = if (inspectPath != null) repository.inspectFile(inspectPath) else null
    }

    LazyColumn(
        modifier = Modifier.fillMaxSize(),
        contentPadding = PaddingValues(16.dp),
        verticalArrangement = Arrangement.spacedBy(12.dp),
    ) {
        item {
            SectionHeader(
                title = "Inspector y Diagnóstico",
                subtitle = "Verificación estructural CRC32 de archivos .sllo, librerías nativas compiladas y arquitectura del teléfono.",
            )
        }

        // Inspector binario .sllo si hay archivo seleccionado
        val ins = inspection
        if (ins != null) {
            item {
                StudioCard {
                    Column(modifier = Modifier.padding(16.dp), verticalArrangement = Arrangement.spacedBy(4.dp)) {
                        Row(verticalAlignment = Alignment.CenterVertically, horizontalArrangement = Arrangement.spacedBy(8.dp)) {
                            Icon(Icons.Rounded.Verified, contentDescription = null, tint = if (ins.crcOk) SelloEmerald else SelloCoral, modifier = Modifier.size(20.dp))
                            Text(ins.fileName, color = SelloTextPrimary, fontWeight = FontWeight.Bold, fontSize = 15.sp)
                        }
                        Spacer(modifier = Modifier.height(6.dp))
                        KeyValueRow("Integridad CRC32", if (ins.crcOk) "OK (cabecera + chunks + IDX1)" else "Error", if (ins.crcOk) SelloEmerald else SelloCoral)
                        KeyValueRow("Resolución / FPS", "${ins.width}×${ins.height} @ ${String.format(Locale.US, "%.2f", ins.fps)} fps")
                        KeyValueRow("Fotogramas / Duración", "${ins.frameCount} f · ${formatDuration(ins.durationMs)}")
                        KeyValueRow("Keyframes / Deltas", "${ins.keyframeCount} I / ${ins.deltaFrameCount} P (GOP ${ins.gopSize})")
                        KeyValueRow("Calidad", if (ins.epsilon == 0) "Lossless bit a bit (ε=0)" else "Near-lossless (ε=${ins.epsilon})", if (ins.epsilon == 0) SelloEmerald else SelloAmber)
                        KeyValueRow("Clean Alpha", if (ins.cleanAlpha) "Activado" else "No")
                        KeyValueRow("Audio PCM16", if (ins.hasAudio) "${ins.audioSampleRate} Hz · ${ins.audioChannels} ch (${ins.audioChunkCount} chunks)" else "Sin audio")
                        KeyValueRow("Peso total / RAW", "${formatBytes(ins.totalBytes)} / ${formatBytes(ins.rawVideoBytes)}", SelloTeal)
                        KeyValueRow("Ratio de compresión", String.format(Locale.US, "%.2fx", ins.ratio), SelloTeal)
                        KeyValueRow("Payload video / audio", "${formatBytes(ins.videoPayloadBytes)} / ${formatBytes(ins.audioPayloadBytes)}")
                        KeyValueRow("Entradas IDX1", "${ins.indexEntries}")
                        if (ins.keyframes.isNotEmpty()) {
                            Text(
                                "Primeros keyframes: ${ins.keyframes.joinToString(", ")}",
                                color = SelloTextMuted,
                                fontSize = 11.sp,
                                modifier = Modifier.padding(top = 6.dp),
                            )
                        }
                    }
                }
            }
        }

        // Diagnóstico de librerías nativas y hardware
        item {
            StudioCard {
                Column(modifier = Modifier.padding(16.dp), verticalArrangement = Arrangement.spacedBy(4.dp)) {
                    Row(verticalAlignment = Alignment.CenterVertically, horizontalArrangement = Arrangement.spacedBy(8.dp)) {
                        Icon(Icons.Rounded.Memory, contentDescription = null, tint = SelloTeal, modifier = Modifier.size(20.dp))
                        Text("Dispositivo y motores nativos", color = SelloTextPrimary, fontWeight = FontWeight.Bold, fontSize = 15.sp)
                    }
                    Spacer(modifier = Modifier.height(6.dp))
                    KeyValueRow("Modelo", diagnostics.deviceModel)
                    KeyValueRow("Android", "${diagnostics.androidVersion} (API ${diagnostics.sdkInt})")
                    KeyValueRow("Arquitectura proceso", if (diagnostics.is64Bit) "64 bits (arm64-v8a)" else "32 bits (armeabi-v7a)", SelloTeal)
                    KeyValueRow("ABIs soportadas", diagnostics.abiList.joinToString(", "))
                    KeyValueRow("Núcleos CPU", "${diagnostics.cpuCores}")
                    KeyValueRow("RAM libre / total", "${diagnostics.availableRamMb} MB / ${diagnostics.totalRamMb} MB")
                    KeyValueRow("libsello_jni.so (Rust)", if (diagnostics.selloNativeLoaded) "Cargada" else "Error", if (diagnostics.selloNativeLoaded) SelloEmerald else SelloCoral)
                    Text(diagnostics.selloNativeInfo, color = SelloTextMuted, fontSize = 11.sp)
                    Spacer(modifier = Modifier.height(4.dp))
                    KeyValueRow("libsello_webp.so (BSD-3)", if (diagnostics.webpNativeLoaded) "Cargada" else "Error", if (diagnostics.webpNativeLoaded) SelloEmerald else SelloCoral)
                    Text(diagnostics.webpNativeInfo, color = SelloTextMuted, fontSize = 11.sp)
                    Spacer(modifier = Modifier.height(4.dp))
                    KeyValueRow("MediaCodec H.264", if (diagnostics.hasAvcEncoder) "Disponible" else "No", if (diagnostics.hasAvcEncoder) SelloEmerald else SelloCoral)
                    KeyValueRow("MediaCodec VP9", if (diagnostics.hasVp9Encoder) "Disponible" else "No", if (diagnostics.hasVp9Encoder) SelloEmerald else SelloAmber)
                }
            }
        }

        // Resumen de licencias permisivas (cero copyleft)
        item {
            StudioCard {
                Column(modifier = Modifier.padding(16.dp), verticalArrangement = Arrangement.spacedBy(8.dp)) {
                    Row(verticalAlignment = Alignment.CenterVertically, horizontalArrangement = Arrangement.spacedBy(8.dp)) {
                        Icon(Icons.Rounded.Security, contentDescription = null, tint = SelloIndigo, modifier = Modifier.size(20.dp))
                        Text("Licencias permisivas (sin GPL)", color = SelloTextPrimary, fontWeight = FontWeight.Bold, fontSize = 15.sp)
                    }
                    Row(horizontalArrangement = Arrangement.spacedBy(6.dp)) {
                        MetricChip("sello: MIT/Apache-2.0", SelloTeal)
                        MetricChip("libwebp: BSD-3", SelloIndigo)
                    }
                    Text(
                        "El formato .sllo no incrusta WebP, VP9, H.264 ni FFmpeg. Los competidores APNG (png 0.18.1), GIF (gif 0.14.2), WebP (libwebp v1.6.0) y H.264/VP9 (MediaCodec OS) están aislados únicamente en la Arena de Benchmarks.",
                        color = SelloTextMuted,
                        fontSize = 12.sp,
                    )
                }
            }
        }
    }
}
