//! Codificador completo del formato **Sello** (`.sllo`).
//!
//! Estrategia de compresión sin pérdida y casi sin pérdida:
//! - **I-frames (`Keyframe`):**
//!   - Submodo `0`: Paleta exacta (`<= 256` colores RGBA únicos) + compresión híbrida.
//!   - Submodo `1`: Transformada reversible `YCoCg-R` + predictor espacial adaptativo por fila
//!     (`MED`/`Paeth`/...) + `RLE0+Rice` / `LZ-Sello` / `rANS` (solo en `epsilon == 0`).
//!   - Submodo `2`: `RGBA` directo con predictor adaptativo de lazo cerrado (`near-lossless`,
//!     garantía matemática `|x - x̂| <= epsilon` por canal).
//! - **P-frames (`Delta`):**
//!   - Submodo `0`: fotograma idéntico al anterior (`1` byte de carga útil).
//!   - Submodo `1`: bloques `8×8` (`Skip` / `CopyMv` / `DeltaMv` con Diamond Search `±8 px`)
//!     + residuos cuantizados en lazo cerrado por canal.
//!   - Si un P-frame resulta más grande que un I-frame (p. ej. cambio brusco de escena),
//!     el codificador emite automáticamente un I-frame más pequeño.
//! - **Audio:** chunks independientes de `2048` frames usando lifting `Mid/Side` + predictor
//!   lineal entero (`0..=3`) + compresión híbrida.

use std::collections::HashMap;
use std::io::{Cursor, Seek, SeekFrom, Write};

use crate::container::header::{HEADER_SIZE, SelloHeader};
use crate::container::index::{IndexEntry, serialize_index};
use crate::container::io::{CHUNK_HEADER_SIZE, Chunk, ChunkType, write_chunk};
use crate::container::{
    FLAG_CLEAN_ALPHA, FLAG_HAS_AUDIO, FLAG_LOOP, FLAG_NEAR_LOSSLESS, MAX_DURATION_SECS,
    MAX_FPS, MAX_FRAMES, MAX_HEIGHT, MAX_WIDTH, ResolutionPreset,
};
use crate::entropy::{compress_bytes, compress_i16_plane, compress_i32_audio};
use crate::math::audio_lpc::{encode_audio_channel, stereo_to_mid_side};
use crate::math::color::{clean_transparent_rgb, rgba_to_direct_planes, rgba_to_ycocg_planes};
use crate::math::motion::{
    BLOCK_SIZE, BlockMode, build_motion_prediction, find_best_block_mode, serialize_block_modes,
};
use crate::math::predict::{dequantize_residual, encode_plane_adaptive, quantize_residual};

use super::{AudioTrack, EncodeOptions, StickerInput};

const AUDIO_CHUNK_FRAMES: usize = 2048;

fn write_len_prefixed(dst: &mut Vec<u8>, data: &[u8]) {
    dst.extend_from_slice(&(data.len() as u32).to_le_bytes());
    dst.extend_from_slice(data);
}

/// Intenta codificar un fotograma usando una paleta exacta de hasta 256 colores RGBA únicos.
fn try_encode_palette_frame(rgba: &[u8]) -> Option<Vec<u8>> {
    let pixel_count = rgba.len() / 4;
    let mut map: HashMap<u32, u8> = HashMap::new();
    let mut palette = Vec::with_capacity(256 * 4);
    let mut indices = Vec::with_capacity(pixel_count);

    for px in rgba.chunks_exact(4) {
        let key = u32::from_le_bytes([px[0], px[1], px[2], px[3]]);
        if let Some(&idx) = map.get(&key) {
            indices.push(idx);
        } else {
            if map.len() >= 256 {
                return None;
            }
            let idx = map.len() as u8;
            map.insert(key, idx);
            palette.extend_from_slice(px);
            indices.push(idx);
        }
    }

    let palette_len = map.len();
    let comp_palette = compress_bytes(&palette);
    let comp_indices = compress_bytes(&indices);

    let mut payload = Vec::with_capacity(2 + 4 + comp_palette.len() + 4 + comp_indices.len());
    payload.push(0u8); // submodo 0 = Paleta exacta
    payload.push((palette_len - 1) as u8);
    write_len_prefixed(&mut payload, &comp_palette);
    write_len_prefixed(&mut payload, &comp_indices);
    Some(payload)
}

