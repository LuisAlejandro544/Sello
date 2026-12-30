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
//!   - Submodo `1`: bloques `8×8` dispersos con residuos `RGBA` empaquetados (compatible v1).
//!   - Submodo `2`: bloques `8×8` compactos (2 bits + delta MV) + residuo temporal en `YCoCg-R`
//!     con predicción espacial adaptativa por fila (`epsilon == 0`, exacto bit a bit).
//!   - Submodo `3`: bloques `8×8` compactos + residuo temporal `RGBA` directo con predicción
//!     espacial de lazo cerrado (`epsilon > 0`, cota estricta `|x - x̂| <= epsilon`).
//!   - Si un P-frame resulta significativamente más grande que un I-frame, emite I-frame.
//! - **Audio:** chunks independientes de `2048` frames codificados bajo demanda en streaming
//!   usando lifting `Mid/Side` + predictor lineal entero (`0..=3`) + compresión híbrida.

use std::collections::HashMap;
use std::io::{Cursor, Seek, SeekFrom, Write};

use crate::container::header::{HEADER_SIZE, SelloHeader};
use crate::container::index::{IndexEntry, serialize_index};
use crate::container::io::{CHUNK_HEADER_SIZE, Chunk, ChunkType, write_chunk};
use crate::container::{
    FLAG_CLEAN_ALPHA, FLAG_HAS_AUDIO, FLAG_LOOP, FLAG_LOSSY, FLAG_LOSSY_AUDIO, FLAG_NEAR_LOSSLESS,
    MAX_DURATION_SECS, MAX_FPS, MAX_FRAMES, MAX_HEIGHT, MAX_WIDTH, ResolutionPreset,
};
use crate::entropy::{compress_bytes, compress_extra_bits, compress_i16_plane, compress_i32_audio, rans};
use crate::math::audio_lpc::{
    audio_quant_step, encode_audio_channel, encode_audio_channel_lossy, stereo_to_mid_side,
};
use crate::math::color::{
    clean_transparent_rgb, rgb_to_ycocg_r, rgba_to_direct_planes, rgba_to_ycocg_planes,
};
use crate::math::lossy::{
    AC_NUM_CTX, ChromaMode, encode_ac_rle_eob_ctx, encode_lossy_dct_v3, pack_alpha_1bit,
    pad_transparent_rgb,
};
use crate::math::lossy_intra::{
    AC_V4_NUM_CTX, encode_ac_plane_v4_ctx, encode_lossy_intra_v4,
};
use crate::math::motion::{
    BLOCK_SIZE, BlockMode, build_motion_prediction_into, find_best_block_mode_with_hint,
    serialize_block_modes, serialize_block_modes_compact,
};
use crate::math::predict::{dequantize_residual, encode_plane_adaptive, quantize_residual};

use super::{AudioTrack, EncodeOptions, ImageEncodeOptions, StickerInput};

const AUDIO_CHUNK_FRAMES: usize = 2048;

/// Limita los FPS solicitados a la tasa real del video de origen para no duplicar fotogramas.
///
/// Usa aritmética 100 % entera. Si un video es de `30 fps` (o `29.97 fps`) y se piden `60 fps`,
/// devuelve `(30, 1, true)` evitando duplicar el tamaño sin aportar fluidez real.
pub fn clamp_target_fps(src_fps_num: u32, src_fps_den: u32, requested_fps: u32) -> (u32, u32, bool) {
    let req = requested_fps.clamp(1, MAX_FPS);
    if src_fps_num == 0 || src_fps_den == 0 {
        return (req, 1, false);
    }
    if (src_fps_num as u64) <= (req as u64) * (src_fps_den as u64) {
        let eff = ((src_fps_num as u64 + (src_fps_den as u64 / 2)) / src_fps_den as u64)
            .clamp(1, MAX_FPS as u64) as u32;
        return (eff, 1, eff < req);
    }
    (req, 1, false)
}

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

