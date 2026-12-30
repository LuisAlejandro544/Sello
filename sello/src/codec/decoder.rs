//! Decodificador e inspector en streaming para archivos `.sllo`.
//!
//! Emplea únicamente aritmética entera y validación estricta de límites y CRC32 en
//! cabecera, chunks y tabla de índice, asegurando decodificación segura y rápida
//! incluso en dispositivos de gama baja de 32 y 64 bits.

use std::fs::File;
use std::io::{BufReader, Read, Seek, SeekFrom};
use std::path::Path;

use crate::container::header::{HEADER_SIZE, SelloHeader};
use crate::container::index::{IndexEntry, deserialize_index};
use crate::container::io::{CHUNK_HEADER_SIZE, ChunkType, read_chunk};
use crate::entropy::{decompress_bytes, decompress_i16_plane, decompress_i32_audio};
use crate::math::audio_lpc::{
    decode_audio_channel, decode_audio_channel_lossy, mid_side_to_stereo,
};
use crate::math::color::{
    direct_planes_to_rgba, rgb_to_ycocg_r, ycocg_planes_to_rgba, ycocg_r_to_rgb,
};
use crate::math::lossy::{
    ChromaMode, LOSSY_BLOCK, decode_ac_rle_eob, decode_ac_rle_eob_ctx_rans, decode_lossy_dct,
    decode_lossy_dct_v2, decode_lossy_dct_v3, decode_lossy_ycocg_420, lossy_plane_coeff_count,
    unpack_alpha_1bit,
};
use crate::math::lossy_intra::{
    IntraPlaneV4Encoded, decode_ac_plane_v4_ctx, decode_ac_plane_v4_plain, decode_lossy_intra_v4,
};
use crate::math::motion::{
    BLOCK_SIZE, BlockMode, build_motion_prediction_into, deserialize_block_modes,
    deserialize_block_modes_compact,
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
        // Submodo 3: Lossy propio YCoCg 4:2:0 + WHT 8x8 + alpha exacto opcional
        3 => {
            if payload.len() < 3 {
                return Err("Cabecera truncada en keyframe lossy (submodo 3)".into());
            }
            let quality = payload[1];
            let alpha_mode = payload[2];
            if quality == 0 || quality > 100 {
                return Err(format!("Calidad lossy inválida en submodo 3: {quality}"));
            }
            if alpha_mode > 1 {
                return Err(format!("Modo alpha inválido en submodo 3: {alpha_mode}"));
            }
            pos = 3;

            let alpha_plane = if alpha_mode == 1 {
                let comp_filters = read_len_prefixed(payload, &mut pos)?;
                let comp_res = read_len_prefixed(payload, &mut pos)?;
                let filters = decompress_bytes(comp_filters)?;
                let residuals = decompress_i16_plane(comp_res, pixel_count)?;
                Some(decode_plane_adaptive(
                    &filters, &residuals, width, height, 0, 0, 255,
                )?)
            } else {
                None
            };

            let y_expected = lossy_plane_coeff_count(width, height);
            let cw = width.div_ceil(2);
            let ch = height.div_ceil(2);
            let c_expected = lossy_plane_coeff_count(cw, ch);

            let comp_y = read_len_prefixed(payload, &mut pos)?;
            let comp_co = read_len_prefixed(payload, &mut pos)?;
            let comp_cg = read_len_prefixed(payload, &mut pos)?;

            let y_coeffs = decompress_i16_plane(comp_y, y_expected)?;
            let co_coeffs = decompress_i16_plane(comp_co, c_expected)?;
            let cg_coeffs = decompress_i16_plane(comp_cg, c_expected)?;

            decode_lossy_ycocg_420(
                &y_coeffs,
                &co_coeffs,
                &cg_coeffs,
                alpha_plane.as_deref(),
                width,
                height,
                quality,
            )
        }
        // Submodo 4: Lossy propio YCoCg + DCT 8x8 perceptual (4:2:0 o 4:4:4) con DC/AC separados
        4 => {
            if payload.len() < 4 {
                return Err("Cabecera truncada en keyframe lossy DCT (submodo 4)".into());
            }
            let quality = payload[1];
            let alpha_mode = payload[2];
            let chroma = ChromaMode::from_u8(payload[3])?;
            if quality == 0 || quality > 100 {
                return Err(format!("Calidad lossy inválida en submodo 4: {quality}"));
            }
            if alpha_mode > 1 {
                return Err(format!("Modo alpha inválido en submodo 4: {alpha_mode}"));
            }
            pos = 4;

            let alpha_plane = if alpha_mode == 1 {
                let comp_filters = read_len_prefixed(payload, &mut pos)?;
                let comp_res = read_len_prefixed(payload, &mut pos)?;
                let filters = decompress_bytes(comp_filters)?;
                let residuals = decompress_i16_plane(comp_res, pixel_count)?;
                Some(decode_plane_adaptive(
                    &filters, &residuals, width, height, 0, 0, 255,
                )?)
            } else {
                None
            };

            let y_blocks = width.div_ceil(LOSSY_BLOCK) * height.div_ceil(LOSSY_BLOCK);
            let c_blocks = match chroma {
                ChromaMode::Sub420 => {
                    width.div_ceil(2).div_ceil(LOSSY_BLOCK)
                        * height.div_ceil(2).div_ceil(LOSSY_BLOCK)
                }
                ChromaMode::Full444 => y_blocks,
            };

            let mut planes = Vec::with_capacity(3);
            for num_blocks in [y_blocks, c_blocks, c_blocks] {
                let comp_dc = read_len_prefixed(payload, &mut pos)?;
                let comp_ac = read_len_prefixed(payload, &mut pos)?;
                let mut coeffs = decompress_i16_plane(comp_dc, num_blocks)?;
                let ac = decompress_i16_plane(comp_ac, num_blocks * 63)?;
                coeffs.extend_from_slice(&ac);
                planes.push(coeffs);
            }

            decode_lossy_dct(
                &planes[0],
                &planes[1],
                &planes[2],
                alpha_plane.as_deref(),
                width,
                height,
                quality,
                chroma,
            )
        }
        // Submodo 5: Lossy propio YCoCg-R + DCT 8x8 v2 (sin doble redondeo, DC 2D MED, AC EOB+RLE)
        5 => {
            if payload.len() < 4 {
                return Err("Cabecera truncada en keyframe lossy DCT v2 (submodo 5)".into());
            }
            let quality = payload[1];
            let alpha_mode = payload[2];
            let chroma = ChromaMode::from_u8(payload[3])?;
            if quality == 0 || quality > 100 {
                return Err(format!("Calidad lossy inválida en submodo 5: {quality}"));
            }
            if alpha_mode > 1 {
                return Err(format!("Modo alpha inválido en submodo 5: {alpha_mode}"));
            }
            pos = 4;

            let alpha_plane = if alpha_mode == 1 {
                let comp_filters = read_len_prefixed(payload, &mut pos)?;
                let comp_res = read_len_prefixed(payload, &mut pos)?;
                let filters = decompress_bytes(comp_filters)?;
                let residuals = decompress_i16_plane(comp_res, pixel_count)?;
                Some(decode_plane_adaptive(
                    &filters, &residuals, width, height, 0, 0, 255,
                )?)
            } else {
                None
            };

            let y_blocks = width.div_ceil(LOSSY_BLOCK) * height.div_ceil(LOSSY_BLOCK);
            let c_blocks = match chroma {
                ChromaMode::Sub420 => {
                    width.div_ceil(2).div_ceil(LOSSY_BLOCK)
                        * height.div_ceil(2).div_ceil(LOSSY_BLOCK)
                }
                ChromaMode::Full444 => y_blocks,
            };

            let mut dc_planes = Vec::with_capacity(3);
            let mut ac_planes = Vec::with_capacity(3);
            for num_blocks in [y_blocks, c_blocks, c_blocks] {
                let comp_dc = read_len_prefixed(payload, &mut pos)?;
                let comp_tokens = read_len_prefixed(payload, &mut pos)?;
                let comp_bits = read_len_prefixed(payload, &mut pos)?;
                let dc = decompress_i16_plane(comp_dc, num_blocks)?;
                let tokens = decompress_bytes(comp_tokens)?;
                let extra_bits = decompress_bytes(comp_bits)?;
                let ac = decode_ac_rle_eob(&tokens, &extra_bits, num_blocks)?;
                dc_planes.push(dc);
                ac_planes.push(ac);
            }

            decode_lossy_dct_v2(
                &dc_planes[0],
                &ac_planes[0],
                &dc_planes[1],
                &ac_planes[1],
                &dc_planes[2],
                &ac_planes[2],
                alpha_plane.as_deref(),
                width,
                height,
                quality,
                chroma,
            )
        }
        // Submodo 6: Lossy propio YCoCg-R + DCT 8x8 v3 (escala Co/Cg real, rANS ctx AC, alpha 1-bit)
        6 => {
            if payload.len() < 4 {
                return Err("Cabecera truncada en keyframe lossy DCT v3 (submodo 6)".into());
            }
            let quality = payload[1];
            let alpha_mode = payload[2];
            let chroma = ChromaMode::from_u8(payload[3])?;
            if quality == 0 || quality > 100 {
                return Err(format!("Calidad lossy inválida en submodo 6: {quality}"));
            }
            if alpha_mode > 2 {
                return Err(format!("Modo alpha inválido en submodo 6: {alpha_mode}"));
            }
            pos = 4;

            let alpha_plane = match alpha_mode {
                0 => None,
                1 => {
                    let comp_filters = read_len_prefixed(payload, &mut pos)?;
                    let comp_res = read_len_prefixed(payload, &mut pos)?;
                    let filters = decompress_bytes(comp_filters)?;
                    let residuals = decompress_i16_plane(comp_res, pixel_count)?;
                    Some(decode_plane_adaptive(
                        &filters, &residuals, width, height, 0, 0, 255,
                    )?)
                }
                2 => {
                    let comp_alpha = read_len_prefixed(payload, &mut pos)?;
                    let packed = decompress_bytes(comp_alpha)?;
                    Some(unpack_alpha_1bit(&packed, pixel_count)?)
                }
                _ => unreachable!(),
            };

            let y_blocks = width.div_ceil(LOSSY_BLOCK) * height.div_ceil(LOSSY_BLOCK);
            let c_blocks = match chroma {
                ChromaMode::Sub420 => {
                    width.div_ceil(2).div_ceil(LOSSY_BLOCK)
                        * height.div_ceil(2).div_ceil(LOSSY_BLOCK)
                }
                ChromaMode::Full444 => y_blocks,
            };

            let mut dc_planes = Vec::with_capacity(3);
            let mut ac_planes = Vec::with_capacity(3);
            for num_blocks in [y_blocks, c_blocks, c_blocks] {
                let comp_dc = read_len_prefixed(payload, &mut pos)?;
                let comp_tokens = read_len_prefixed(payload, &mut pos)?;
                let comp_bits = read_len_prefixed(payload, &mut pos)?;
                if comp_tokens.is_empty() {
                    return Err("Bloque de tokens AC vacío en submodo 6".into());
                }
                let dc = decompress_i16_plane(comp_dc, num_blocks)?;
                let extra_bits = decompress_bytes(comp_bits)?;
                let ac = match comp_tokens[0] {
                    0 => {
                        let tokens = decompress_bytes(&comp_tokens[1..])?;
                        decode_ac_rle_eob(&tokens, &extra_bits, num_blocks)?
                    }
                    1 => decode_ac_rle_eob_ctx_rans(&comp_tokens[1..], &extra_bits, num_blocks)?,
                    tag => {
                        return Err(format!(
                            "Modo de compresión de tokens AC desconocido en submodo 6: {tag}"
                        ));
                    }
                };
                dc_planes.push(dc);
                ac_planes.push(ac);
            }

            decode_lossy_dct_v3(
                &dc_planes[0],
                &ac_planes[0],
                &dc_planes[1],
                &ac_planes[1],
                &dc_planes[2],
                &ac_planes[2],
                alpha_plane.as_deref(),
                width,
                height,
                quality,
                chroma,
            )
        }
        // Submodo 7: YCoCg-R + Intra 8x8/4x4 + DCT v4 + rANS AC 12 ctx + Deblocking q<=65
        7 => {
            if payload.len() < 4 {
                return Err("Cabecera truncada en keyframe intra DCT v4 (submodo 7)".into());
            }
            let quality = payload[1];
            let alpha_mode = payload[2];
            let chroma = ChromaMode::from_u8(payload[3])?;
            if quality == 0 || quality > 100 {
                return Err(format!("Calidad lossy inválida en submodo 7: {quality}"));
            }
            if alpha_mode > 2 {
                return Err(format!("Modo alpha inválido en submodo 7: {alpha_mode}"));
            }
            pos = 4;

            let alpha_plane = match alpha_mode {
                0 => None,
                1 => {
                    let comp_filters = read_len_prefixed(payload, &mut pos)?;
                    let comp_res = read_len_prefixed(payload, &mut pos)?;
                    let filters = decompress_bytes(comp_filters)?;
                    let residuals = decompress_i16_plane(comp_res, pixel_count)?;
                    Some(decode_plane_adaptive(
                        &filters, &residuals, width, height, 0, 0, 255,
                    )?)
                }
                2 => {
                    let comp_alpha = read_len_prefixed(payload, &mut pos)?;
                    let packed = decompress_bytes(comp_alpha)?;
                    Some(unpack_alpha_1bit(&packed, pixel_count)?)
                }
                _ => unreachable!(),
            };

            let decompress_fast = |data: &[u8]| -> Result<Vec<u8>, String> {
                if data.is_empty() {
                    return Err("Bloque rápido vacío en submodo 7".into());
                }
                match data[0] {
                    0 => Ok(data[1..].to_vec()),
                    1 => crate::entropy::rans::decode(&data[1..]),
                    tag => Err(format!("Etiqueta rápida desconocida en submodo 7: {tag}")),
                }
            };

            let cw = match chroma {
                ChromaMode::Sub420 => width.div_ceil(2),
                ChromaMode::Full444 => width,
            };
            let ch = match chroma {
                ChromaMode::Sub420 => height.div_ceil(2),
                ChromaMode::Full444 => height,
            };

            let mut decoded_planes = Vec::with_capacity(3);
            for (pw, ph) in [(width, height), (cw, ch), (cw, ch)] {
                let mb_count = pw.div_ceil(LOSSY_BLOCK) * ph.div_ceil(LOSSY_BLOCK);
                if pos >= payload.len() {
                    return Err("split_tag truncado en submodo 7".into());
                }
                let split_tag = payload[pos];
                pos += 1;
                let split_flags = match split_tag {
                    0 => vec![0u8; mb_count],
                    1 => {
                        let comp_sp = read_len_prefixed(payload, &mut pos)?;
                        let packed = decompress_fast(comp_sp)?;
                        let expected_bytes = mb_count.div_ceil(8);
                        if packed.len() != expected_bytes {
                            return Err(format!(
                                "Bitmap split_flags inválido en submodo 7: {} (esperados {expected_bytes})",
                                packed.len()
                            ));
                        }
                        let mut sf = Vec::with_capacity(mb_count);
                        for i in 0..mb_count {
                            sf.push((packed[i >> 3] >> (i & 7)) & 1);
                        }
                        sf
                    }
                    t => return Err(format!("split_tag inválido en submodo 7: {t}")),
                };

                let total_blocks: usize = split_flags
                    .iter()
                    .map(|&s| if s == 0 { 1usize } else { 4usize })
                    .sum();

                let comp_modes = read_len_prefixed(payload, &mut pos)?;
                let mode_syms = decompress_fast(comp_modes)?;
                if mode_syms.len() != total_blocks {
                    return Err(format!(
                        "Cantidad de modos intra inválida en submodo 7: {} (esperados {total_blocks})",
                        mode_syms.len()
                    ));
                }

                let comp_dc = read_len_prefixed(payload, &mut pos)?;
                let dc_vals = decompress_i16_plane(comp_dc, total_blocks)?;

                let comp_tok = read_len_prefixed(payload, &mut pos)?;
                let comp_bits = read_len_prefixed(payload, &mut pos)?;
                if comp_tok.is_empty() {
                    return Err("Bloque de tokens AC vacío en submodo 7".into());
                }
                let extra_bits = decompress_bytes(comp_bits)?;
                let (ac_8x8, ac_4x4) = match comp_tok[0] {
                    0 => {
                        let raw_tokens = decompress_fast(&comp_tok[1..])?;
                        decode_ac_plane_v4_plain(&raw_tokens, &extra_bits, &split_flags)?
                    }
                    1 => decode_ac_plane_v4_ctx(&comp_tok[1..], &extra_bits, &split_flags)?,
                    t => {
                        return Err(format!(
                            "Modo de tokens AC desconocido en submodo 7: {t}"
                        ));
                    }
                };

                decoded_planes.push(IntraPlaneV4Encoded {
                    split_flags,
                    mode_syms,
                    dc_vals,
                    ac_8x8,
                    ac_4x4,
                });
            }

            decode_lossy_intra_v4(
                &decoded_planes[0],
                &decoded_planes[1],
                &decoded_planes[2],
                alpha_plane.as_deref(),
                width,
                height,
                quality,
                chroma,
            )
        }
        _ => Err(format!("Submodo de keyframe desconocido: {submode}")),
    }
}