/// Codifica un keyframe usando `YCoCg-R` (lossless exacto) o `RGBA` directo (`near-lossless`).
/// Devuelve `(payload, frame_reconstruido)`.
fn encode_keyframe_planes(
    rgba: &[u8],
    width: usize,
    height: usize,
    epsilon: u8,
) -> (Vec<u8>, Vec<u8>) {
    if epsilon == 0 {
        let (y_p, co_p, cg_p, a_p) = rgba_to_ycocg_planes(rgba);
        let planes = [
            (y_p, 0i16, 255i16),
            (co_p, -255i16, 255i16),
            (cg_p, -255i16, 255i16),
            (a_p, 0i16, 255i16),
        ];

        let mut payload = Vec::with_capacity(rgba.len() / 2);
        payload.push(1u8); // submodo 1 = YCoCg-R lossless
        for (plane, min_v, max_v) in &planes {
            let (filters, residuals, _) =
                encode_plane_adaptive(plane, width, height, 0, *min_v, *max_v);
            let comp_filters = compress_bytes(&filters);
            let comp_res = compress_i16_plane(&residuals);
            write_len_prefixed(&mut payload, &comp_filters);
            write_len_prefixed(&mut payload, &comp_res);
        }

        // En epsilon == 0 la reconstrucción es bit a bit idéntica a la entrada.
        (payload, rgba.to_vec())
    } else {
        let planes = rgba_to_direct_planes(rgba);
        let mut recon_planes: [Vec<i16>; 4] = [Vec::new(), Vec::new(), Vec::new(), Vec::new()];
        let mut payload = Vec::with_capacity(rgba.len() / 2);
        payload.push(2u8); // submodo 2 = RGBA directo near-lossless

        for i in 0..4 {
            let (filters, residuals, recon) =
                encode_plane_adaptive(&planes[i], width, height, epsilon, 0, 255);
            let comp_filters = compress_bytes(&filters);
            let comp_res = compress_i16_plane(&residuals);
            write_len_prefixed(&mut payload, &comp_filters);
            write_len_prefixed(&mut payload, &comp_res);
            recon_planes[i] = recon;
        }

        let recon_rgba = crate::math::color::direct_planes_to_rgba(&recon_planes);
        (payload, recon_rgba)
    }
}

fn encode_keyframe(rgba: &[u8], width: usize, height: usize, epsilon: u8) -> (Vec<u8>, Vec<u8>) {
    let (plane_payload, recon) = encode_keyframe_planes(rgba, width, height, epsilon);
    if epsilon == 0
        && let Some(pal_payload) = try_encode_palette_frame(rgba)
        && pal_payload.len() < plane_payload.len()
    {
        return (pal_payload, rgba.to_vec());
    }
    (plane_payload, recon)
}

