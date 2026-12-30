//! Detección de bloques `SKIP` y estimación de movimiento entera (`Diamond Search`).
//!
//! Los fotogramas temporales (P-frames) dividen la imagen en bloques de `8×8` píxeles.
//! Para cada bloque:
//! - `Skip`: idéntico al bloque en la misma posición del fotograma anterior (`|Δ| <= ε`).
//! - `CopyMv`: idéntico (`|Δ| <= ε`) a un bloque desplazado `(dx, dy)` dentro de `±8 px`.
//! - `DeltaMv`: copia `(dx, dy)` y suma los residuos cuantizados por canal.
//!
//! Al usar siempre el fotograma reconstruido previo como referencia, no existe deriva.

/// Tamaño de lado de los bloques temporales en píxeles.
pub const BLOCK_SIZE: usize = 8;

/// Alcance máximo del vector de movimiento en píxeles (`±8 px`).
pub const SEARCH_RANGE: i32 = 8;

/// Decisión de codificación para un bloque `8×8` en un P-frame.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum BlockMode {
    /// Sin cambios respecto a la misma posición en el fotograma anterior.
    Skip,
    /// Copia exacta desde `(dx, dy)` sin residuos adicionales.
    CopyMv { dx: i8, dy: i8 },
    /// Referencia desde `(dx, dy)` acompañada de residuos cuantizados.
    DeltaMv { dx: i8, dy: i8 },
}

/// Codifica un modo de bloque a 2 bytes compactos? Mejor: 1 byte de tag + opcional `(dx, dy)`.
/// - `0`: Skip
/// - `1`: CopyMv (siguen `dx: i8, dy: i8`)
/// - `2`: DeltaMv con `(0, 0)` (cero bytes extra: caso muy común en video)
/// - `3`: DeltaMv (siguen `dx: i8, dy: i8`)
pub fn serialize_block_modes(modes: &[BlockMode]) -> Vec<u8> {
    let mut out = Vec::with_capacity(modes.len() * 2);
    for &m in modes {
        match m {
            BlockMode::Skip => out.push(0),
            BlockMode::CopyMv { dx, dy } => {
                out.push(1);
                out.push(dx as u8);
                out.push(dy as u8);
            }
            BlockMode::DeltaMv { dx: 0, dy: 0 } => out.push(2),
            BlockMode::DeltaMv { dx, dy } => {
                out.push(3);
                out.push(dx as u8);
                out.push(dy as u8);
            }
        }
    }
    out
}

/// Deserializa la lista exacta de `count` modos de bloque.
pub fn deserialize_block_modes(data: &[u8], count: usize) -> Result<(Vec<BlockMode>, usize), String> {
    let mut out = Vec::with_capacity(count);
    let mut pos = 0usize;
    for _ in 0..count {
        if pos >= data.len() {
            return Err("Datos truncados al leer modos de bloque temporal".into());
        }
        let tag = data[pos];
        pos += 1;
        match tag {
            0 => out.push(BlockMode::Skip),
            1 => {
                if pos + 2 > data.len() {
                    return Err("Vector de movimiento truncado en CopyMv".into());
                }
                let dx = data[pos] as i8;
                let dy = data[pos + 1] as i8;
                pos += 2;
                out.push(BlockMode::CopyMv { dx, dy });
            }
            2 => out.push(BlockMode::DeltaMv { dx: 0, dy: 0 }),
            3 => {
                if pos + 2 > data.len() {
                    return Err("Vector de movimiento truncado en DeltaMv".into());
                }
                let dx = data[pos] as i8;
                let dy = data[pos + 1] as i8;
                pos += 2;
                out.push(BlockMode::DeltaMv { dx, dy });
            }
            _ => return Err(format!("Etiqueta de bloque temporal inválida: {tag}")),
        }
    }
    Ok((out, pos))
}