/// Codifica un keyframe con el modo lossy propio (`submodo 6`: `YCoCg-R + DCT 8×8 v3`).
///
/// Mejoras respecto a `submodo 5`:
/// - Cuantización `Co`/`Cg` corregida al doble rango dinámico real de `YCoCg-R`.
/// - `rANS` multicontexto (4 bandas de frecuencia zigzag) para tokens AC con fallback a orden 0.
/// - Alpha inteligente: `0 = opaco`, `1 = 8-bit lossless`, `2 = binario 1-bit` comprimido.
/// - Relleno de bordes transparentes (*edge padding*) antes de la DCT `8×8`.
/// - `compress_extra_bits` ligero (sin malgastar CPU en `LZ-Sello` sobre bits aleatorios).
fn encode_keyframe_lossy(rgba: &[u8], width: usize, height: usize, quality: u8) -> Result<Vec<u8>, String> {
    let q = quality.clamp(1, 100);
    let chroma = ChromaMode::for_quality(q);

    let mut has_transparent = false;
    let mut has_semitransparent = false;
    for px in rgba.chunks_exact(4) {
        if px[3] == 0 {
            has_transparent = true;
        } else if px[3] < 255 {
            has_semitransparent = true;
            break;
        }
    }
    let alpha_mode = if has_semitransparent {
        1u8 // 8-bit lossless
    } else if has_transparent {
        2u8 // binario 1-bit exacto
    } else {
        0u8 // completamente opaco
    };

    let mut payload = Vec::with_capacity(rgba.len() / 10 + 64);
    payload.push(6u8); // submodo 6 = lossy propio YCoCg-R + DCT 8x8 v3
    payload.push(q);
    payload.push(alpha_mode);
    payload.push(chroma as u8);

    match alpha_mode {
        1 => {
            let a_plane: Vec<i16> = rgba.chunks_exact(4).map(|px| px[3] as i16).collect();
            let (filters, residuals, _) =
                encode_plane_adaptive(&a_plane, width, height, 0, 0, 255);
            let comp_filters = compress_bytes(&filters);
            let comp_res = compress_i16_plane(&residuals);
            write_len_prefixed(&mut payload, &comp_filters);
            write_len_prefixed(&mut payload, &comp_res);
        }
        2 => {
            let packed = pack_alpha_1bit(rgba);
            let comp_alpha = compress_bytes(&packed);
            write_len_prefixed(&mut payload, &comp_alpha);
        }
        _ => {}
    }

    // Si hay píxeles totalmente transparentes, propaga el color del borde para evitar halos DCT.
    let padded_buf;
    let dct_rgba: &[u8] = if has_transparent {
        padded_buf = pad_transparent_rgb(rgba, width, height);
        &padded_buf
    } else {
        rgba
    };

    let lossy = encode_lossy_dct_v3(dct_rgba, width, height, q, chroma);
    for plane in [&lossy.y, &lossy.co, &lossy.cg] {
        let comp_dc = compress_i16_plane(&plane.dc_deltas);
        let ac_rle = encode_ac_rle_eob_ctx(&plane.ac_blocks, plane.num_blocks)?;

        // Elige el más pequeño entre compresión clásica (tag 0) y rANS multicontexto (tag 1).
        let base_tokens = compress_bytes(&ac_rle.tokens);
        let ctx_tokens = rans::encode_ctx(&ac_rle.tokens, &ac_rle.contexts, AC_NUM_CTX)?;
        let comp_tokens = if ctx_tokens.len() < base_tokens.len() {
            let mut v = Vec::with_capacity(1 + ctx_tokens.len());
            v.push(1u8);
            v.extend_from_slice(&ctx_tokens);
            v
        } else {
            let mut v = Vec::with_capacity(1 + base_tokens.len());
            v.push(0u8);
            v.extend_from_slice(&base_tokens);
            v
        };

        let comp_bits = compress_extra_bits(&ac_rle.extra_bits);
        write_len_prefixed(&mut payload, &comp_dc);
        write_len_prefixed(&mut payload, &comp_tokens);
        write_len_prefixed(&mut payload, &comp_bits);
    }
    Ok(payload)
}

/// Codifica una secuencia de bytes eligiendo entre `Raw` y `rANS` orden 0 (sin `LZ-Sello`).
fn compress_bytes_fast(input: &[u8]) -> Vec<u8> {
    if input.len() >= 16 {
        let r = rans::encode(input);
        if r.len() < input.len() {
            let mut v = Vec::with_capacity(1 + r.len());
            v.push(1u8);
            v.extend_from_slice(&r);
            return v;
        }
    }
    let mut v = Vec::with_capacity(1 + input.len());
    v.push(0u8);
    v.extend_from_slice(input);
    v
}

/// Empaqueta `split_flags` (`0`/`1`) a 1 bit por macrobloque (LSB-first).
fn pack_split_flags_1bit(flags: &[u8]) -> Vec<u8> {
    let mut packed = vec![0u8; flags.len().div_ceil(8)];
    for (i, &f) in flags.iter().enumerate() {
        if f != 0 {
            packed[i >> 3] |= 1u8 << (i & 7);
        }
    }
    packed
}