/// Codifica un P-frame (delta temporal con bloques `8×8` y Diamond Search entero).
fn encode_delta_frame(
    cur: &[u8],
    prev: &[u8],
    width: usize,
    height: usize,
    epsilon: u8,
) -> Result<(Vec<u8>, Vec<u8>), String> {
    // Atajo rápido: si los bytes son idénticos, evita recorrer píxel por píxel (clave en 60 fps).
    if cur == prev {
        return Ok((vec![0u8], prev.to_vec()));
    }
    if epsilon > 0 {
        let within_eps = cur
            .iter()
            .zip(prev.iter())
            .all(|(&a, &b)| a.abs_diff(b) <= epsilon);
        if within_eps {
            return Ok((vec![0u8], prev.to_vec()));
        }
    }

    let blocks_x = width.div_ceil(BLOCK_SIZE);
    let blocks_y = height.div_ceil(BLOCK_SIZE);
    let mut modes = Vec::with_capacity(blocks_x * blocks_y);

    for by_idx in 0..blocks_y {
        let by = by_idx * BLOCK_SIZE;
        for bx_idx in 0..blocks_x {
            let bx = bx_idx * BLOCK_SIZE;
            modes.push(find_best_block_mode(cur, prev, width, height, bx, by, epsilon));
        }
    }

    let pred = build_motion_prediction(prev, width, height, &modes)?;
    let mut recon = pred.clone();
    let mut res_planes: [Vec<i16>; 4] = [Vec::new(), Vec::new(), Vec::new(), Vec::new()];

    // Almacena residuos únicamente para los bloques marcados como `DeltaMv`.
    for by_idx in 0..blocks_y {
        let by = by_idx * BLOCK_SIZE;
        let bh = BLOCK_SIZE.min(height - by);
        for bx_idx in 0..blocks_x {
            let mode = modes[by_idx * blocks_x + bx_idx];
            if !matches!(mode, BlockMode::DeltaMv { .. }) {
                continue;
            }
            let bx = bx_idx * BLOCK_SIZE;
            let bw = BLOCK_SIZE.min(width - bx);
            for y in 0..bh {
                for x in 0..bw {
                    let idx = ((by + y) * width + (bx + x)) * 4;
                    for c in 0..4 {
                        let p = pred[idx + c] as i16;
                        let o = cur[idx + c] as i16;
                        let q = quantize_residual(o - p, epsilon);
                        let r = (p + dequantize_residual(q, epsilon)).clamp(0, 255);
                        recon[idx + c] = r as u8;
                        res_planes[c].push(q);
                    }
                }
            }
        }
    }

    let raw_modes = serialize_block_modes(&modes);
    let comp_modes = compress_bytes(&raw_modes);

    let mut payload = Vec::with_capacity(1 + 4 + comp_modes.len() + res_planes[0].len());
    payload.push(1u8); // submodo 1 = Delta temporal 8x8 con MV
    write_len_prefixed(&mut payload, &comp_modes);
    for plane in &res_planes {
        let comp_res = compress_i16_plane(plane);
        write_len_prefixed(&mut payload, &comp_res);
    }

    Ok((payload, recon))
}

/// Codifica un chunk de audio PCM16 usando Mid/Side (si estéreo) + predictor LPC entero.
fn encode_audio_chunk(channels: u8, interleaved: &[i16]) -> Vec<u8> {
    let frames = interleaved.len() / channels as usize;
    let mut payload = Vec::with_capacity(interleaved.len() * 2 + 16);
    payload.extend_from_slice(&(frames as u32).to_le_bytes());

    if channels == 1 {
        let ch0: Vec<i32> = interleaved.iter().map(|&s| s as i32).collect();
        let (order, res) = encode_audio_channel(&ch0);
        let comp = compress_i32_audio(&res);
        payload.push(order);
        write_len_prefixed(&mut payload, &comp);
    } else {
        let mut mid = Vec::with_capacity(frames);
        let mut side = Vec::with_capacity(frames);
        for pair in interleaved.chunks_exact(2) {
            let (m, s) = stereo_to_mid_side(pair[0], pair[1]);
            mid.push(m);
            side.push(s);
        }
        let (ord_m, res_m) = encode_audio_channel(&mid);
        let (ord_s, res_s) = encode_audio_channel(&side);
        let comp_m = compress_i32_audio(&res_m);
        let comp_s = compress_i32_audio(&res_s);

        payload.push(ord_m);
        write_len_prefixed(&mut payload, &comp_m);
        payload.push(ord_s);
        write_len_prefixed(&mut payload, &comp_s);
    }

    payload
}

/// Estadísticas finales producidas por `StreamEncoder::finish`.
#[derive(Debug, Clone)]
pub struct StreamEncodeStats {
    pub total_bytes: u64,
    pub frame_count: u32,
    pub keyframe_count: u32,
    pub delta_frame_count: u32,
    pub audio_chunk_count: u32,
}