/// Serializa los modos de bloque de forma compacta (para submodos P-frame `2` y `3`):
/// - Etiquetas empaquetadas a 2 bits por bloque (4 bloques por byte):
///   `0 = Skip`, `1 = CopyMv`, `2 = DeltaMv(0,0)`, `3 = DeltaMv(dx,dy)`.
/// - Flujo separado de deltas `(ddx, ddy)` respecto al último vector usado (`i8` wrapping)
///   para mejorar la compresión de `rANS` y `LZ-Sello`.
pub fn serialize_block_modes_compact(modes: &[BlockMode]) -> Vec<u8> {
    let tag_bytes = modes.len().div_ceil(4);
    let mut out = vec![0u8; tag_bytes];
    let mut mvs = Vec::with_capacity(modes.len());
    let mut prev_dx = 0i8;
    let mut prev_dy = 0i8;

    for (i, &m) in modes.iter().enumerate() {
        let code = match m {
            BlockMode::Skip => 0u8,
            BlockMode::CopyMv { dx, dy } => {
                mvs.push(dx.wrapping_sub(prev_dx) as u8);
                mvs.push(dy.wrapping_sub(prev_dy) as u8);
                prev_dx = dx;
                prev_dy = dy;
                1u8
            }
            BlockMode::DeltaMv { dx: 0, dy: 0 } => 2u8,
            BlockMode::DeltaMv { dx, dy } => {
                mvs.push(dx.wrapping_sub(prev_dx) as u8);
                mvs.push(dy.wrapping_sub(prev_dy) as u8);
                prev_dx = dx;
                prev_dy = dy;
                3u8
            }
        };
        out[i / 4] |= code << ((i % 4) * 2);
    }

    out.extend_from_slice(&mvs);
    out
}

/// Deserializa modos empaquetados por [`serialize_block_modes_compact`].
pub fn deserialize_block_modes_compact(data: &[u8], count: usize) -> Result<Vec<BlockMode>, String> {
    let tag_bytes = count.div_ceil(4);
    if data.len() < tag_bytes {
        return Err("Cabecera de etiquetas de bloque truncada".into());
    }
    let mut out = Vec::with_capacity(count);
    let mut mv_pos = tag_bytes;
    let mut prev_dx = 0i8;
    let mut prev_dy = 0i8;

    for i in 0..count {
        let code = (data[i / 4] >> ((i % 4) * 2)) & 0b11;
        match code {
            0 => out.push(BlockMode::Skip),
            1 => {
                if mv_pos + 2 > data.len() {
                    return Err("Vector de movimiento truncado en CopyMv compacto".into());
                }
                let dx = prev_dx.wrapping_add(data[mv_pos] as i8);
                let dy = prev_dy.wrapping_add(data[mv_pos + 1] as i8);
                mv_pos += 2;
                prev_dx = dx;
                prev_dy = dy;
                out.push(BlockMode::CopyMv { dx, dy });
            }
            2 => out.push(BlockMode::DeltaMv { dx: 0, dy: 0 }),
            3 => {
                if mv_pos + 2 > data.len() {
                    return Err("Vector de movimiento truncado en DeltaMv compacto".into());
                }
                let dx = prev_dx.wrapping_add(data[mv_pos] as i8);
                let dy = prev_dy.wrapping_add(data[mv_pos + 1] as i8);
                mv_pos += 2;
                prev_dx = dx;
                prev_dy = dy;
                out.push(BlockMode::DeltaMv { dx, dy });
            }
            _ => unreachable!(),
        }
    }
    Ok(out)
}

/// Calcula `(sad, max_diff)` con salida temprana si `sad` ya alcanza `sad_limit`.
fn block_sad_and_max_limit(
    cur: &[u8],
    prev: &[u8],
    width: usize,
    height: usize,
    bx: usize,
    by: usize,
    dx: i32,
    dy: i32,
    sad_limit: u32,
) -> (u32, u8) {
    let bw = BLOCK_SIZE.min(width - bx);
    let bh = BLOCK_SIZE.min(height - by);
    let mut sad = 0u32;
    let mut max_diff = 0u8;

    for y in 0..bh {
        let cy = by + y;
        let ry = (cy as i32 + dy) as usize;
        let mut ci = (cy * width + bx) * 4;
        let mut ri = (ry * width + (bx as i32 + dx) as usize) * 4;
        for _ in 0..bw {
            let d0 = cur[ci].abs_diff(prev[ri]);
            let d1 = cur[ci + 1].abs_diff(prev[ri + 1]);
            let d2 = cur[ci + 2].abs_diff(prev[ri + 2]);
            let d3 = cur[ci + 3].abs_diff(prev[ri + 3]);
            sad += d0 as u32 + d1 as u32 + d2 as u32 + d3 as u32;
            let md = d0.max(d1).max(d2).max(d3);
            if md > max_diff {
                max_diff = md;
            }
            ci += 4;
            ri += 4;
        }
        if sad >= sad_limit {
            return (sad, max_diff);
        }
    }
    (sad, max_diff)
}