/// Decodifica un P-frame (submodos `0..=3`) reutilizando el buffer de salida `out`.
///
/// Devuelve `Ok(true)` si `out` contiene el nuevo fotograma reconstruido, o `Ok(false)`
/// si el chunk es idéntico al anterior (`submode 0`) y `prev` sigue siendo válido sin copiar.
fn decode_delta_frame_into(
    payload: &[u8],
    prev: &[u8],
    width: usize,
    height: usize,
    epsilon: u8,
    out: &mut Vec<u8>,
) -> Result<bool, String> {
    if payload.is_empty() {
        return Err("Payload de delta frame vacío".into());
    }
    let submode = payload[0];
    let pixel_count = width * height;
    let blocks_x = width.div_ceil(BLOCK_SIZE);
    let blocks_y = height.div_ceil(BLOCK_SIZE);
    let block_count = blocks_x * blocks_y;

    match submode {
        // Submodo 0: idéntico al fotograma anterior.
        0 => Ok(false),
        // Submodo 1: Delta disperso v1 (compatible hacia atrás).
        1 => {
            let mut pos = 1usize;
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

            build_motion_prediction_into(prev, width, height, &modes, out)?;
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
                                let p = out[p_off + c] as i16;
                                let d = dequantize_residual(res_planes[c][r_idx], epsilon);
                                out[p_off + c] = (p + d).clamp(0, 255) as u8;
                            }
                            r_idx += 1;
                        }
                    }
                }
            }

            Ok(true)
        }
        // Submodo 2: Delta inteligente YCoCg-R + predicción espacial adaptativa (exacto bit a bit).
        2 => {
            if payload.len() < 2 {
                return Err("Bandera de residuos truncada en delta frame submodo 2".into());
            }
            let has_res = payload[1];
            if has_res > 1 {
                return Err(format!("Bandera has_res inválida en submodo 2: {has_res}"));
            }
            let mut pos = 2usize;
            let comp_modes = read_len_prefixed(payload, &mut pos)?;
            let raw_modes = decompress_bytes(comp_modes)?;
            let modes = deserialize_block_modes_compact(&raw_modes, block_count)?;

            build_motion_prediction_into(prev, width, height, &modes, out)?;
            if has_res == 0 {
                return Ok(true);
            }

            let bounds = [
                (-255i16, 255i16),
                (-510i16, 510i16),
                (-510i16, 510i16),
                (-255i16, 255i16),
            ];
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

            let dy_p = &decoded_planes[0];
            let dco_p = &decoded_planes[1];
            let dcg_p = &decoded_planes[2];
            let da_p = &decoded_planes[3];
            for i in 0..pixel_count {
                let off = i * 4;
                let (py, pco, pcg) = rgb_to_ycocg_r(out[off], out[off + 1], out[off + 2]);
                let (r, g, b) = ycocg_r_to_rgb(py + dy_p[i], pco + dco_p[i], pcg + dcg_p[i]);
                out[off] = r;
                out[off + 1] = g;
                out[off + 2] = b;
                out[off + 3] = (out[off + 3] as i16 + da_p[i]).clamp(0, 255) as u8;
            }
            Ok(true)
        }
        // Submodo 3: Delta inteligente RGBA directo + predicción espacial de lazo cerrado.
        3 => {
            if payload.len() < 2 {
                return Err("Bandera de residuos truncada en delta frame submodo 3".into());
            }
            let has_res = payload[1];
            if has_res > 1 {
                return Err(format!("Bandera has_res inválida en submodo 3: {has_res}"));
            }
            let mut pos = 2usize;
            let comp_modes = read_len_prefixed(payload, &mut pos)?;
            let raw_modes = decompress_bytes(comp_modes)?;
            let modes = deserialize_block_modes_compact(&raw_modes, block_count)?;

            build_motion_prediction_into(prev, width, height, &modes, out)?;
            if has_res == 0 {
                return Ok(true);
            }

            let mut decoded_planes: [Vec<i16>; 4] = [Vec::new(), Vec::new(), Vec::new(), Vec::new()];
            for plane in &mut decoded_planes {
                let comp_filters = read_len_prefixed(payload, &mut pos)?;
                let comp_res = read_len_prefixed(payload, &mut pos)?;
                let filters = decompress_bytes(comp_filters)?;
                let residuals = decompress_i16_plane(comp_res, pixel_count)?;
                *plane =
                    decode_plane_adaptive(&filters, &residuals, width, height, epsilon, -255, 255)?;
            }

            for i in 0..pixel_count {
                let off = i * 4;
                for c in 0..4 {
                    out[off + c] = (out[off + c] as i16 + decoded_planes[c][i]).clamp(0, 255) as u8;
                }
            }
            Ok(true)
        }
        _ => Err(format!("Submodo de delta frame desconocido: {submode}")),
    }
}