/// Codificador **streaming** de baja RAM para el formato `.sllo`.
///
/// Mantiene en memoria únicamente **1 fotograma de referencia** (`prev_recon`)
/// —~256 KB en `256×256`, ~1 MB en `512×512`, ~4 MB en `1024×1024`—
/// escribiendo cada chunk directamente a disco (o cualquier `Write + Seek`).
pub struct StreamEncoder<W: Write + Seek> {
    writer: W,
    header: SelloHeader,
    epsilon: u8,
    gop_size: u16,
    clean_alpha: bool,
    current_offset: u64,
    frame_idx: u32,
    keyframe_count: u32,
    delta_frame_count: u32,
    audio_chunk_count: u32,
    index_entries: Vec<IndexEntry>,
    prev_recon: Option<Vec<u8>>,
    work_frame: Vec<u8>,
    audio_chunks: Vec<(u32, Vec<u8>)>,
    next_audio_idx: usize,
}

impl<W: Write + Seek> StreamEncoder<W> {
    /// Inicializa un codificador streaming reservando 48 bytes para la cabecera final.
    pub fn new(
        mut writer: W,
        width: u16,
        height: u16,
        fps_num: u32,
        fps_den: u32,
        audio: Option<AudioTrack>,
        options: &EncodeOptions,
    ) -> Result<Self, String> {
        if width == 0 || height == 0 || width > MAX_WIDTH || height > MAX_HEIGHT {
            return Err(format!(
                "Resolución {width}x{height} fuera de rango (1..={MAX_WIDTH}x1..={MAX_HEIGHT})"
            ));
        }
        if fps_num == 0 || fps_den == 0 {
            return Err("La tasa de fotogramas racional no puede tener ceros".into());
        }
        if (fps_num as u64) > (MAX_FPS as u64) * (fps_den as u64) {
            return Err(format!("FPS excede el límite v1 de {MAX_FPS} fps"));
        }
        if options.epsilon > 8 {
            return Err(format!("Epsilon {} fuera de rango (0..=8)", options.epsilon));
        }

        let (audio_channels, audio_sample_rate) = match &audio {
            Some(a) if a.channels == 1 || a.channels == 2 => {
                if a.sample_rate == 0 {
                    return Err("La frecuencia de muestreo de audio debe ser mayor que 0".into());
                }
                if !a.samples.len().is_multiple_of(a.channels as usize) {
                    return Err(
                        "La cantidad de muestras de audio no es múltiplo de los canales".into(),
                    );
                }
                (a.channels, a.sample_rate)
            }
            Some(a) => return Err(format!("Canales de audio no soportados: {}", a.channels)),
            None => (0, 0),
        };

        let mut flags = 0u16;
        if options.loop_playback {
            flags |= FLAG_LOOP;
        }
        if audio_channels > 0 {
            flags |= FLAG_HAS_AUDIO;
        }
        if options.epsilon > 0 {
            flags |= FLAG_NEAR_LOSSLESS;
        }
        if options.clean_alpha {
            flags |= FLAG_CLEAN_ALPHA;
        }

        let gop = options.gop_size.max(1);
        let header = SelloHeader {
            width,
            height,
            fps_num,
            fps_den,
            frame_count: 1, // Se actualiza con el conteo real en `finish()`.
            gop_size: gop,
            flags,
            epsilon: options.epsilon,
            preset: ResolutionPreset::from_dims(width, height),
            audio_channels,
            audio_sample_rate,
            index_offset: 0,
        };

        // Reserva espacio para la cabecera fija de 48 bytes al inicio del archivo.
        writer
            .write_all(&[0u8; HEADER_SIZE])
            .map_err(|e| format!("Error escribiendo cabecera provisional: {e}"))?;

        let audio_chunks = build_audio_chunks(audio.as_ref());
        let expected_len = width as usize * height as usize * 4;

        Ok(Self {
            writer,
            header,
            epsilon: options.epsilon,
            gop_size: gop,
            clean_alpha: options.clean_alpha,
            current_offset: HEADER_SIZE as u64,
            frame_idx: 0,
            keyframe_count: 0,
            delta_frame_count: 0,
            audio_chunk_count: 0,
            index_entries: Vec::new(),
            prev_recon: None,
            work_frame: Vec::with_capacity(if options.clean_alpha { expected_len } else { 0 }),
            audio_chunks,
            next_audio_idx: 0,
        })
    }