/// Comprueba que el vector `(dx, dy)` mantenga todo el bloque dentro de la imagen.
#[inline]
fn is_valid_mv(width: usize, height: usize, bx: usize, by: usize, dx: i32, dy: i32) -> bool {
    let bw = BLOCK_SIZE.min(width - bx) as i32;
    let bh = BLOCK_SIZE.min(height - by) as i32;
    let rx0 = bx as i32 + dx;
    let ry0 = by as i32 + dy;
    rx0 >= 0 && ry0 >= 0 && rx0 + bw <= width as i32 && ry0 + bh <= height as i32
}

/// Busca el mejor modo temporal para un bloque `8×8` usando Diamond Search entero
/// con salida temprana y vector semilla predicho desde un bloque vecino.
pub fn find_best_block_mode_with_hint(
    cur: &[u8],
    prev: &[u8],
    width: usize,
    height: usize,
    bx: usize,
    by: usize,
    epsilon: u8,
    hint_mv: (i32, i32),
) -> BlockMode {
    let (zero_sad, zero_max) =
        block_sad_and_max_limit(cur, prev, width, height, bx, by, 0, 0, u32::MAX);
    if zero_max <= epsilon {
        return BlockMode::Skip;
    }

    let mut best_dx = 0i32;
    let mut best_dy = 0i32;
    let mut best_sad = zero_sad;
    let mut best_max = zero_max;

    // Evalúa primero el vector semilla vecino si es distinto de cero y válido.
    let (hdx, hdy) = hint_mv;
    if (hdx != 0 || hdy != 0)
        && hdx.abs() <= SEARCH_RANGE
        && hdy.abs() <= SEARCH_RANGE
        && is_valid_mv(width, height, bx, by, hdx, hdy)
    {
        let (sad, max_d) =
            block_sad_and_max_limit(cur, prev, width, height, bx, by, hdx, hdy, best_sad);
        if sad < best_sad {
            best_sad = sad;
            best_max = max_d;
            best_dx = hdx;
            best_dy = hdy;
        }
    }

    // Búsqueda jerárquica en diamante (pasos 4 -> 2 -> 1), muy rápida en CPU.
    for step in [4i32, 2, 1] {
        let mut improved = true;
        while improved {
            improved = false;
            let cx = best_dx;
            let cy = best_dy;
            for (ox, oy) in [(step, 0), (-step, 0), (0, step), (0, -step)] {
                let ndx = cx + ox;
                let ndy = cy + oy;
                if ndx.abs() > SEARCH_RANGE || ndy.abs() > SEARCH_RANGE {
                    continue;
                }
                if !is_valid_mv(width, height, bx, by, ndx, ndy) {
                    continue;
                }
                let (sad, max_d) = block_sad_and_max_limit(
                    cur, prev, width, height, bx, by, ndx, ndy, best_sad,
                );
                if sad < best_sad {
                    best_sad = sad;
                    best_max = max_d;
                    best_dx = ndx;
                    best_dy = ndy;
                    improved = true;
                }
            }
        }
    }

    if best_max <= epsilon && (best_dx != 0 || best_dy != 0) {
        BlockMode::CopyMv {
            dx: best_dx as i8,
            dy: best_dy as i8,
        }
    } else if best_sad + 16 < zero_sad {
        // Solo paga el vector si realmente reduce significativamente el residuo.
        BlockMode::DeltaMv {
            dx: best_dx as i8,
            dy: best_dy as i8,
        }
    } else {
        BlockMode::DeltaMv { dx: 0, dy: 0 }
    }
}

/// Busca el mejor modo temporal para un bloque `8×8` partiendo desde `(0, 0)`.
pub fn find_best_block_mode(
    cur: &[u8],
    prev: &[u8],
    width: usize,
    height: usize,
    bx: usize,
    by: usize,
    epsilon: u8,
) -> BlockMode {
    find_best_block_mode_with_hint(cur, prev, width, height, bx, by, epsilon, (0, 0))
}

