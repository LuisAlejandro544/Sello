//! Decodificador e inspector en streaming para archivos `.sllo`.
//!
//! Emplea únicamente aritmética entera y validación estricta de límites y CRC32 en
//! cabecera, chunks y tabla de índice, asegurando decodificación segura y rápida
//! incluso en dispositivos de gama baja de 32 y 64 bits.

use std::fs::File;
use std::io::{BufReader, Read};
use std::path::Path;

use crate::container::header::{HEADER_SIZE, SelloHeader};
use crate::container::index::deserialize_index;
use crate::container::io::{CHUNK_HEADER_SIZE, ChunkType, read_chunk};
use crate::entropy::{decompress_bytes, decompress_i16_plane, decompress_i32_audio};
use crate::math::audio_lpc::{decode_audio_channel, mid_side_to_stereo};
use crate::math::color::{direct_planes_to_rgba, ycocg_planes_to_rgba};
use crate::math::motion::{
    BLOCK_SIZE, BlockMode, build_motion_prediction, deserialize_block_modes,
};
use crate::math::predict::{decode_plane_adaptive, dequantize_residual};
use crc32fast::Hasher;

use super::{AudioTrack, DecodedSticker, StickerInfo};

fn read_len_prefixed<'a>(src: &'a [u8], pos: &mut usize) -> Result<&'a [u8], String> {
    if *pos + 4 > src.len() {
        return Err("Campo con prefijo de longitud truncado".into());
    }
    let len = u32::from_le_bytes([src[*pos], src[*pos + 1], src[*pos + 2], src[*pos + 3]]) as usize;
    *pos += 4;
    let end = pos
        .checked_add(len)
        .ok_or_else(|| "Desbordamiento de longitud de sub-bloque".to_string())?;
    if end > src.len() {
        return Err("Sub-bloque truncado dentro del chunk".into());
    }
    let slice = &src[*pos..end];
    *pos = end;
    Ok(slice)
}

fn decode_keyframe(payload: &[u8], width: usize, height: usize, epsilon: u8) -> Result<Vec<u8>, String> {
    if payload.is_empty() {
        return Err("Payload de keyframe vacío".into());
    }
    let submode = payload[0];
    let mut pos = 1usize;
    let pixel_count = width * height;

    match submode {
        // Submodo 0: Paleta exacta RGBA
        0 => {
            if pos >= payload.len() {
                return Err("Tamaño de paleta truncado".into());
            }
            let palette_len = payload[pos] as usize + 1;
            pos += 1;
            let comp_palette = read_len_prefixed(payload, &mut pos)?;
            let comp_indices = read_len_prefixed(payload, &mut pos)?;
            let palette = decompress_bytes(comp_palette)?;
            let indices = decompress_bytes(comp_indices)?;

            if palette.len() != palette_len * 4 {
                return Err("Tamaño de paleta descomprimida no coincide".into());
            }
            if indices.len() != pixel_count {
                return Err("Cantidad de índices de paleta no coincide con la resolución".into());
            }

            let mut rgba = Vec::with_capacity(pixel_count * 4);
            for &idx in &indices {
                if (idx as usize) >= palette_len {
                    return Err(format!("Índice de paleta fuera de rango: {idx}"));
                }
                let p = idx as usize * 4;
                rgba.extend_from_slice(&palette[p..p + 4]);
            }
            Ok(rgba)
        }
        // Submodo 1: YCoCg-R exacto + predictor adaptativo
        1 => {
            let bounds = [(0i16, 255i16), (-255i16, 255i16), (-255i16, 255i16), (0i16, 255i16)];
            let mut decoded_planes = Vec::with_capacity(4);
            for &(min_v, max_v) in &bounds {
                let comp_filters = read_len_prefixed(payload, &mut pos)?;
                let comp_res = read_len_prefixed(payload, &mut pos)?;
                let filters = decompress_bytes(comp_filters)?;
                let residuals = decompress_i16_plane(comp_res, pixel_count)?;
                let plane =
                    decode_plane_adaptive(&filters, &residuals, width, height, 0, min_v, max_v)?;
                decoded_planes.push(plane);
            }
            Ok(ycocg_planes_to_rgba(
                &decoded_planes[0],
                &decoded_planes[1],
                &decoded_planes[2],
                &decoded_planes[3],
            ))
        }
        // Submodo 2: RGBA directo near-lossless
        2 => {
            let mut planes: [Vec<i16>; 4] = [Vec::new(), Vec::new(), Vec::new(), Vec::new()];
            for plane in &mut planes {
                let comp_filters = read_len_prefixed(payload, &mut pos)?;
                let comp_res = read_len_prefixed(payload, &mut pos)?;
                let filters = decompress_bytes(comp_filters)?;
                let residuals = decompress_i16_plane(comp_res, pixel_count)?;
                *plane = decode_plane_adaptive(&filters, &residuals, width, height, epsilon, 0, 255)?;
            }
            Ok(direct_planes_to_rgba(&planes))
        }
        _ => Err(format!("Submodo de keyframe desconocido: {submode}")),
    }
}