    fn write_chunk_streaming(&mut self, chunk: &Chunk) -> Result<u64, String> {
        let offset = self.current_offset;
        let mut buf = Vec::with_capacity(CHUNK_HEADER_SIZE + chunk.payload.len());
        write_chunk(&mut buf, chunk);
        self.writer
            .write_all(&buf)
            .map_err(|e| format!("Error escribiendo chunk al archivo: {e}"))?;
        self.current_offset += buf.len() as u64;
        Ok(offset)
    }

    /// Codifica y escribe **un único fotograma `RGBA8`** liberando memoria inmediatamente.
    pub fn push_frame(&mut self, raw_frame: &[u8]) -> Result<u64, String> {
        let width = self.header.width as usize;
        let height = self.header.height as usize;
        let expected_frame_len = width * height * 4;
        if raw_frame.len() != expected_frame_len {
            return Err(format!(
                "El fotograma {} mide {} bytes, se esperaban {expected_frame_len}",
                self.frame_idx,
                raw_frame.len()
            ));
        }

        let next_count = self.frame_idx + 1;
        if next_count > MAX_FRAMES {
            return Err(format!("Se excedió el límite v1 de {MAX_FRAMES} fotogramas"));
        }
        if (next_count as u128) * (self.header.fps_den as u128)
            > (MAX_DURATION_SECS as u128) * (self.header.fps_num as u128)
        {
            return Err(format!(
                "La duración excede el límite v1 de {MAX_DURATION_SECS} segundos"
            ));
        }

        let ts_ms = ((self.frame_idx as u128) * (self.header.fps_den as u128) * 1000
            / (self.header.fps_num as u128)) as u32;

        // Intercala los chunks de audio cuyo timestamp ya corresponde a este fotograma.
        while self.next_audio_idx < self.audio_chunks.len()
            && self.audio_chunks[self.next_audio_idx].0 <= ts_ms
        {
            let (a_ts, a_payload) = self.audio_chunks[self.next_audio_idx].clone();
            self.write_chunk_streaming(&Chunk {
                chunk_type: ChunkType::Audio,
                flags: 0,
                timestamp_ms: a_ts,
                payload: a_payload,
            })?;
            self.audio_chunk_count += 1;
            self.next_audio_idx += 1;
        }

        let frame_slice: &[u8] = if self.clean_alpha {
            self.work_frame.clear();
            self.work_frame.extend_from_slice(raw_frame);
            clean_transparent_rgb(&mut self.work_frame);
            &self.work_frame
        } else {
            raw_frame
        };

        let force_key =
            self.frame_idx == 0 || self.frame_idx.is_multiple_of(self.gop_size as u32);
        let (chunk_type, payload, recon) = if force_key || self.prev_recon.is_none() {
            let (p, r) = encode_keyframe(frame_slice, width, height, self.epsilon);
            (ChunkType::Keyframe, p, r)
        } else {
            let prev = self.prev_recon.as_ref().unwrap();
            let (dp, dr) = encode_delta_frame(frame_slice, prev, width, height, self.epsilon)?;
            let i_fallback_thresh = width * height / 2;
            if dp.len() > i_fallback_thresh {
                let (kp, kr) = encode_keyframe(frame_slice, width, height, self.epsilon);
                if kp.len() < dp.len() {
                    (ChunkType::Keyframe, kp, kr)
                } else {
                    (ChunkType::Delta, dp, dr)
                }
            } else {
                (ChunkType::Delta, dp, dr)
            }
        };

        let chunk_offset = self.write_chunk_streaming(&Chunk {
            chunk_type,
            flags: 0,
            timestamp_ms: ts_ms,
            payload,
        })?;

        if chunk_type == ChunkType::Keyframe {
            self.keyframe_count += 1;
        } else {
            self.delta_frame_count += 1;
        }

        self.index_entries.push(IndexEntry {
            frame_index: self.frame_idx,
            chunk_offset,
            timestamp_ms: ts_ms,
            is_keyframe: chunk_type == ChunkType::Keyframe,
        });
        self.prev_recon = Some(recon);
        self.frame_idx = next_count;
        Ok(self.current_offset)
    }

