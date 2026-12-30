//! Módulo `entropy`: codificadores entrópicos y compresión sin pérdida propios en Rust.
//!
//! Combina varias primitivas deterministas y selecciona automáticamente la que produce
//! el menor número de bytes por cada plano o bloque:
//! - `Raw`: sin comprimir (evita expansión en datos aleatorios).
//! - `rANS`: Range Asymmetric Numeral Systems de 32 bits (`M = 4096`).
//! - `LZ-Sello`: compresor LZ77 compacto con ventana de 64 KiB.
//! - `LZ-Sello + rANS`: encadenado para gráficos, UI y fotogramas repetitivos.
//! - `RLE0 + Rice`: codificación ultra veloz para residuos dispersos y audio LPC.

pub mod bits;
pub mod lz;
pub mod rans;
pub mod rice;

/// Mapeo ZigZag reversible para `i16`: `0 -> 0, -1 -> 1, 1 -> 2, -2 -> 3, ...`.
#[inline]
pub fn zigzag_i16(v: i16) -> u16 {
    ((v << 1) ^ (v >> 15)) as u16
}

/// Inversa exacta de `zigzag_i16`.
#[inline]
pub fn unzigzag_i16(z: u16) -> i16 {
    ((z >> 1) as i16) ^ -((z & 1) as i16)
}

/// Mapeo ZigZag reversible para `i32` (audio y residuos amplios).
#[inline]
pub fn zigzag_i32(v: i32) -> u32 {
    ((v << 1) ^ (v >> 31)) as u32
}

/// Inversa exacta de `zigzag_i32`.
#[inline]
pub fn unzigzag_i32(z: u32) -> i32 {
    ((z >> 1) as i32) ^ -((z & 1) as i32)
}

/// Modo de compresión seleccionado para un bloque de bytes.
#[repr(u8)]
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ByteCodecMode {
    Raw = 0,
    Rans = 1,
    Lz = 2,
    LzRans = 3,
}

/// Comprime una secuencia de bytes probando Raw, rANS, LZ-Sello y LZ-Sello+rANS.
/// Devuelve `[modo (1B)][payload]` garantizando nunca crecer más de 1 byte sobre Raw.
pub fn compress_bytes(input: &[u8]) -> Vec<u8> {
    let mut best_mode = ByteCodecMode::Raw;
    let mut best_payload = input.to_vec();

    if !input.is_empty() {
        let rans_out = rans::encode(input);
        if rans_out.len() < best_payload.len() {
            best_mode = ByteCodecMode::Rans;
            best_payload = rans_out;
        }

        let lz_out = lz::compress(input);
        if lz_out.len() < best_payload.len() {
            best_mode = ByteCodecMode::Lz;
            best_payload = lz_out.clone();
        }

        if lz_out.len() > 8 {
            let lz_rans_out = rans::encode(&lz_out);
            if lz_rans_out.len() < best_payload.len() {
                best_mode = ByteCodecMode::LzRans;
                best_payload = lz_rans_out;
            }
        }
    }

    let mut out = Vec::with_capacity(1 + best_payload.len());
    out.push(best_mode as u8);
    out.extend_from_slice(&best_payload);
    out
}

/// Variante ligera para `extra_bits` de coeficientes AC (signo + magnitud sin alinear).
///
/// Evita ejecutar cadenas hash `LZ-Sello` o `LZ+rANS` sobre bits pseudoaleatorios;
/// solo prueba `rANS` cuando el bloque supera `256` bytes y conserva `Raw` si no mejora.
/// El formato es 100 % compatible con `decompress_bytes`.
pub fn compress_extra_bits(input: &[u8]) -> Vec<u8> {
    let mut best_mode = ByteCodecMode::Raw;
    let mut best_payload: Option<Vec<u8>> = None;

    if input.len() >= 256 {
        let rans_out = rans::encode(input);
        if rans_out.len() < input.len() {
            best_mode = ByteCodecMode::Rans;
            best_payload = Some(rans_out);
        }
    }

    let payload = best_payload.as_deref().unwrap_or(input);
    let mut out = Vec::with_capacity(1 + payload.len());
    out.push(best_mode as u8);
    out.extend_from_slice(payload);
    out
}

/// Descomprime un bloque generado por `compress_bytes`.
pub fn decompress_bytes(data: &[u8]) -> Result<Vec<u8>, String> {
    if data.is_empty() {
        return Err("Bloque comprimido vacío".into());
    }
    let mode = data[0];
    let payload = &data[1..];
    match mode {
        0 => Ok(payload.to_vec()),
        1 => rans::decode(payload),
        2 => lz::decompress(payload),
        3 => {
            let lz_data = rans::decode(payload)?;
            lz::decompress(&lz_data)
        }
        _ => Err(format!("Modo de compresión de bytes desconocido: {mode}")),
    }
}