fn decode_delta_frame(
    payload: &[u8],
    prev: &[u8],
    width: usize,
    height: usize,
    epsilon: u8,
) -> Result<Vec<u8>, String> {
    if payload.is_empty() {
        return Err("Payload de delta frame vacío".into());
    }
    let submode = payload[0];
    match submode {
        0 => Ok(prev.to_vec()),
        1 => {
            let mut pos = 1usize;
            let blocks_x = width.div_ceil(BLOCK_SIZE);
            let blocks_y = height.div_ceil(BLOCK_SIZE);
            let block_count = blocks_x * blocks_y;

            let comp_modes = read_len_prefixed(payload, &mut pos)?;
            let raw_modes = decompress_bytes(comp_modes)?;
            let (modes, _) = deserialize_block_modes(&raw_modes, block_count)?;

            // Cuenta exactamente cuántos píxeles pertenecen a bloques con residuos (`DeltaMv`).
            let mut delta_pixels = 0usize;
            for by_idx in 0..blocks_y {
                let by = by_idx * BLOCK_SIZE;
                let bh = BLOCK_SIZE.min(height - by);
                for bx_idx in 0..blocks_x {
                    if matches!(modes[by_idx * blocks_x + bx_idx], BlockMode::DeltaMv { .. }) {
                        let bx = bx_idx * BLOCK_SIZE;
                        let bw = BLOCK_SIZE.min(width - bx);
                        delta_pixels += bw * bh;
                    }
                }
            }

            let mut res_planes: [Vec<i16>; 4] = [Vec::new(), Vec::new(), Vec::new(), Vec::new()];
            for plane in &mut res_planes {
                let comp_res = read_len_prefixed(payload, &mut pos)?;
                *plane = decompress_i16_plane(comp_res, delta_pixels)?;
            }

            let mut frame = build_motion_prediction(prev, width, height, &modes)?;
            let mut r_idx = 0usize;
            for by_idx in 0..blocks_y {
                let by = by_idx * BLOCK_SIZE;
                let bh = BLOCK_SIZE.min(height - by);
                for bx_idx in 0..blocks_x {
                    if !matches!(modes[by_idx * blocks_x + bx_idx], BlockMode::DeltaMv { .. }) {
                        continue;
                    }
                    let bx = bx_idx * BLOCK_SIZE;
                    let bw = BLOCK_SIZE.min(width - bx);
                    for y in 0..bh {
                        for x in 0..bw {
                            let p_off = ((by + y) * width + (bx + x)) * 4;
                            for c in 0..4 {
                                let p = frame[p_off + c] as i16;
                                let d = dequantize_residual(res_planes[c][r_idx], epsilon);
                                frame[p_off + c] = (p + d).clamp(0, 255) as u8;
                            }
                            r_idx += 1;
                        }
                    }
                }
            }

            Ok(frame)
        }
        _ => Err(format!("Submodo de delta frame desconocido: {submode}")),
    }
}