    /// Vuelca audio restante, escribe la tabla de índice y actualiza la cabecera en offset 0.
    pub fn finish(mut self) -> Result<StreamEncodeStats, String> {
        if self.frame_idx == 0 {
            return Err("No se recibió ningún fotograma para codificar".into());
        }

        while self.next_audio_idx < self.audio_chunks.len() {
            let (a_ts, a_payload) = self.audio_chunks[self.next_audio_idx].clone();
            self.write_chunk_streaming(&Chunk {
                chunk_type: ChunkType::Audio,
                flags: 0,
                timestamp_ms: a_ts,
                payload: a_payload,
            })?;
            self.audio_chunk_count += 1;
            self.next_audio_idx += 1;
        }

        let index_offset = self.current_offset;
        let index_bytes = serialize_index(&self.index_entries);
        self.writer
            .write_all(&index_bytes)
            .map_err(|e| format!("Error escribiendo tabla de índice: {e}"))?;
        self.current_offset += index_bytes.len() as u64;

        self.header.frame_count = self.frame_idx;
        self.header.index_offset = index_offset;
        self.header.validate()?;

        let header_bytes = self.header.to_bytes();
        self.writer
            .seek(SeekFrom::Start(0))
            .map_err(|e| format!("Error volviendo al inicio para sellar cabecera: {e}"))?;
        self.writer
            .write_all(&header_bytes)
            .map_err(|e| format!("Error escribiendo cabecera final: {e}"))?;
        self.writer
            .flush()
            .map_err(|e| format!("Error vaciando buffer de salida: {e}"))?;

        Ok(StreamEncodeStats {
            total_bytes: self.current_offset,
            frame_count: self.frame_idx,
            keyframe_count: self.keyframe_count,
            delta_frame_count: self.delta_frame_count,
            audio_chunk_count: self.audio_chunk_count,
        })
    }
}

/// Codifica un `StickerInput` completo en memoria delegando en `StreamEncoder`.
pub fn encode_sticker(input: &StickerInput, options: &EncodeOptions) -> Result<Vec<u8>, String> {
    if input.frames.is_empty() {
        return Err("No hay fotogramas para codificar".into());
    }
    let mut cursor = Cursor::new(Vec::new());
    let mut enc = StreamEncoder::new(
        &mut cursor,
        input.width,
        input.height,
        input.fps_num,
        input.fps_den,
        input.audio.clone(),
        options,
    )?;
    for frame in &input.frames {
        enc.push_frame(frame)?;
    }
    enc.finish()?;
    Ok(cursor.into_inner())
}

fn build_audio_chunks(audio: Option<&AudioTrack>) -> Vec<(u32, Vec<u8>)> {
    let Some(track) = audio else {
        return Vec::new();
    };
    let ch = track.channels as usize;
    let chunk_samples = AUDIO_CHUNK_FRAMES * ch;
    let mut chunks = Vec::new();
    let mut offset = 0usize;

    while offset < track.samples.len() {
        let end = (offset + chunk_samples).min(track.samples.len());
        let frame_pos = offset / ch;
        let ts_ms = ((frame_pos as u128) * 1000 / (track.sample_rate as u128)) as u32;
        let payload = encode_audio_chunk(track.channels, &track.samples[offset..end]);
        chunks.push((ts_ms, payload));
        offset = end;
    }

    chunks
}