fn decode_delta_frame(
    payload: &[u8],
    prev: &[u8],
    width: usize,
    height: usize,
    epsilon: u8,
) -> Result<Vec<u8>, String> {
    let mut out = Vec::new();
    let updated = decode_delta_frame_into(payload, prev, width, height, epsilon, &mut out)?;
    if updated {
        Ok(out)
    } else {
        Ok(prev.to_vec())
    }
}

fn decode_audio_chunk(channels: u8, payload: &[u8]) -> Result<Vec<i16>, String> {
    if payload.len() < 5 {
        return Err("Chunk de audio truncado".into());
    }
    let frames = u32::from_le_bytes([payload[0], payload[1], payload[2], payload[3]]) as usize;
    let mut pos = 4usize;

    let read_channel_samples =
        |buf: &[u8], cursor: &mut usize| -> Result<(bool, Vec<i32>), String> {
            if *cursor >= buf.len() {
                return Err("Cabecera de canal de audio truncada".into());
            }
            let tag = buf[*cursor];
            *cursor += 1;
            let is_lossy = (tag & 0x80) != 0;
            let order = tag & 0x7F;
            if is_lossy {
                if *cursor + 2 > buf.len() {
                    return Err("Paso de cuantización de audio truncado".into());
                }
                let q_step = u16::from_le_bytes([buf[*cursor], buf[*cursor + 1]]) as i32;
                *cursor += 2;
                let comp = read_len_prefixed(buf, cursor)?;
                let q_res = decompress_i32_audio(comp, frames)?;
                Ok((true, decode_audio_channel_lossy(order, &q_res, q_step)?))
            } else {
                let comp = read_len_prefixed(buf, cursor)?;
                let res = decompress_i32_audio(comp, frames)?;
                Ok((false, decode_audio_channel(order, &res)?))
            }
        };

    if channels == 1 {
        let (is_lossy, samples) = read_channel_samples(payload, &mut pos)?;
        if is_lossy {
            Ok(samples
                .into_iter()
                .map(|s| s.clamp(i16::MIN as i32, i16::MAX as i32) as i16)
                .collect())
        } else {
            Ok(samples.into_iter().map(|s| s as i16).collect())
        }
    } else {
        let (lossy_m, mid) = read_channel_samples(payload, &mut pos)?;
        let (lossy_s, side) = read_channel_samples(payload, &mut pos)?;
        let any_lossy = lossy_m || lossy_s;

        let mut out = Vec::with_capacity(frames * 2);
        for i in 0..frames {
            if any_lossy {
                // Evita desbordamiento con wrap-around en audio cuantizado.
                let r = (mid[i] - (side[i] >> 1)).clamp(i16::MIN as i32, i16::MAX as i32);
                let l = (r + side[i]).clamp(i16::MIN as i32, i16::MAX as i32);
                out.push(l as i16);
                out.push(r as i16);
            } else {
                let (l, r) = mid_side_to_stereo(mid[i], side[i]);
                out.push(l);
                out.push(r);
            }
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
    let mut has_prev = false;
    let mut prev_frame = Vec::with_capacity(width * height * 4);
    let mut cur_frame = Vec::with_capacity(width * height * 4);
    let mut payload_buf = Vec::new();
    let mut ch_hdr = [0u8; CHUNK_HEADER_SIZE];

    while pos < index_offset {
        reader
            .read_exact(&mut ch_hdr)
            .map_err(|e| format!("Chunk truncado en streaming: {e}"))?;
        let chunk_type = ChunkType::from_u8(ch_hdr[0])?;
        let payload_len =
            u32::from_le_bytes([ch_hdr[6], ch_hdr[7], ch_hdr[8], ch_hdr[9]]) as usize;
        let stored_crc = u32::from_le_bytes([ch_hdr[10], ch_hdr[11], ch_hdr[12], ch_hdr[13]]);

        payload_buf.resize(payload_len, 0);
        reader
            .read_exact(&mut payload_buf)
            .map_err(|e| format!("Payload de chunk truncado: {e}"))?;

        let mut hasher = Hasher::new();
        hasher.update(&payload_buf);
        if hasher.finalize() != stored_crc {
            return Err(format!("CRC32 inválido en offset {pos}"));
        }

        pos += CHUNK_HEADER_SIZE as u64 + payload_len as u64;

        match chunk_type {
            ChunkType::Keyframe => {
                cur_frame = decode_keyframe(&payload_buf, width, height, header.epsilon)?;
                std::mem::swap(&mut prev_frame, &mut cur_frame);
                has_prev = true;
                let keep_going = on_frame(frame_idx, &prev_frame, &header, true)?;
                frame_idx += 1;
                if !keep_going {
                    return Ok(header);
                }
            }
            ChunkType::Delta => {
                if !has_prev {
                    return Err("Delta frame encontrado antes de un keyframe".to_string());
                }
                let updated = decode_delta_frame_into(
                    &payload_buf,
                    &prev_frame,
                    width,
                    height,
                    header.epsilon,
                    &mut cur_frame,
                )?;
                if updated {
                    std::mem::swap(&mut prev_frame, &mut cur_frame);
                }
                let keep_going = on_frame(frame_idx, &prev_frame, &header, false)?;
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

/// Evento propietario emitido por [`StreamingDecoder::next_event`].
#[derive(Debug, Clone)]
pub enum StreamEvent {
    /// Fotograma de video `RGBA8` decodificado en streaming.
    Frame {
        frame_index: u32,
        timestamp_ms: u32,
        is_keyframe: bool,
        rgba: Vec<u8>,
    },
    /// Chunk de audio `PCM16` intercalado listo para enviar a `AudioTrack`.
    Audio {
        timestamp_ms: u32,
        samples: Vec<i16>,
    },
}

/// Evento prestado sin copias emitido por [`StreamingDecoder::next_event_ref`].
#[derive(Debug, Clone, Copy)]
pub enum BorrowedStreamEvent<'a> {
    Frame {
        frame_index: u32,
        timestamp_ms: u32,
        is_keyframe: bool,
        rgba: &'a [u8],
    },
    Audio {
        timestamp_ms: u32,
        samples: &'a [i16],
    },
}

/// Decodificador en streaming con doble buffer para CLI, Android/JNI y futuros destinos.
///
/// Reutiliza `prev_frame`, `cur_frame`, `payload_buf` y `audio_buf` sin clonar el fotograma
/// completo en cada paso, verifica CRC32 en cada chunk y soporta saltos instantáneos `IDX1`.
pub struct StreamingDecoder {
    reader: BufReader<File>,
    header: SelloHeader,
    index: Vec<IndexEntry>,
    pos: u64,
    frame_idx: u32,
    has_prev: bool,
    prev_frame: Vec<u8>,
    cur_frame: Vec<u8>,
    payload_buf: Vec<u8>,
    audio_buf: Vec<i16>,
    buffered_frame_meta: Option<(u32, u32, bool)>,
}

impl StreamingDecoder {
    /// Abre un archivo `.sllo`, valida la cabecera fija (48 B) y carga la tabla `IDX1`.
    pub fn open(path: &Path) -> Result<Self, String> {
        let mut file = File::open(path)
            .map_err(|e| format!("No se pudo abrir {}: {e}", path.display()))?;
        let file_len = file
            .metadata()
            .map_err(|e| format!("No se pudieron leer metadatos de {}: {e}", path.display()))?
            .len();

        let mut hdr_buf = [0u8; HEADER_SIZE];
        file.read_exact(&mut hdr_buf)
            .map_err(|e| format!("Error leyendo cabecera Sello: {e}"))?;
        let header = SelloHeader::from_bytes(&hdr_buf)?;

        if header.index_offset < HEADER_SIZE as u64 || header.index_offset > file_len {
            return Err("Offset de tabla de índice fuera de rango".into());
        }

        // Lee y verifica la tabla IDX1 ubicada al final del archivo.
        file.seek(SeekFrom::Start(header.index_offset))
            .map_err(|e| format!("Error buscando tabla IDX1: {e}"))?;
        let mut idx_bytes = Vec::new();
        file.read_to_end(&mut idx_bytes)
            .map_err(|e| format!("Error leyendo tabla IDX1: {e}"))?;
        let index = deserialize_index(&idx_bytes)?;

        // Regresa al inicio de los chunks para comenzar reproducción en streaming.
        file.seek(SeekFrom::Start(HEADER_SIZE as u64))
            .map_err(|e| format!("Error posicionando cursor inicial: {e}"))?;

        let frame_bytes = header.width as usize * header.height as usize * 4;
        Ok(Self {
            reader: BufReader::new(file),
            header,
            index,
            pos: HEADER_SIZE as u64,
            frame_idx: 0,
            has_prev: false,
            prev_frame: Vec::with_capacity(frame_bytes),
            cur_frame: Vec::with_capacity(frame_bytes),
            payload_buf: Vec::with_capacity(frame_bytes / 2),
            audio_buf: Vec::new(),
            buffered_frame_meta: None,
        })
    }

    /// Cabecera validada del archivo abierto.
    pub fn header(&self) -> &SelloHeader {
        &self.header
    }

    /// Entradas verificadas de la tabla de índice temporal `IDX1`.
    pub fn index(&self) -> &[IndexEntry] {
        &self.index
    }

    /// Reinicia la lectura desde el comienzo del archivo (incluye audio inicial).
    pub fn reset(&mut self) -> Result<(), String> {
        self.reader
            .seek(SeekFrom::Start(HEADER_SIZE as u64))
            .map_err(|e| format!("Error reiniciando reproductor: {e}"))?;
        self.pos = HEADER_SIZE as u64;
        self.frame_idx = 0;
        self.has_prev = false;
        self.buffered_frame_meta = None;
        Ok(())
    }

    /// Salta a `target_frame` usando el keyframe `IDX1` más cercano (`<= target_frame`).
    pub fn seek_to_frame(&mut self, target_frame: u32) -> Result<(), String> {
        if self.header.frame_count == 0 {
            return Ok(());
        }
        let clamped = target_frame.min(self.header.frame_count - 1);
        if clamped == 0 {
            return self.reset();
        }

        let kf = self
            .index
            .iter()
            .rev()
            .find(|e| e.is_keyframe && e.frame_index <= clamped)
            .copied()
            .ok_or_else(|| "No se encontró keyframe previo en la tabla IDX1".to_string())?;

        if kf.chunk_offset < HEADER_SIZE as u64 || kf.chunk_offset >= self.header.index_offset {
            return Err("Offset de keyframe fuera de rango en IDX1".into());
        }

        self.reader
            .seek(SeekFrom::Start(kf.chunk_offset))
            .map_err(|e| format!("Error saltando a keyframe {}: {e}", kf.frame_index))?;
        self.pos = kf.chunk_offset;
        self.frame_idx = kf.frame_index;
        self.has_prev = false;
        self.buffered_frame_meta = None;

        // Decodifica en silencio desde el keyframe hasta alcanzar exactamente `clamped`.
        loop {
            match self.read_raw_next_event(false)? {
                Some((frame_index, timestamp_ms, is_keyframe, true)) => {
                    if frame_index >= clamped {
                        self.buffered_frame_meta = Some((frame_index, timestamp_ms, is_keyframe));
                        break;
                    }
                }
                Some((_, _, _, false)) => continue,
                None => break,
            }
        }
        Ok(())
    }

    /// Devuelve el siguiente evento (`Frame` o `Audio`) sin copiar el buffer interno.
    pub fn next_event_ref(&mut self) -> Result<Option<BorrowedStreamEvent<'_>>, String> {
        if let Some((frame_index, timestamp_ms, is_keyframe)) = self.buffered_frame_meta.take() {
            return Ok(Some(BorrowedStreamEvent::Frame {
                frame_index,
                timestamp_ms,
                is_keyframe,
                rgba: &self.prev_frame,
            }));
        }
        match self.read_raw_next_event(true)? {
            Some((frame_index, timestamp_ms, is_keyframe, true)) => {
                Ok(Some(BorrowedStreamEvent::Frame {
                    frame_index,
                    timestamp_ms,
                    is_keyframe,
                    rgba: &self.prev_frame,
                }))
            }
            Some((_, timestamp_ms, _, false)) => Ok(Some(BorrowedStreamEvent::Audio {
                timestamp_ms,
                samples: &self.audio_buf,
            })),
            None => Ok(None),
        }
    }

    /// Devuelve el siguiente evento (`Frame` o `Audio`) en forma propietaria (compatible v1).
    pub fn next_event(&mut self) -> Result<Option<StreamEvent>, String> {
        match self.next_event_ref()? {
            Some(BorrowedStreamEvent::Frame {
                frame_index,
                timestamp_ms,
                is_keyframe,
                rgba,
            }) => Ok(Some(StreamEvent::Frame {
                frame_index,
                timestamp_ms,
                is_keyframe,
                rgba: rgba.to_vec(),
            })),
            Some(BorrowedStreamEvent::Audio {
                timestamp_ms,
                samples,
            }) => Ok(Some(StreamEvent::Audio {
                timestamp_ms,
                samples: samples.to_vec(),
            })),
            None => Ok(None),
        }
    }

    /// Avanza al siguiente evento interno y devuelve `(frame_or_0, ts_ms, is_keyframe, is_video)`.
    fn read_raw_next_event(&mut self, decode_audio: bool) -> Result<Option<(u32, u32, bool, bool)>, String> {
        loop {
            if self.pos >= self.header.index_offset {
                return Ok(None);
            }

            let mut ch_hdr = [0u8; CHUNK_HEADER_SIZE];
            self.reader
                .read_exact(&mut ch_hdr)
                .map_err(|e| format!("Chunk truncado en streaming: {e}"))?;
            let chunk_type = ChunkType::from_u8(ch_hdr[0])?;
            let timestamp_ms =
                u32::from_le_bytes([ch_hdr[2], ch_hdr[3], ch_hdr[4], ch_hdr[5]]);
            let payload_len =
                u32::from_le_bytes([ch_hdr[6], ch_hdr[7], ch_hdr[8], ch_hdr[9]]) as usize;
            let stored_crc =
                u32::from_le_bytes([ch_hdr[10], ch_hdr[11], ch_hdr[12], ch_hdr[13]]);

            let end_pos = self
                .pos
                .checked_add(CHUNK_HEADER_SIZE as u64 + payload_len as u64)
                .ok_or_else(|| "Desbordamiento de tamaño de chunk".to_string())?;
            if end_pos > self.header.index_offset {
                return Err("Un chunk invade la tabla de índice".into());
            }

            if matches!(chunk_type, ChunkType::Audio) && !decode_audio {
                self.reader
                    .seek(SeekFrom::Current(payload_len as i64))
                    .map_err(|e| format!("Error omitiendo audio en seek: {e}"))?;
                self.pos = end_pos;
                continue;
            }

            self.payload_buf.resize(payload_len, 0);
            self.reader
                .read_exact(&mut self.payload_buf)
                .map_err(|e| format!("Payload de chunk truncado: {e}"))?;

            let mut hasher = Hasher::new();
            hasher.update(&self.payload_buf);
            if hasher.finalize() != stored_crc {
                return Err(format!("CRC32 inválido en offset {}", self.pos));
            }
            self.pos = end_pos;

            let width = self.header.width as usize;
            let height = self.header.height as usize;

            match chunk_type {
                ChunkType::Keyframe => {
                    self.cur_frame =
                        decode_keyframe(&self.payload_buf, width, height, self.header.epsilon)?;
                    std::mem::swap(&mut self.prev_frame, &mut self.cur_frame);
                    self.has_prev = true;
                    let idx = self.frame_idx;
                    self.frame_idx += 1;
                    return Ok(Some((idx, timestamp_ms, true, true)));
                }
                ChunkType::Delta => {
                    if !self.has_prev {
                        return Err("Delta frame encontrado antes de un keyframe".to_string());
                    }
                    let updated = decode_delta_frame_into(
                        &self.payload_buf,
                        &self.prev_frame,
                        width,
                        height,
                        self.header.epsilon,
                        &mut self.cur_frame,
                    )?;
                    if updated {
                        std::mem::swap(&mut self.prev_frame, &mut self.cur_frame);
                    }
                    let idx = self.frame_idx;
                    self.frame_idx += 1;
                    return Ok(Some((idx, timestamp_ms, false, true)));
                }
                ChunkType::Audio => {
                    if self.header.audio_channels == 0 {
                        return Err(
                            "Chunk de audio inesperado en archivo sin pista de audio".into(),
                        );
                    }
                    self.audio_buf =
                        decode_audio_chunk(self.header.audio_channels, &self.payload_buf)?;
                    return Ok(Some((0, timestamp_ms, false, false)));
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::codec::{EncodeOptions, encode_sticker};
    use crate::synthetic::{SyntheticScene, generate_synthetic_sticker};

    #[test]
    fn streaming_decoder_emite_video_audio_y_permite_seek() {
        let input = generate_synthetic_sticker(SyntheticScene::Grafico, 64, 64, 10, 30, true);
        let opts = EncodeOptions {
            epsilon: 0,
            gop_size: 4,
            clean_alpha: false,
            loop_playback: true,
        };
        let encoded = encode_sticker(&input, &opts).unwrap();
        let path = std::env::temp_dir().join("sello_stream_dec_test.sllo");
        std::fs::write(&path, &encoded).unwrap();

        let mut dec = StreamingDecoder::open(&path).unwrap();
        let mut frame_count = 0usize;
        let mut audio_samples = 0usize;
        while let Some(ev) = dec.next_event().unwrap() {
            match ev {
                StreamEvent::Frame { frame_index, rgba, .. } => {
                    assert_eq!(rgba, input.frames[frame_index as usize]);
                    frame_count += 1;
                }
                StreamEvent::Audio { samples, .. } => {
                    audio_samples += samples.len();
                }
            }
        }
        assert_eq!(frame_count, 10);
        assert_eq!(audio_samples, input.audio.as_ref().unwrap().samples.len());

        // Seek exacto al fotograma 6 (entre keyframes 4 y 8).
        dec.seek_to_frame(6).unwrap();
        match dec.next_event().unwrap().unwrap() {
            StreamEvent::Frame { frame_index, rgba, .. } => {
                assert_eq!(frame_index, 6);
                assert_eq!(rgba, input.frames[6]);
            }
            StreamEvent::Audio { .. } => panic!("Se esperaba frame 6 tras seek"),
        }

        let _ = std::fs::remove_file(&path);
    }
}