fn decode_audio_chunk(channels: u8, payload: &[u8]) -> Result<Vec<i16>, String> {
    if payload.len() < 5 {
        return Err("Chunk de audio truncado".into());
    }
    let frames = u32::from_le_bytes([payload[0], payload[1], payload[2], payload[3]]) as usize;
    let mut pos = 4usize;

    if channels == 1 {
        let order = payload[pos];
        pos += 1;
        let comp = read_len_prefixed(payload, &mut pos)?;
        let res = decompress_i32_audio(comp, frames)?;
        let samples = decode_audio_channel(order, &res)?;
        Ok(samples.into_iter().map(|s| s as i16).collect())
    } else {
        let ord_m = payload[pos];
        pos += 1;
        let comp_m = read_len_prefixed(payload, &mut pos)?;
        if pos >= payload.len() {
            return Err("Canal lateral de audio truncado".into());
        }
        let ord_s = payload[pos];
        pos += 1;
        let comp_s = read_len_prefixed(payload, &mut pos)?;

        let res_m = decompress_i32_audio(comp_m, frames)?;
        let res_s = decompress_i32_audio(comp_s, frames)?;
        let mid = decode_audio_channel(ord_m, &res_m)?;
        let side = decode_audio_channel(ord_s, &res_s)?;

        let mut out = Vec::with_capacity(frames * 2);
        for i in 0..frames {
            let (l, r) = mid_side_to_stereo(mid[i], side[i]);
            out.push(l);
            out.push(r);
        }
        Ok(out)
    }
}

/// Decodifica completamente un archivo `.sllo` verificando integridad en cada capa.
pub fn decode_sticker(data: &[u8]) -> Result<DecodedSticker, String> {
    let header = SelloHeader::from_bytes(data)?;
    let index_offset = header.index_offset as usize;
    if index_offset < HEADER_SIZE || index_offset > data.len() {
        return Err("Offset de tabla de índice fuera de rango".into());
    }
    let index = deserialize_index(&data[index_offset..])?;

    let width = header.width as usize;
    let height = header.height as usize;
    let mut frames = Vec::with_capacity(header.frame_count as usize);
    let mut audio_samples = Vec::new();
    let mut pos = HEADER_SIZE;

    while pos < index_offset {
        let (chunk, next_pos) = read_chunk(data, pos)?;
        if next_pos > index_offset {
            return Err("Un chunk invade la tabla de índice".into());
        }
        match chunk.chunk_type {
            ChunkType::Keyframe => {
                let frame = decode_keyframe(&chunk.payload, width, height, header.epsilon)?;
                frames.push(frame);
            }
            ChunkType::Delta => {
                let prev = frames
                    .last()
                    .ok_or_else(|| "Delta frame encontrado antes de un keyframe".to_string())?;
                let frame = decode_delta_frame(&chunk.payload, prev, width, height, header.epsilon)?;
                frames.push(frame);
            }
            ChunkType::Audio => {
                if header.audio_channels == 0 {
                    return Err("Chunk de audio inesperado en archivo sin pista de audio".into());
                }
                let decoded = decode_audio_chunk(header.audio_channels, &chunk.payload)?;
                audio_samples.extend_from_slice(&decoded);
            }
        }
        pos = next_pos;
    }

    if frames.len() != header.frame_count as usize {
        return Err(format!(
            "Se decodificaron {} fotogramas, la cabecera declara {}",
            frames.len(),
            header.frame_count
        ));
    }

    let audio = if header.audio_channels > 0 {
        Some(AudioTrack {
            sample_rate: header.audio_sample_rate,
            channels: header.audio_channels,
            samples: audio_samples,
        })
    } else {
        None
    };

    Ok(DecodedSticker {
        header,
        index,
        frames,
        audio,
    })
}

