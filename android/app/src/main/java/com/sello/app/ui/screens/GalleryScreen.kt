package com.sello.app.ui.screens

import android.net.Uri
import android.provider.OpenableColumns
import androidx.activity.compose.rememberLauncherForActivityResult
import androidx.activity.result.contract.ActivityResultContracts
import androidx.compose.foundation.Image
import androidx.compose.foundation.background
import androidx.compose.foundation.clickable
import androidx.compose.foundation.horizontalScroll
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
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
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.material.icons.Icons
import androidx.compose.material.icons.rounded.Add
import androidx.compose.material.icons.rounded.AutoAwesome
import androidx.compose.material.icons.rounded.DeleteOutline
import androidx.compose.material.icons.rounded.FileUpload
import androidx.compose.material.icons.rounded.GraphicEq
import androidx.compose.material.icons.rounded.Info
import androidx.compose.material.icons.rounded.PlayArrow
import androidx.compose.material.icons.rounded.Refresh
import androidx.compose.material.icons.rounded.Share
import androidx.compose.material.icons.rounded.Verified
import androidx.compose.material3.Button
import androidx.compose.material3.ButtonDefaults
import androidx.compose.material3.CircularProgressIndicator
import androidx.compose.material3.FilterChip
import androidx.compose.material3.FilterChipDefaults
import androidx.compose.material3.Icon
import androidx.compose.material3.IconButton
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.OutlinedButton
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.rememberCoroutineScope
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.graphics.Brush
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.asImageBitmap
import androidx.compose.ui.layout.ContentScale
import androidx.compose.ui.platform.LocalContext
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.text.style.TextOverflow
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import com.sello.app.data.SelloRepository
import com.sello.app.model.StickerItem
import com.sello.app.model.formatBytes
import com.sello.app.model.formatDuration
import com.sello.app.ui.components.CheckerboardBackground
import com.sello.app.ui.components.MetricChip
import com.sello.app.ui.components.StudioCard
import com.sello.app.ui.theme.SelloAmber
import com.sello.app.ui.theme.SelloCoral
import com.sello.app.ui.theme.SelloEmerald
import com.sello.app.ui.theme.SelloTeal
import com.sello.app.ui.theme.SelloTextMuted
import com.sello.app.ui.theme.SelloTextPrimary
import com.sello.app.ui.theme.StudioCardElevated
import kotlinx.coroutines.launch
import java.util.Locale

private enum class GalleryFilter(val label: String) {
    ALL("Todos"),
    AUDIO("Con audio"),
    LOSSLESS("Lossless"),
    NEAR("Near-lossless"),
}