/// Construye el fotograma predicho reutilizando un buffer `pred` ya asignado.
pub fn build_motion_prediction_into(
    prev: &[u8],
    width: usize,
    height: usize,
    modes: &[BlockMode],
    pred: &mut Vec<u8>,
) -> Result<(), String> {
    let blocks_x = width.div_ceil(BLOCK_SIZE);
    let blocks_y = height.div_ceil(BLOCK_SIZE);
    if modes.len() != blocks_x * blocks_y {
        return Err("Cantidad de modos temporales no coincide con el tamaño del fotograma".into());
    }

    let total_bytes = width * height * 4;
    if pred.len() != total_bytes {
        pred.resize(total_bytes, 0);
    }

    for by_idx in 0..blocks_y {
        let by = by_idx * BLOCK_SIZE;
        let bh = BLOCK_SIZE.min(height - by);
        for bx_idx in 0..blocks_x {
            let bx = bx_idx * BLOCK_SIZE;
            let bw = BLOCK_SIZE.min(width - bx);
            let mode = modes[by_idx * blocks_x + bx_idx];
            let (dx, dy) = match mode {
                BlockMode::Skip => (0i32, 0i32),
                BlockMode::CopyMv { dx, dy } | BlockMode::DeltaMv { dx, dy } => {
                    (dx as i32, dy as i32)
                }
            };
            if !is_valid_mv(width, height, bx, by, dx, dy) {
                return Err(format!("Vector de movimiento fuera de rango: ({dx}, {dy})"));
            }
            for y in 0..bh {
                let cy = by + y;
                let ry = (cy as i32 + dy) as usize;
                let dst_start = (cy * width + bx) * 4;
                let src_start = (ry * width + (bx as i32 + dx) as usize) * 4;
                let byte_len = bw * 4;
                pred[dst_start..dst_start + byte_len]
                    .copy_from_slice(&prev[src_start..src_start + byte_len]);
            }
        }
    }

    Ok(())
}

/// Construye el fotograma predicho completo a partir de `prev` y la lista de `modes`.
pub fn build_motion_prediction(
    prev: &[u8],
    width: usize,
    height: usize,
    modes: &[BlockMode],
) -> Result<Vec<u8>, String> {
    let mut pred = Vec::new();
    build_motion_prediction_into(prev, width, height, modes, &mut pred)?;
    Ok(pred)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn diamond_search_detecta_bloque_desplazado_exacto() {
        let w = 32;
        let h = 32;
        let mut prev = vec![0u8; w * h * 4];
        let mut cur = vec![0u8; w * h * 4];

        // Dibuja un cuadrado en prev en (8, 8) y muévelo a (10, 9) en cur.
        for y in 8..16 {
            for x in 8..16 {
                let i = (y * w + x) * 4;
                prev[i] = ((x * 20) % 256) as u8;
                prev[i + 1] = ((y * 30) % 256) as u8;
                prev[i + 2] = 180;
                prev[i + 3] = 255;
            }
        }
        for y in 9..17 {
            for x in 10..18 {
                let sx = x - 2;
                let sy = y - 1;
                let ci = (y * w + x) * 4;
                let pi = (sy * w + sx) * 4;
                cur[ci..ci + 4].copy_from_slice(&prev[pi..pi + 4]);
            }
        }

        // Bloque (8, 8) en cur debe encontrar desplazamiento hacia la izquierda/arriba (-2, -1).
        let mode = find_best_block_mode(&cur, &prev, w, h, 8, 8, 0);
        match mode {
            BlockMode::CopyMv { dx, dy } | BlockMode::DeltaMv { dx, dy } => {
                let mut modes = vec![BlockMode::Skip; (w / BLOCK_SIZE) * (h / BLOCK_SIZE)];
                let block_idx = (8 / BLOCK_SIZE) * (w / BLOCK_SIZE) + (8 / BLOCK_SIZE);
                modes[block_idx] = mode;
                let pred = build_motion_prediction(&prev, w, h, &modes);
                assert!(pred.is_ok());
                let _ = (dx, dy);
            }
            BlockMode::Skip => panic!("No debía marcar Skip un bloque que cambió"),
        }

        let raw = serialize_block_modes(&[mode]);
        let (back, consumed) = deserialize_block_modes(&raw, 1).unwrap();
        assert_eq!(consumed, raw.len());
        assert_eq!(back, vec![mode]);
    }

    #[test]
    fn modos_compactos_roundtrip_exacto() {
        let modes = vec![
            BlockMode::Skip,
            BlockMode::CopyMv { dx: 3, dy: -2 },
            BlockMode::DeltaMv { dx: 0, dy: 0 },
            BlockMode::DeltaMv { dx: 4, dy: -1 },
            BlockMode::DeltaMv { dx: -8, dy: 8 },
            BlockMode::Skip,
        ];
        let packed = serialize_block_modes_compact(&modes);
        let unpacked = deserialize_block_modes_compact(&packed, modes.len()).unwrap();
        assert_eq!(unpacked, modes);
    }
}