/// Codifica un keyframe con el modo lossy propio **`submodo 7`**
/// (`YCoCg-R + Intra 8×8/4×4 + DCT v4 + Trellis RDO + rANS 12 ctx + Deblocking q<=65`).
fn encode_keyframe_lossy_v4(
    rgba: &[u8],
    width: usize,
    height: usize,
    quality: u8,
) -> Result<Vec<u8>, String> {
    let q = quality.clamp(1, 100);
    let chroma = ChromaMode::for_quality(q);

    let mut has_transparent = false;
    let mut has_semitransparent = false;
    for px in rgba.chunks_exact(4) {
        if px[3] == 0 {
            has_transparent = true;
        } else if px[3] < 255 {
            has_semitransparent = true;
            break;
        }
    }
    let alpha_mode = if has_semitransparent {
        1u8 // 8-bit lossless
    } else if has_transparent {
        2u8 // binario 1-bit exacto
    } else {
        0u8 // completamente opaco
    };

    let mut payload = Vec::with_capacity(rgba.len() / 12 + 64);
    payload.push(7u8); // submodo 7 = YCoCg-R + Intra 8x8/4x4 + DCT v4
    payload.push(q);
    payload.push(alpha_mode);
    payload.push(chroma as u8);

    match alpha_mode {
        1 => {
            let a_plane: Vec<i16> = rgba.chunks_exact(4).map(|px| px[3] as i16).collect();
            let (filters, residuals, _) =
                encode_plane_adaptive(&a_plane, width, height, 0, 0, 255);
            let comp_filters = compress_bytes(&filters);
            let comp_res = compress_i16_plane(&residuals);
            write_len_prefixed(&mut payload, &comp_filters);
            write_len_prefixed(&mut payload, &comp_res);
        }
        2 => {
            let packed = pack_alpha_1bit(rgba);
            let comp_alpha = compress_bytes(&packed);
            write_len_prefixed(&mut payload, &comp_alpha);
        }
        _ => {}
    }

    let padded_buf;
    let dct_rgba: &[u8] = if has_transparent {
        padded_buf = pad_transparent_rgb(rgba, width, height);
        &padded_buf
    } else {
        rgba
    };

    let intra = encode_lossy_intra_v4(dct_rgba, width, height, q, chroma);
    for plane in [&intra.y, &intra.co, &intra.cg] {
        // 1. split_flags (`tag 0` = todos 8x8 sin payload; `tag 1` = bitmap 1-bit comprimido).
        if plane.split_flags.iter().any(|&s| s != 0) {
            payload.push(1u8);
            let packed = pack_split_flags_1bit(&plane.split_flags);
            let comp_sp = compress_bytes_fast(&packed);
            write_len_prefixed(&mut payload, &comp_sp);
        } else {
            payload.push(0u8);
        }

        // 2. Modos intra relativos a MPM (`0..=5`).
        let comp_modes = compress_bytes_fast(&plane.mode_syms);
        write_len_prefixed(&mut payload, &comp_modes);

        // 3. Coeficientes DC residuales (ya predichos espacialmente).
        let comp_dc = compress_i16_plane(&plane.dc_vals);
        write_len_prefixed(&mut payload, &comp_dc);

        // 4. Tokens AC: elige el menor entre `tag 0` (Raw/rANS o0) y `tag 1` (rANS 12 contextos).
        let ac_enc = encode_ac_plane_v4_ctx(&plane.ac_8x8, &plane.ac_4x4, &plane.split_flags)?;
        let base_tok = compress_bytes_fast(&ac_enc.tokens);
        let ctx_tok = rans::encode_ctx(&ac_enc.tokens, &ac_enc.contexts, AC_V4_NUM_CTX)?;
        let comp_tok = if ctx_tok.len() < base_tok.len() {
            let mut v = Vec::with_capacity(1 + ctx_tok.len());
            v.push(1u8);
            v.extend_from_slice(&ctx_tok);
            v
        } else {
            let mut v = Vec::with_capacity(1 + base_tok.len());
            v.push(0u8);
            v.extend_from_slice(&base_tok);
            v
        };
        write_len_prefixed(&mut payload, &comp_tok);

        // 5. Extra bits (signo y magnitud) con compresor ligero.
        let comp_bits = compress_extra_bits(&ac_enc.extra_bits);
        write_len_prefixed(&mut payload, &comp_bits);
    }

    Ok(payload)
}

/// Codifica el candidato disperso `submode 1` (compatible v1) cuando hay pocos bloques `DeltaMv`.
fn encode_delta_sparse_legacy(
    cur: &[u8],
    pred: &[u8],
    modes: &[BlockMode],
    width: usize,
    height: usize,
    epsilon: u8,
    recon_out: &mut Vec<u8>,
) -> Vec<u8> {
    let blocks_x = width.div_ceil(BLOCK_SIZE);
    let blocks_y = height.div_ceil(BLOCK_SIZE);
    recon_out.clear();
    recon_out.extend_from_slice(pred);
    let mut res_planes: [Vec<i16>; 4] = [Vec::new(), Vec::new(), Vec::new(), Vec::new()];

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
                        recon_out[idx + c] = r as u8;
                        res_planes[c].push(q);
                    }
                }
            }
        }
    }

    let raw_modes = serialize_block_modes(modes);
    let comp_modes = compress_bytes(&raw_modes);

    let mut payload = Vec::with_capacity(1 + 4 + comp_modes.len() + res_planes[0].len());
    payload.push(1u8); // submodo 1 = Delta disperso v1
    write_len_prefixed(&mut payload, &comp_modes);
    for plane in &res_planes {
        let comp_res = compress_i16_plane(plane);
        write_len_prefixed(&mut payload, &comp_res);
    }
    payload
}