@Composable
fun GalleryScreen(
    repository: SelloRepository,
    onOpenPlayer: (String) -> Unit,
    onOpenInspector: (String) -> Unit,
    onGoToBenchmarks: () -> Unit,
    onGoToConverter: () -> Unit,
) {
    val context = LocalContext.current
    val scope = rememberCoroutineScope()

    var items by remember { mutableStateOf<List<StickerItem>>(emptyList()) }
    var loading by remember { mutableStateOf(true) }
    var busyMessage by remember { mutableStateOf<String?>(null) }
    var errorMessage by remember { mutableStateOf<String?>(null) }
    var filter by remember { mutableStateOf(GalleryFilter.ALL) }

    fun reload() {
        scope.launch {
            loading = true
            errorMessage = null
            items = repository.listStickers()
            loading = false
        }
    }

    LaunchedEffect(Unit) { reload() }

    val importLauncher = rememberLauncherForActivityResult(
        contract = ActivityResultContracts.OpenDocument(),
    ) { uri: Uri? ->
        if (uri == null) return@rememberLauncherForActivityResult
        scope.launch {
            busyMessage = "Importando archivo .sllo..."
            errorMessage = null
            val name = queryFileName(context, uri) ?: "importado_${System.currentTimeMillis()}"
            repository.importSlloFromUri(uri, name)
                .onSuccess { reload() }
                .onFailure { errorMessage = it.message ?: "Error al importar" }
            busyMessage = null
        }
    }

    val filtered = remember(items, filter) {
        when (filter) {
            GalleryFilter.ALL -> items
            GalleryFilter.AUDIO -> items.filter { it.hasAudio }
            GalleryFilter.LOSSLESS -> items.filter { it.epsilon == 0 }
            GalleryFilter.NEAR -> items.filter { it.epsilon > 0 }
        }
    }
    val totalSize = remember(items) { items.sumOf { it.sizeBytes } }

    LazyColumn(
        modifier = Modifier.fillMaxSize(),
        contentPadding = PaddingValues(16.dp),
        verticalArrangement = Arrangement.spacedBy(12.dp),
    ) {
        // Tarjeta hero de resumen y acciones principales
        item {
            Box(
                modifier = Modifier
                    .fillMaxWidth()
                    .clip(RoundedCornerShape(22.dp))
                    .background(
                        Brush.linearGradient(
                            colors = listOf(Color(0xFF0F2932), Color(0xFF152036), Color(0xFF231D34)),
                        ),
                    )
                    .padding(18.dp),
            ) {
                Column(verticalArrangement = Arrangement.spacedBy(12.dp)) {
                    Row(
                        modifier = Modifier.fillMaxWidth(),
                        horizontalArrangement = Arrangement.SpaceBetween,
                        verticalAlignment = Alignment.CenterVertically,
                    ) {
                        Column(modifier = Modifier.weight(1f)) {
                            Text(
                                text = "Sello Studio",
                                color = SelloTextPrimary,
                                style = MaterialTheme.typography.headlineSmall,
                                fontWeight = FontWeight.ExtraBold,
                            )
                            Text(
                                text = "Stickers animados .sllo con audio y transparencia real",
                                color = SelloTextMuted,
                                style = MaterialTheme.typography.bodySmall,
                            )
                        }
                        IconButton(onClick = { reload() }) {
                            Icon(Icons.Rounded.Refresh, contentDescription = "Recargar", tint = SelloTeal)
                        }
                    }

                    Row(horizontalArrangement = Arrangement.spacedBy(10.dp)) {
                        MetricChip("${items.size} archivos", SelloTeal)
                        MetricChip(formatBytes(totalSize), SelloAmber)
                        MetricChip("32 / 64 bits", SelloEmerald)
                    }

                    Row(
                        modifier = Modifier.fillMaxWidth(),
                        horizontalArrangement = Arrangement.spacedBy(10.dp),
                    ) {
                        Button(
                            onClick = {
                                scope.launch {
                                    busyMessage = "Generando demos en Rust..."
                                    errorMessage = null
                                    val stamp = System.currentTimeMillis() % 10000
                                    val r1 = repository.generateDemoSticker(
                                        "demo_grafico_$stamp", scene = 0, width = 256, height = 256,
                                        frames = 30, fps = 30, withAudio = true, epsilon = 0,
                                    )
                                    val r2 = repository.generateDemoSticker(
                                        "demo_video_$stamp", scene = 1, width = 256, height = 256,
                                        frames = 24, fps = 30, withAudio = true, epsilon = 1,
                                    )
                                    if (r1.isFailure) errorMessage = r1.exceptionOrNull()?.message
                                    else if (r2.isFailure) errorMessage = r2.exceptionOrNull()?.message
                                    busyMessage = null
                                    reload()
                                }
                            },
                            enabled = busyMessage == null,
                            colors = ButtonDefaults.buttonColors(containerColor = SelloTeal),
                            modifier = Modifier.weight(1f),
                        ) {
                            Icon(Icons.Rounded.AutoAwesome, contentDescription = null, modifier = Modifier.size(18.dp))
                            Spacer(modifier = Modifier.width(6.dp))
                            Text("Generar demo", maxLines = 1)
                        }
                        OutlinedButton(
                            onClick = { importLauncher.launch(arrayOf("*/*")) },
                            enabled = busyMessage == null,
                            modifier = Modifier.weight(1f),
                        ) {
                            Icon(Icons.Rounded.FileUpload, contentDescription = null, modifier = Modifier.size(18.dp))
                            Spacer(modifier = Modifier.width(6.dp))
                            Text("Importar .sllo", maxLines = 1)
                        }
                    }

                    Row(
                        modifier = Modifier.fillMaxWidth(),
                        horizontalArrangement = Arrangement.spacedBy(10.dp),
                    ) {
                        OutlinedButton(
                            onClick = onGoToConverter,
                            modifier = Modifier.weight(1f),
                        ) {
                            Icon(Icons.Rounded.Add, contentDescription = null, modifier = Modifier.size(18.dp))
                            Spacer(modifier = Modifier.width(4.dp))
                            Text("Convertir video", maxLines = 1, fontSize = 12.sp)
                        }
                        OutlinedButton(
                            onClick = onGoToBenchmarks,
                            modifier = Modifier.weight(1f),
                        ) {
                            Icon(Icons.Rounded.GraphicEq, contentDescription = null, modifier = Modifier.size(18.dp))
                            Spacer(modifier = Modifier.width(4.dp))
                            Text("Ir a Benchmarks", maxLines = 1, fontSize = 12.sp)
                        }
                    }
                }
            }
        }

        // Estado de carga o error
        if (busyMessage != null) {
            item {
                StudioCard {
                    Row(
                        modifier = Modifier.padding(14.dp),
                        verticalAlignment = Alignment.CenterVertically,
                        horizontalArrangement = Arrangement.spacedBy(12.dp),
                    ) {
                        CircularProgressIndicator(modifier = Modifier.size(20.dp), strokeWidth = 2.dp, color = SelloTeal)
                        Text(busyMessage!!, color = SelloTextPrimary, fontSize = 13.sp)
                    }
                }
            }
        }
        if (errorMessage != null) {
            item {
                StudioCard {
                    Text(
                        text = errorMessage!!,
                        color = SelloCoral,
                        fontSize = 13.sp,
                        modifier = Modifier.padding(14.dp),
                    )
                }
            }
        }

        // Filtros
        item {
            Row(
                modifier = Modifier
                    .fillMaxWidth()
                    .horizontalScroll(rememberScrollState()),
                horizontalArrangement = Arrangement.spacedBy(8.dp),
            ) {
                GalleryFilter.entries.forEach { f ->
                    FilterChip(
                        selected = filter == f,
                        onClick = { filter = f },
                        label = { Text(f.label, fontSize = 12.sp) },
                        colors = FilterChipDefaults.filterChipColors(
                            selectedContainerColor = SelloTeal.copy(alpha = 0.22f),
                            selectedLabelColor = SelloTeal,
                        ),
                    )
                }
            }
        }

        if (loading) {
            item {
                Box(
                    modifier = Modifier
                        .fillMaxWidth()
                        .padding(vertical = 40.dp),
                    contentAlignment = Alignment.Center,
                ) {
                    CircularProgressIndicator(color = SelloTeal)
                }
            }
        } else if (filtered.isEmpty()) {
            item {
                StudioCard {
                    Column(
                        modifier = Modifier
                            .fillMaxWidth()
                            .padding(28.dp),
                        horizontalAlignment = Alignment.CenterHorizontally,
                        verticalArrangement = Arrangement.spacedBy(8.dp),
                    ) {
                        Icon(
                            Icons.Rounded.PlayArrow,
                            contentDescription = null,
                            tint = SelloTeal,
                            modifier = Modifier.size(40.dp),
                        )
                        Text(
                            "No hay stickers .sllo aquí todavía",
                            color = SelloTextPrimary,
                            fontWeight = FontWeight.Bold,
                        )
                        Text(
                            "Pulsa \"Generar demo\" para crear ejemplos reales en Rust o importa un .sllo desde Termux.",
                            color = SelloTextMuted,
                            fontSize = 12.sp,
                        )
                    }
                }
            }
        } else {
            items(filtered, key = { it.file.absolutePath }) { item ->
                StickerListCard(
                    item = item,
                    onPlay = { onOpenPlayer(item.file.absolutePath) },
                    onInspect = { onOpenInspector(item.file.absolutePath) },
                    onShare = { repository.shareSticker(item.file) },
                    onDelete = {
                        repository.deleteSticker(item.file)
                        reload()
                    },
                )
            }
        }
    }
}