/// Comprime un plano de residuos `i16` eligiendo entre:
/// - Tag `0`: `RLE0 + Rice adaptativo`
/// - Tag `1`: `ZigZag u8` (cuando todos los valores caben en `0..=255`) + `compress_bytes`
/// - Tag `2`: `ZigZag u16` dividido en plano bajo y plano alto (mejor localidad de bytes) + `compress_bytes`
pub fn compress_i16_plane(values: &[i16]) -> Vec<u8> {
    let zz: Vec<u16> = values.iter().map(|&v| zigzag_i16(v)).collect();
    let zz_u32: Vec<u32> = zz.iter().map(|&v| v as u32).collect();

    // Candidato 0: RLE0 + Rice
    let cand_rice = rice::encode_rle_rice(&zz_u32);
    let mut best_tag = 0u8;
    let mut best_body = cand_rice;

    // Candidato 1: compacto 8 bits si ningún valor supera 255
    let fits_u8 = zz.iter().all(|&v| v <= 255);
    if fits_u8 {
        let bytes: Vec<u8> = zz.iter().map(|&v| v as u8).collect();
        let cand_u8 = compress_bytes(&bytes);
        if cand_u8.len() < best_body.len() {
            best_tag = 1;
            best_body = cand_u8;
        }
    }

    // Candidato 2: 16 bits separados en bytes altos y bajos para mejor compresión rANS/LZ
    let mut planar = Vec::with_capacity(zz.len() * 2);
    for &v in &zz {
        planar.push((v & 0xFF) as u8);
    }
    for &v in &zz {
        planar.push((v >> 8) as u8);
    }
    let cand_u16 = compress_bytes(&planar);
    if cand_u16.len() < best_body.len() {
        best_tag = 2;
        best_body = cand_u16;
    }

    let mut out = Vec::with_capacity(1 + best_body.len());
    out.push(best_tag);
    out.extend_from_slice(&best_body);
    out
}

/// Descomprime exactamente un plano de residuos `i16` generado por `compress_i16_plane`.
pub fn decompress_i16_plane(data: &[u8], expected_len: usize) -> Result<Vec<i16>, String> {
    if data.is_empty() {
        return Err("Plano i16 comprimido vacío".into());
    }
    let tag = data[0];
    let body = &data[1..];
    match tag {
        0 => {
            let vals = rice::decode_rle_rice(body, expected_len)?;
            Ok(vals.into_iter().map(|z| unzigzag_i16(z as u16)).collect())
        }
        1 => {
            let bytes = decompress_bytes(body)?;
            if bytes.len() != expected_len {
                return Err("Longitud inesperada al descomprimir plano ZigZag u8".into());
            }
            Ok(bytes.into_iter().map(|b| unzigzag_i16(b as u16)).collect())
        }
        2 => {
            let planar = decompress_bytes(body)?;
            if planar.len() != expected_len * 2 {
                return Err("Longitud inesperada al descomprimir plano ZigZag u16".into());
            }
            let (lo, hi) = planar.split_at(expected_len);
            let mut out = Vec::with_capacity(expected_len);
            for i in 0..expected_len {
                let z = (lo[i] as u16) | ((hi[i] as u16) << 8);
                out.push(unzigzag_i16(z));
            }
            Ok(out)
        }
        _ => Err(format!("Etiqueta de plano i16 desconocida: {tag}")),
    }
}

/// Comprime residuos de audio `i32` usando ZigZag + RLE0/Rice vs bytes separados + LZ/rANS.
pub fn compress_i32_audio(values: &[i32]) -> Vec<u8> {
    let zz: Vec<u32> = values.iter().map(|&v| zigzag_i32(v)).collect();

    let mut best_tag = 0u8;
    let mut best_body = rice::encode_rle_rice(&zz);

    let mut planar = Vec::with_capacity(zz.len() * 4);
    for shift in [0u32, 8, 16, 24] {
        for &v in &zz {
            planar.push(((v >> shift) & 0xFF) as u8);
        }
    }
    let cand_planar = compress_bytes(&planar);
    if cand_planar.len() < best_body.len() {
        best_tag = 1;
        best_body = cand_planar;
    }

    let mut out = Vec::with_capacity(1 + best_body.len());
    out.push(best_tag);
    out.extend_from_slice(&best_body);
    out
}

/// Descomprime exactamente residuos de audio `i32`.
pub fn decompress_i32_audio(data: &[u8], expected_len: usize) -> Result<Vec<i32>, String> {
    if data.is_empty() {
        return Err("Bloque de audio comprimido vacío".into());
    }
    let tag = data[0];
    let body = &data[1..];
    match tag {
        0 => {
            let vals = rice::decode_rle_rice(body, expected_len)?;
            Ok(vals.into_iter().map(unzigzag_i32).collect())
        }
        1 => {
            let planar = decompress_bytes(body)?;
            if planar.len() != expected_len * 4 {
                return Err("Longitud inesperada en audio planar".into());
            }
            let b0 = &planar[0..expected_len];
            let b1 = &planar[expected_len..expected_len * 2];
            let b2 = &planar[expected_len * 2..expected_len * 3];
            let b3 = &planar[expected_len * 3..expected_len * 4];
            let mut out = Vec::with_capacity(expected_len);
            for i in 0..expected_len {
                let z = (b0[i] as u32)
                    | ((b1[i] as u32) << 8)
                    | ((b2[i] as u32) << 16)
                    | ((b3[i] as u32) << 24);
                out.push(unzigzag_i32(z));
            }
            Ok(out)
        }
        _ => Err(format!("Etiqueta de audio desconocida: {tag}")),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn zigzag_es_exacto() {
        for v in [i16::MIN, -300, -1, 0, 1, 255, i16::MAX] {
            assert_eq!(unzigzag_i16(zigzag_i16(v)), v);
        }
        for v in [i32::MIN, -100_000, -1, 0, 1, 100_000, i32::MAX] {
            assert_eq!(unzigzag_i32(zigzag_i32(v)), v);
        }
    }

    #[test]
    fn roundtrip_compress_bytes_y_planos() {
        let mut data = Vec::new();
        for _ in 0..32 {
            data.extend_from_slice(b"SELLO_STICKER_TEST_0123456789___");
        }
        let c = compress_bytes(&data);
        assert!(c.len() < data.len());
        assert_eq!(decompress_bytes(&c).unwrap(), data);

        let plane: Vec<i16> = (0..512).map(|i| if i % 5 == 0 { (i % 9) as i16 - 4 } else { 0 }).collect();
        let cp = compress_i16_plane(&plane);
        assert_eq!(decompress_i16_plane(&cp, plane.len()).unwrap(), plane);
    }
}