/// Inspecciona la estructura y estadísticas de un archivo `.sllo` sin descomprimir píxeles.
pub fn inspect_sticker(data: &[u8]) -> Result<StickerInfo, String> {
    let header = SelloHeader::from_bytes(data)?;
    let index_offset = header.index_offset as usize;
    if index_offset < HEADER_SIZE || index_offset > data.len() {
        return Err("Offset de tabla de índice fuera de rango".into());
    }
    let _index = deserialize_index(&data[index_offset..])?;

    let mut keyframe_count = 0usize;
    let mut delta_frame_count = 0usize;
    let mut audio_chunk_count = 0usize;
    let mut video_payload_bytes = 0usize;
    let mut audio_payload_bytes = 0usize;

    let mut pos = HEADER_SIZE;
    while pos < index_offset {
        let (chunk, next_pos) = read_chunk(data, pos)?;
        match chunk.chunk_type {
            ChunkType::Keyframe => {
                keyframe_count += 1;
                video_payload_bytes += chunk.payload.len();
            }
            ChunkType::Delta => {
                delta_frame_count += 1;
                video_payload_bytes += chunk.payload.len();
            }
            ChunkType::Audio => {
                audio_chunk_count += 1;
                audio_payload_bytes += chunk.payload.len();
            }
        }
        pos = next_pos;
    }

    let raw_video_bytes =
        header.width as u64 * header.height as u64 * 4 * header.frame_count as u64;

    Ok(StickerInfo {
        header,
        total_bytes: data.len(),
        keyframe_count,
        delta_frame_count,
        audio_chunk_count,
        video_payload_bytes,
        audio_payload_bytes,
        raw_video_bytes,
    })
}

/// Decodifica un archivo `.sllo` directamente desde disco en **streaming** (1 frame en RAM),
/// invocando `on_frame(frame_idx, rgba, &header, is_keyframe)` por cada fotograma.
/// Si el callback devuelve `Ok(false)`, la reproducción se detiene limpiamente.
pub fn decode_sticker_streaming<F>(path: &Path, mut on_frame: F) -> Result<SelloHeader, String>
where
    F: FnMut(u32, &[u8], &SelloHeader, bool) -> Result<bool, String>,
{
    let file = File::open(path)
        .map_err(|e| format!("No se pudo abrir {}: {e}", path.display()))?;
    let mut reader = BufReader::new(file);

    let mut hdr_buf = [0u8; HEADER_SIZE];
    reader
        .read_exact(&mut hdr_buf)
        .map_err(|e| format!("Error leyendo cabecera Sello: {e}"))?;
    let header = SelloHeader::from_bytes(&hdr_buf)?;

    let width = header.width as usize;
    let height = header.height as usize;
    let index_offset = header.index_offset;
    let mut pos = HEADER_SIZE as u64;
    let mut frame_idx = 0u32;
    let mut prev_frame: Option<Vec<u8>> = None;
    let mut ch_hdr = [0u8; CHUNK_HEADER_SIZE];

    while pos < index_offset {
        reader
            .read_exact(&mut ch_hdr)
            .map_err(|e| format!("Chunk truncado en streaming: {e}"))?;
        let chunk_type = ChunkType::from_u8(ch_hdr[0])?;
        let payload_len =
            u32::from_le_bytes([ch_hdr[6], ch_hdr[7], ch_hdr[8], ch_hdr[9]]) as usize;
        let stored_crc = u32::from_le_bytes([ch_hdr[10], ch_hdr[11], ch_hdr[12], ch_hdr[13]]);

        let mut payload = vec![0u8; payload_len];
        reader
            .read_exact(&mut payload)
            .map_err(|e| format!("Payload de chunk truncado: {e}"))?;

        let mut hasher = Hasher::new();
        hasher.update(&payload);
        if hasher.finalize() != stored_crc {
            return Err(format!("CRC32 inválido en offset {pos}"));
        }

        pos += CHUNK_HEADER_SIZE as u64 + payload_len as u64;

        match chunk_type {
            ChunkType::Keyframe => {
                let frame = decode_keyframe(&payload, width, height, header.epsilon)?;
                let keep_going = on_frame(frame_idx, &frame, &header, true)?;
                prev_frame = Some(frame);
                frame_idx += 1;
                if !keep_going {
                    return Ok(header);
                }
            }
            ChunkType::Delta => {
                let prev = prev_frame
                    .as_ref()
                    .ok_or_else(|| "Delta frame encontrado antes de un keyframe".to_string())?;
                let frame = decode_delta_frame(&payload, prev, width, height, header.epsilon)?;
                let keep_going = on_frame(frame_idx, &frame, &header, false)?;
                prev_frame = Some(frame);
                frame_idx += 1;
                if !keep_going {
                    return Ok(header);
                }
            }
            ChunkType::Audio => {
                // El visor ANSI omite audio en streaming para mantener latencia mínima.
            }
        }
    }

    Ok(header)
}