/// Codifica un P-frame inteligente reutilizando `pred_buf` y `recon_buf`.
///
/// Devuelve `(payload, recon_actualizado)`: si `recon_actualizado == false`, el fotograma
/// resultó idéntico al anterior (`submode 0`) y `prev` sigue siendo válido sin copiar bytes.
fn encode_delta_frame(
    cur: &[u8],
    prev: &[u8],
    width: usize,
    height: usize,
    epsilon: u8,
    pred_buf: &mut Vec<u8>,
    recon_buf: &mut Vec<u8>,
) -> Result<(Vec<u8>, bool), String> {
    // Atajo rápido: si los bytes son idénticos, evita recorrer píxel por píxel (clave en 30/60 fps).
    if cur == prev {
        return Ok((vec![0u8], false));
    }
    if epsilon > 0 {
        let within_eps = cur
            .iter()
            .zip(prev.iter())
            .all(|(&a, &b)| a.abs_diff(b) <= epsilon);
        if within_eps {
            return Ok((vec![0u8], false));
        }
    }

    let blocks_x = width.div_ceil(BLOCK_SIZE);
    let blocks_y = height.div_ceil(BLOCK_SIZE);
    let mut modes = Vec::with_capacity(blocks_x * blocks_y);
    let mut delta_pixels = 0usize;

    for by_idx in 0..blocks_y {
        let by = by_idx * BLOCK_SIZE;
        let bh = BLOCK_SIZE.min(height - by);
        for bx_idx in 0..blocks_x {
            let bx = bx_idx * BLOCK_SIZE;
            let bw = BLOCK_SIZE.min(width - bx);
            // Semilla de movimiento tomada del bloque izquierdo (o superior en borde izquierdo).
            let hint = if bx_idx > 0 {
                match modes[by_idx * blocks_x + bx_idx - 1] {
                    BlockMode::CopyMv { dx, dy } | BlockMode::DeltaMv { dx, dy } => {
                        (dx as i32, dy as i32)
                    }
                    BlockMode::Skip => (0, 0),
                }
            } else if by_idx > 0 {
                match modes[(by_idx - 1) * blocks_x + bx_idx] {
                    BlockMode::CopyMv { dx, dy } | BlockMode::DeltaMv { dx, dy } => {
                        (dx as i32, dy as i32)
                    }
                    BlockMode::Skip => (0, 0),
                }
            } else {
                (0, 0)
            };

            let mode =
                find_best_block_mode_with_hint(cur, prev, width, height, bx, by, epsilon, hint);
            if matches!(mode, BlockMode::DeltaMv { .. }) {
                delta_pixels += bw * bh;
            }
            modes.push(mode);
        }
    }

    build_motion_prediction_into(prev, width, height, &modes, pred_buf)?;

    let raw_compact = serialize_block_modes_compact(&modes);
    let comp_compact = compress_bytes(&raw_compact);

    // Si todos los bloques son `Skip` o `CopyMv`, omitimos por completo los 4 planos residuales.
    if delta_pixels == 0 {
        let mut payload = Vec::with_capacity(2 + 4 + comp_compact.len());
        payload.push(if epsilon == 0 { 2u8 } else { 3u8 });
        payload.push(0u8); // has_res = 0
        write_len_prefixed(&mut payload, &comp_compact);
        recon_buf.clear();
        recon_buf.extend_from_slice(pred_buf);
        return Ok((payload, true));
    }

    let pixel_count = width * height;
    let mut smart_payload = Vec::with_capacity(pixel_count);
    smart_payload.push(if epsilon == 0 { 2u8 } else { 3u8 });
    smart_payload.push(1u8); // has_res = 1
    write_len_prefixed(&mut smart_payload, &comp_compact);

    if epsilon == 0 {
        // Submodo 2: residuo temporal en `YCoCg-R` + predicción espacial adaptativa por fila.
        let mut dy_p = Vec::with_capacity(pixel_count);
        let mut dco_p = Vec::with_capacity(pixel_count);
        let mut dcg_p = Vec::with_capacity(pixel_count);
        let mut da_p = Vec::with_capacity(pixel_count);

        for i in 0..pixel_count {
            let off = i * 4;
            let (cy, cco, ccg) = rgb_to_ycocg_r(cur[off], cur[off + 1], cur[off + 2]);
            let (py, pco, pcg) = rgb_to_ycocg_r(pred_buf[off], pred_buf[off + 1], pred_buf[off + 2]);
            dy_p.push(cy - py);
            dco_p.push(cco - pco);
            dcg_p.push(ccg - pcg);
            da_p.push(cur[off + 3] as i16 - pred_buf[off + 3] as i16);
        }

        let planes = [
            (dy_p, -255i16, 255i16),
            (dco_p, -510i16, 510i16),
            (dcg_p, -510i16, 510i16),
            (da_p, -255i16, 255i16),
        ];

        for (plane, min_v, max_v) in &planes {
            let (filters, residuals, _) =
                encode_plane_adaptive(plane, width, height, 0, *min_v, *max_v);
            let comp_filters = compress_bytes(&filters);
            let comp_res = compress_i16_plane(&residuals);
            write_len_prefixed(&mut smart_payload, &comp_filters);
            write_len_prefixed(&mut smart_payload, &comp_res);
        }

        recon_buf.clear();
        recon_buf.extend_from_slice(cur);
    } else {
        // Submodo 3: residuo temporal `RGBA` directo + predicción espacial de lazo cerrado.
        let mut d_planes: [Vec<i16>; 4] = [
            Vec::with_capacity(pixel_count),
            Vec::with_capacity(pixel_count),
            Vec::with_capacity(pixel_count),
            Vec::with_capacity(pixel_count),
        ];
        for i in 0..pixel_count {
            let off = i * 4;
            for c in 0..4 {
                d_planes[c].push(cur[off + c] as i16 - pred_buf[off + c] as i16);
            }
        }

        let mut rec_deltas: [Vec<i16>; 4] = [Vec::new(), Vec::new(), Vec::new(), Vec::new()];
        for c in 0..4 {
            let (filters, residuals, rec_d) =
                encode_plane_adaptive(&d_planes[c], width, height, epsilon, -255, 255);
            let comp_filters = compress_bytes(&filters);
            let comp_res = compress_i16_plane(&residuals);
            write_len_prefixed(&mut smart_payload, &comp_filters);
            write_len_prefixed(&mut smart_payload, &comp_res);
            rec_deltas[c] = rec_d;
        }

        recon_buf.resize(pixel_count * 4, 0);
        for i in 0..pixel_count {
            let off = i * 4;
            for c in 0..4 {
                let p = pred_buf[off + c] as i16;
                recon_buf[off + c] = (p + rec_deltas[c][i]).clamp(0, 255) as u8;
            }
        }
    }

    // Si pocos bloques cambiaron, prueba también el submodo disperso 1 y conserva el menor.
    if delta_pixels <= pixel_count / 3 {
        let mut sparse_recon = Vec::new();
        let sparse_payload =
            encode_delta_sparse_legacy(cur, pred_buf, &modes, width, height, epsilon, &mut sparse_recon);
        if sparse_payload.len() < smart_payload.len() {
            *recon_buf = sparse_recon;
            return Ok((sparse_payload, true));
        }
    }

    Ok((smart_payload, true))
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

/// Codifica un chunk de audio PCM16 permitiendo cuantización LPC propia en lazo cerrado.
///
/// Cuando `audio_quality` es `None` o `100`, emite exactamente el formato lossless v1.
fn encode_audio_chunk_with_quality(
    channels: u8,
    interleaved: &[i16],
    audio_quality: Option<u8>,
) -> Vec<u8> {
    let Some(q) = audio_quality else {
        return encode_audio_chunk(channels, interleaved);
    };
    if q >= 100 {
        return encode_audio_chunk(channels, interleaved);
    }
    let step_main = audio_quant_step(q, false).clamp(1, u16::MAX as i32);
    if step_main <= 1 {
        return encode_audio_chunk(channels, interleaved);
    }

    let frames = interleaved.len() / channels as usize;
    let mut payload = Vec::with_capacity(interleaved.len() + 32);
    payload.extend_from_slice(&(frames as u32).to_le_bytes());

    if channels == 1 {
        let ch0: Vec<i32> = interleaved.iter().map(|&s| s as i32).collect();
        let (order, res) = encode_audio_channel_lossy(&ch0, step_main);
        let comp = compress_i32_audio(&res);
        payload.push(0x80 | order);
        payload.extend_from_slice(&(step_main as u16).to_le_bytes());
        write_len_prefixed(&mut payload, &comp);
    } else {
        let step_side = audio_quant_step(q, true).clamp(1, u16::MAX as i32);
        let mut mid = Vec::with_capacity(frames);
        let mut side = Vec::with_capacity(frames);
        for pair in interleaved.chunks_exact(2) {
            let (m, s) = stereo_to_mid_side(pair[0], pair[1]);
            mid.push(m);
            side.push(s);
        }
        let (ord_m, res_m) = encode_audio_channel_lossy(&mid, step_main);
        let (ord_s, res_s) = encode_audio_channel_lossy(&side, step_side);
        let comp_m = compress_i32_audio(&res_m);
        let comp_s = compress_i32_audio(&res_s);

        payload.push(0x80 | ord_m);
        payload.extend_from_slice(&(step_main as u16).to_le_bytes());
        write_len_prefixed(&mut payload, &comp_m);
        payload.push(0x80 | ord_s);
        payload.extend_from_slice(&(step_side as u16).to_le_bytes());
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

/// Codificador **streaming** de baja RAM con doble buffer para el formato `.sllo`.
///
/// Reutiliza sus buffers internos (`prev_recon`, `pred_buf`, `recon_buf`) y codifica cada
/// chunk de audio bajo demanda, evitando copias y asignaciones repetitivas por fotograma.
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
    has_prev: bool,
    prev_recon: Vec<u8>,
    work_frame: Vec<u8>,
    pred_buf: Vec<u8>,
    recon_buf: Vec<u8>,
    chunk_buf: Vec<u8>,
    audio: Option<AudioTrack>,
    next_audio_frame: usize,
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
            has_prev: false,
            prev_recon: Vec::with_capacity(expected_len),
            work_frame: Vec::with_capacity(if options.clean_alpha { expected_len } else { 0 }),
            pred_buf: Vec::with_capacity(expected_len),
            recon_buf: Vec::with_capacity(expected_len),
            chunk_buf: Vec::with_capacity(CHUNK_HEADER_SIZE + expected_len / 2),
            audio,
            next_audio_frame: 0,
        })
    }

    fn write_chunk_streaming(&mut self, chunk: &Chunk) -> Result<u64, String> {
        let offset = self.current_offset;
        self.chunk_buf.clear();
        write_chunk(&mut self.chunk_buf, chunk);
        self.writer
            .write_all(&self.chunk_buf)
            .map_err(|e| format!("Error escribiendo chunk al archivo: {e}"))?;
        self.current_offset += self.chunk_buf.len() as u64;
        Ok(offset)
    }

    /// Codifica y escribe en streaming los chunks de audio cuya marca temporal `<= max_ts_ms`.
    fn flush_audio_until(&mut self, max_ts_ms: Option<u32>) -> Result<(), String> {
        loop {
            let next_chunk = {
                let Some(track) = self.audio.as_ref() else {
                    break;
                };
                let ch = track.channels as usize;
                let total_frames = track.samples.len() / ch;
                if self.next_audio_frame >= total_frames {
                    break;
                }
                let ts_ms = ((self.next_audio_frame as u128) * 1000
                    / (track.sample_rate as u128)) as u32;
                if let Some(limit) = max_ts_ms
                    && ts_ms > limit
                {
                    break;
                }
                let end_frame = (self.next_audio_frame + AUDIO_CHUNK_FRAMES).min(total_frames);
                let slice = &track.samples[self.next_audio_frame * ch..end_frame * ch];
                let payload = encode_audio_chunk(track.channels, slice);
                self.next_audio_frame = end_frame;
                Some((ts_ms, payload))
            };

            let Some((a_ts, a_payload)) = next_chunk else {
                break;
            };
            self.write_chunk_streaming(&Chunk {
                chunk_type: ChunkType::Audio,
                flags: 0,
                timestamp_ms: a_ts,
                payload: a_payload,
            })?;
            self.audio_chunk_count += 1;
        }
        Ok(())
    }

    /// Codifica y escribe **un único fotograma `RGBA8`** reutilizando buffers internos.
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

        // Intercala los chunks de audio bajo demanda conforme avanza el video.
        self.flush_audio_until(Some(ts_ms))?;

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
        let (chunk_type, payload, updated_recon) = if force_key || !self.has_prev {
            let (p, r) = encode_keyframe(frame_slice, width, height, self.epsilon);
            self.recon_buf = r;
            (ChunkType::Keyframe, p, true)
        } else {
            let (dp, updated) = encode_delta_frame(
                frame_slice,
                &self.prev_recon,
                width,
                height,
                self.epsilon,
                &mut self.pred_buf,
                &mut self.recon_buf,
            )?;
            // Solo prueba fallback a keyframe en cambios muy grandes y exige ahorro real (>= 1 KiB).
            let i_fallback_thresh = width * height;
            if updated && dp.len() > i_fallback_thresh {
                let (kp, kr) = encode_keyframe(frame_slice, width, height, self.epsilon);
                if kp.len() + 1024 < dp.len() {
                    self.recon_buf = kr;
                    (ChunkType::Keyframe, kp, true)
                } else {
                    (ChunkType::Delta, dp, true)
                }
            } else {
                (ChunkType::Delta, dp, updated)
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

        // Doble buffer: intercambia punteros en O(1) sin copiar el fotograma reconstruido.
        if updated_recon {
            std::mem::swap(&mut self.prev_recon, &mut self.recon_buf);
            self.has_prev = true;
        }
        self.frame_idx = next_count;
        Ok(self.current_offset)
    }

    /// Vuelca audio restante, escribe la tabla de índice y actualiza la cabecera en offset 0.
    pub fn finish(mut self) -> Result<StreamEncodeStats, String> {
        if self.frame_idx == 0 {
            return Err("No se recibió ningún fotograma para codificar".into());
        }

        self.flush_audio_until(None)?;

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

/// Codifica un sticker de imagen fija usando explícitamente **`submodo 6`** (`DCT 8×8 v3`)
/// cuando `options.lossy_quality` es `Some(q)` (útil para comparativas A/B frente a `submodo 7`).
pub fn encode_image_sticker_v3(
    rgba: &[u8],
    width: u16,
    height: u16,
    audio: Option<&AudioTrack>,
    options: &ImageEncodeOptions,
) -> Result<Vec<u8>, String> {
    encode_image_sticker_inner(rgba, width, height, audio, options, false)
}

/// Codifica un sticker de imagen fija (1 fotograma `RGBA8`) con audio opcional comprimido.
///
/// Usa el modo lossy propio **`submodo 7`** (`YCoCg-R + Intra 8×8/4×4 + DCT v4 + Trellis RDO
/// + rANS AC 12 ctx + Deblocking q<=65`) cuando `options.lossy_quality` es `Some(q)`, con
/// fallback automático a lossless exacto (`ε=0`) en `q >= 88` o cuando el resultado lossy es
/// grande respecto a la imagen.
pub fn encode_image_sticker(
    rgba: &[u8],
    width: u16,
    height: u16,
    audio: Option<&AudioTrack>,
    options: &ImageEncodeOptions,
) -> Result<Vec<u8>, String> {
    encode_image_sticker_inner(rgba, width, height, audio, options, true)
}

fn encode_image_sticker_inner(
    rgba: &[u8],
    width: u16,
    height: u16,
    audio: Option<&AudioTrack>,
    options: &ImageEncodeOptions,
    use_v4_intra: bool,
) -> Result<Vec<u8>, String> {
    if width == 0 || height == 0 || width > MAX_WIDTH || height > MAX_HEIGHT {
        return Err(format!(
            "Resolución {width}x{height} fuera de rango (1..={MAX_WIDTH}x1..={MAX_HEIGHT})"
        ));
    }
    let expected_len = width as usize * height as usize * 4;
    if rgba.len() != expected_len {
        return Err(format!(
            "Buffer RGBA inválido: {} bytes (esperados {expected_len})",
            rgba.len()
        ));
    }

    let (audio_channels, audio_sample_rate, fps_den) = match audio {
        Some(a) if a.channels == 1 || a.channels == 2 => {
            if a.sample_rate == 0 {
                return Err("La frecuencia de muestreo de audio debe ser mayor que 0".into());
            }
            if !a.samples.len().is_multiple_of(a.channels as usize) {
                return Err(
                    "La cantidad de muestras de audio no es múltiplo de los canales".into(),
                );
            }
            let total_audio_frames = a.samples.len() / a.channels as usize;
            let secs = total_audio_frames
                .div_ceil(a.sample_rate as usize)
                .clamp(1, MAX_DURATION_SECS as usize) as u32;
            (a.channels, a.sample_rate, secs)
        }
        Some(a) => return Err(format!("Canales de audio no soportados: {}", a.channels)),
        None => (0, 0, 1),
    };

    let use_lossy_audio =
        audio_channels > 0 && options.audio_quality.is_some_and(|q| q < 100);

    let mut flags = 0u16;
    if options.loop_playback {
        flags |= FLAG_LOOP;
    }
    if audio_channels > 0 {
        flags |= FLAG_HAS_AUDIO;
    }
    if options.clean_alpha {
        flags |= FLAG_CLEAN_ALPHA;
    }
    if use_lossy_audio {
        flags |= FLAG_LOSSY_AUDIO;
    }

    // En modo lossy `pad_transparent_rgb` ya reemplaza `A == 0`; evita copiar RGBA dos veces.
    let cleaned;
    let frame_slice: &[u8] = if options.clean_alpha && options.lossy_quality.is_none() {
        let mut buf = rgba.to_vec();
        clean_transparent_rgb(&mut buf);
        cleaned = buf;
        &cleaned
    } else {
        rgba
    };

    let pixel_count = width as usize * height as usize;
    let (key_payload, used_lossy) = match options.lossy_quality {
        Some(q) => {
            let lossy_payload = if use_v4_intra {
                encode_keyframe_lossy_v4(frame_slice, width as usize, height as usize, q)?
            } else {
                encode_keyframe_lossy(frame_slice, width as usize, height as usize, q)?
            };
            // Solo ejecuta el codificador lossless completo cuando tiene sentido real
            // (calidad muy alta o archivo lossy grande), evitando doble CPU en fotos q<=85.
            if q >= 88 || lossy_payload.len() >= pixel_count / 2 {
                let lossless_input = if options.clean_alpha {
                    let mut buf = rgba.to_vec();
                    clean_transparent_rgb(&mut buf);
                    buf
                } else {
                    rgba.to_vec()
                };
                let lossless_payload =
                    encode_keyframe(&lossless_input, width as usize, height as usize, 0).0;
                if lossless_payload.len() <= lossy_payload.len() {
                    (lossless_payload, false)
                } else {
                    (lossy_payload, true)
                }
            } else {
                (lossy_payload, true)
            }
        }
        None => (
            encode_keyframe(frame_slice, width as usize, height as usize, 0).0,
            false,
        ),
    };
    if used_lossy {
        flags |= FLAG_LOSSY;
    }

    let mut out = Vec::with_capacity(HEADER_SIZE + key_payload.len() + 64);
    out.extend_from_slice(&[0u8; HEADER_SIZE]);

    let key_offset = out.len() as u64;
    write_chunk(
        &mut out,
        &Chunk {
            chunk_type: ChunkType::Keyframe,
            flags: 0,
            timestamp_ms: 0,
            payload: key_payload,
        },
    );

    if let Some(track) = audio {
        let ch = track.channels as usize;
        let total_frames = track.samples.len() / ch;
        let mut pos = 0usize;
        while pos < total_frames {
            let end = (pos + AUDIO_CHUNK_FRAMES).min(total_frames);
            let ts_ms = ((pos as u128) * 1000 / (track.sample_rate as u128)) as u32;
            let payload = encode_audio_chunk_with_quality(
                track.channels,
                &track.samples[pos * ch..end * ch],
                options.audio_quality,
            );
            write_chunk(
                &mut out,
                &Chunk {
                    chunk_type: ChunkType::Audio,
                    flags: 0,
                    timestamp_ms: ts_ms,
                    payload,
                },
            );
            pos = end;
        }
    }

    let index_offset = out.len() as u64;
    let index_bytes = serialize_index(&[IndexEntry {
        frame_index: 0,
        chunk_offset: key_offset,
        timestamp_ms: 0,
        is_keyframe: true,
    }]);
    out.extend_from_slice(&index_bytes);

    let header = SelloHeader {
        width,
        height,
        fps_num: 1,
        fps_den,
        frame_count: 1,
        gop_size: 1,
        flags,
        epsilon: 0,
        preset: ResolutionPreset::from_dims(width, height),
        audio_channels,
        audio_sample_rate,
        index_offset,
    };
    header.validate()?;
    out[0..HEADER_SIZE].copy_from_slice(&header.to_bytes());
    Ok(out)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::codec::decode_sticker;
    use crate::synthetic::{SyntheticScene, generate_synthetic_sticker};

    #[test]
    fn clamp_target_fps_evita_duplicar_30_a_60() {
        assert_eq!(clamp_target_fps(30, 1, 60), (30, 1, true));
        assert_eq!(clamp_target_fps(2997, 100, 60), (30, 1, true));
        assert_eq!(clamp_target_fps(24000, 1001, 60), (24, 1, true));
        assert_eq!(clamp_target_fps(30000, 1001, 30), (30, 1, false));
        assert_eq!(clamp_target_fps(60, 1, 30), (30, 1, false));
        assert_eq!(clamp_target_fps(0, 0, 30), (30, 1, false));
    }

    #[test]
    fn pframes_inteligentes_lossless_y_near_lossless_exactos() {
        let input = generate_synthetic_sticker(SyntheticScene::Video, 64, 64, 8, 30, true);
        let opts_lossless = EncodeOptions {
            epsilon: 0,
            gop_size: 30,
            clean_alpha: false,
            loop_playback: true,
        };
        let enc_ll = encode_sticker(&input, &opts_lossless).unwrap();
        let dec_ll = decode_sticker(&enc_ll).unwrap();
        assert_eq!(dec_ll.frames, input.frames);
        assert_eq!(dec_ll.audio.unwrap().samples, input.audio.as_ref().unwrap().samples);

        let eps = 2u8;
        let opts_nl = EncodeOptions {
            epsilon: eps,
            gop_size: 30,
            clean_alpha: false,
            loop_playback: true,
        };
        let enc_nl = encode_sticker(&input, &opts_nl).unwrap();
        let dec_nl = decode_sticker(&enc_nl).unwrap();
        for (orig, rec) in input.frames.iter().zip(dec_nl.frames.iter()) {
            for (&a, &b) in orig.iter().zip(rec.iter()) {
                assert!(a.abs_diff(b) <= eps, "Error superó epsilon={eps}: {a} vs {b}");
            }
        }
    }

    #[test]
    fn sticker_imagen_lossy_con_audio_comprimido_roundtrip() {
        let w = 64u16;
        let h = 48u16;
        let mut rgba = Vec::with_capacity(w as usize * h as usize * 4);
        for y in 0..h {
            for x in 0..w {
                rgba.push((x * 3) as u8);
                rgba.push((y * 5) as u8);
                rgba.push(((x + y) * 2) as u8);
                rgba.push(if x < 10 { 0 } else { 255 });
            }
        }

        let samples: Vec<i16> = (0..4096)
            .map(|i| (((i * 31) % 8000) as i16) - 4000)
            .collect();
        let audio = AudioTrack {
            sample_rate: 16000,
            channels: 1,
            samples,
        };

        let opts = ImageEncodeOptions {
            lossy_quality: Some(65),
            audio_quality: Some(45),
            clean_alpha: true,
            loop_playback: true,
        };

        let encoded = encode_image_sticker(&rgba, w, h, Some(&audio), &opts).unwrap();
        let decoded = decode_sticker(&encoded).unwrap();
        assert_eq!(decoded.header.frame_count, 1);
        assert_ne!(decoded.header.flags & FLAG_LOSSY, 0);
        assert_ne!(decoded.header.flags & FLAG_LOSSY_AUDIO, 0);
        assert_eq!(decoded.frames[0].len(), rgba.len());
        assert_eq!(decoded.audio.unwrap().samples.len(), audio.samples.len());
        // Verifica que el canal alpha transparente se conserva exactamente.
        assert_eq!(decoded.frames[0][3], 0);
    }

    #[test]
    fn sticker_imagen_q100_evita_despilfarro_usando_lossless() {
        let w = 64u16;
        let h = 64u16;
        let mut rgba = Vec::with_capacity(w as usize * h as usize * 4);
        for y in 0..h {
            for x in 0..w {
                let c = if ((x / 8) + (y / 8)) % 2 == 0 { 220 } else { 30 };
                rgba.extend_from_slice(&[c, (x * 4) as u8, (y * 4) as u8, 255]);
            }
        }
        let ll_bytes = encode_image_sticker(
            &rgba,
            w,
            h,
            None,
            &ImageEncodeOptions {
                lossy_quality: None,
                audio_quality: None,
                clean_alpha: false,
                loop_playback: true,
            },
        )
        .unwrap();
        let q100_bytes = encode_image_sticker(
            &rgba,
            w,
            h,
            None,
            &ImageEncodeOptions {
                lossy_quality: Some(100),
                audio_quality: None,
                clean_alpha: false,
                loop_playback: true,
            },
        )
        .unwrap();
        assert!(
            q100_bytes.len() <= ll_bytes.len(),
            "q=100 ({} B) no debe superar a lossless ({} B)",
            q100_bytes.len(),
            ll_bytes.len()
        );
    }
}