@Composable
private fun StickerListCard(
    item: StickerItem,
    onPlay: () -> Unit,
    onInspect: () -> Unit,
    onShare: () -> Unit,
    onDelete: () -> Unit,
) {
    StudioCard(modifier = Modifier.clickable { onPlay() }) {
        Row(
            modifier = Modifier
                .fillMaxWidth()
                .padding(12.dp),
            verticalAlignment = Alignment.CenterVertically,
            horizontalArrangement = Arrangement.spacedBy(12.dp),
        ) {
            Box(
                modifier = Modifier
                    .size(72.dp)
                    .clip(RoundedCornerShape(14.dp))
                    .background(StudioCardElevated),
                contentAlignment = Alignment.Center,
            ) {
                CheckerboardBackground(modifier = Modifier.fillMaxSize(), cellSize = 8.dp)
                if (item.thumbnail != null) {
                    Image(
                        bitmap = item.thumbnail.asImageBitmap(),
                        contentDescription = item.name,
                        contentScale = ContentScale.Fit,
                        modifier = Modifier.fillMaxSize(),
                    )
                } else {
                    Icon(Icons.Rounded.PlayArrow, contentDescription = null, tint = SelloTeal)
                }
            }

            Column(
                modifier = Modifier.weight(1f),
                verticalArrangement = Arrangement.spacedBy(4.dp),
            ) {
                Row(
                    verticalAlignment = Alignment.CenterVertically,
                    horizontalArrangement = Arrangement.spacedBy(6.dp),
                ) {
                    Text(
                        text = item.name,
                        color = SelloTextPrimary,
                        fontWeight = FontWeight.Bold,
                        fontSize = 14.sp,
                        maxLines = 1,
                        overflow = TextOverflow.Ellipsis,
                        modifier = Modifier.weight(1f, fill = false),
                    )
                    if (item.crcOk) {
                        Icon(
                            Icons.Rounded.Verified,
                            contentDescription = "CRC32 OK",
                            tint = SelloEmerald,
                            modifier = Modifier.size(15.dp),
                        )
                    }
                }
                Text(
                    text = "${item.width}×${item.height} · ${String.format(Locale.US, "%.0f", item.fps)} fps · ${formatDuration(item.durationMs)} · ${formatBytes(item.sizeBytes)}",
                    color = SelloTextMuted,
                    fontSize = 11.sp,
                    maxLines = 1,
                    overflow = TextOverflow.Ellipsis,
                )
                Row(horizontalArrangement = Arrangement.spacedBy(6.dp)) {
                    MetricChip(
                        text = if (item.epsilon == 0) "Lossless" else "ε=${item.epsilon}",
                        accent = if (item.epsilon == 0) SelloEmerald else SelloAmber,
                    )
                    if (item.hasAudio) {
                        MetricChip(text = "Audio", accent = SelloTeal)
                    }
                    MetricChip(text = "${item.frameCount} f", accent = Color(0xFF818CF8))
                }
            }

            Column(horizontalAlignment = Alignment.End) {
                IconButton(onClick = onInspect, modifier = Modifier.size(34.dp)) {
                    Icon(Icons.Rounded.Info, contentDescription = "Info técnica", tint = SelloTeal, modifier = Modifier.size(19.dp))
                }
                Row {
                    IconButton(onClick = onShare, modifier = Modifier.size(32.dp)) {
                        Icon(Icons.Rounded.Share, contentDescription = "Compartir", tint = SelloTextMuted, modifier = Modifier.size(17.dp))
                    }
                    IconButton(onClick = onDelete, modifier = Modifier.size(32.dp)) {
                        Icon(Icons.Rounded.DeleteOutline, contentDescription = "Eliminar", tint = SelloCoral, modifier = Modifier.size(17.dp))
                    }
                }
            }
        }
    }
}

private fun queryFileName(context: android.content.Context, uri: Uri): String? {
    return try {
        context.contentResolver.query(uri, arrayOf(OpenableColumns.DISPLAY_NAME), null, null, null)
            ?.use { c ->
                if (c.moveToFirst()) c.getString(0) else null
            }
    } catch (_: Throwable) {
        null
    }
}
