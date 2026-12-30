//! Predictores espaciales 2D y cuantización de lazo cerrado (`near-lossless`).
//!
//! Cada fila de un plano puede elegir el predictor que minimice la energía residual:
//! - `None`: sin predicción (útil en datos aleatorios o planos de paleta)
//! - `Left`: vecino izquierdo `a`
//! - `Up`: vecino superior `b`
//! - `Average`: promedio entero `(a + b) >> 1`
//! - `Paeth`: predictor clásico de gradiente mínimo
//! - `Med`: *Median Edge Detector* (LOCO-I), excelente en bordes nítidos y video
//!
//! En modo `near-lossless` (`epsilon > 0`), el codificador cuantiza y reconstruye
//! inmediatamente `x̂` para que el predictor siempre vea el mismo valor que verá el
//! decodificador, garantizando cero deriva y cota estricta `|x - x̂| <= epsilon`.

/// Identificador del predictor espacial aplicado a una fila o plano.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[repr(u8)]
pub enum PredictorKind {
    None = 0,
    Left = 1,
    Up = 2,
    Average = 3,
    Paeth = 4,
    Med = 5,
}

impl PredictorKind {
    pub const ALL: [PredictorKind; 6] = [
        PredictorKind::None,
        PredictorKind::Left,
        PredictorKind::Up,
        PredictorKind::Average,
        PredictorKind::Paeth,
        PredictorKind::Med,
    ];

    pub fn from_u8(v: u8) -> Option<Self> {
        match v {
            0 => Some(Self::None),
            1 => Some(Self::Left),
            2 => Some(Self::Up),
            3 => Some(Self::Average),
            4 => Some(Self::Paeth),
            5 => Some(Self::Med),
            _ => None,
        }
    }
}

/// Calcula el valor predicho usando vecinos izquierdo (`a`), superior (`b`) y diagonal (`c`).
#[inline]
pub fn predict_sample(kind: PredictorKind, a: i16, b: i16, c: i16) -> i16 {
    match kind {
        PredictorKind::None => 0,
        PredictorKind::Left => a,
        PredictorKind::Up => b,
        PredictorKind::Average => (a + b) >> 1,
        PredictorKind::Paeth => {
            let p = a as i32 + b as i32 - c as i32;
            let pa = (p - a as i32).abs();
            let pb = (p - b as i32).abs();
            let pc = (p - c as i32).abs();
            if pa <= pb && pa <= pc {
                a
            } else if pb <= pc {
                b
            } else {
                c
            }
        }
        PredictorKind::Med => {
            let min_ab = a.min(b);
            let max_ab = a.max(b);
            if c >= max_ab {
                min_ab
            } else if c <= min_ab {
                max_ab
            } else {
                a + b - c
            }
        }
    }
}

/// Cuantiza un residuo entero en zona muerta con tolerancia máxima `epsilon`.
#[inline]
pub fn quantize_residual(residual: i16, epsilon: u8) -> i16 {
    if epsilon == 0 {
        return residual;
    }
    let eps = epsilon as i32;
    let step = 2 * eps + 1;
    let r = residual as i32;
    if r >= 0 {
        ((r + eps) / step) as i16
    } else {
        -((-r + eps) / step) as i16
    }
}

/// Descuantiza un residuo cuantizado devolviendo el desplazamiento entero exacto.
#[inline]
pub fn dequantize_residual(q: i16, epsilon: u8) -> i16 {
    if epsilon == 0 {
        return q;
    }
    let step = 2 * (epsilon as i32) + 1;
    (q as i32 * step) as i16
}

/// Predice y codifica un plano 2D eligiendo el mejor predictor por fila.
///
/// Devuelve `(filtros_por_fila, residuos, plano_reconstruido)`.
pub fn encode_plane_adaptive(
    plane: &[i16],
    width: usize,
    height: usize,
    epsilon: u8,
    min_val: i16,
    max_val: i16,
) -> (Vec<u8>, Vec<i16>, Vec<i16>) {
    let mut recon = vec![0i16; width * height];
    let mut filters = Vec::with_capacity(height);
    let mut residuals = Vec::with_capacity(width * height);

    let mut candidate_res = vec![0i16; width];
    let mut candidate_rec = vec![0i16; width];
    let mut best_res = vec![0i16; width];
    let mut best_rec = vec![0i16; width];

    for y in 0..height {
        let row_off = y * width;
        let mut best_kind = PredictorKind::None;
        let mut best_score = u64::MAX;

        // Evalúa todos los predictores en la fila usando los píxeles ya reconstruidos.
        for &kind in &PredictorKind::ALL {
            let mut score = 0u64;
            for x in 0..width {
                let a = if x > 0 { candidate_rec[x - 1] } else { 0 };
                let b = if y > 0 { recon[row_off - width + x] } else { 0 };
                let c = if x > 0 && y > 0 {
                    recon[row_off - width + x - 1]
                } else {
                    0
                };
                let pred = predict_sample(kind, a, b, c);
                let orig = plane[row_off + x];
                let q = quantize_residual(orig - pred, epsilon);
                let rec = (pred + dequantize_residual(q, epsilon)).clamp(min_val, max_val);
                candidate_res[x] = q;
                candidate_rec[x] = rec;
                score += q.unsigned_abs() as u64;
            }
            if score < best_score {
                best_score = score;
                best_kind = kind;
                best_res.copy_from_slice(&candidate_res);
                best_rec.copy_from_slice(&candidate_rec);
            }
        }

        filters.push(best_kind as u8);
        residuals.extend_from_slice(&best_res);
        recon[row_off..row_off + width].copy_from_slice(&best_rec);
    }

    (filters, residuals, recon)
}

/// Decodifica un plano 2D previamente codificado con `encode_plane_adaptive`.
pub fn decode_plane_adaptive(
    filters: &[u8],
    residuals: &[i16],
    width: usize,
    height: usize,
    epsilon: u8,
    min_val: i16,
    max_val: i16,
) -> Result<Vec<i16>, String> {
    if filters.len() != height || residuals.len() != width * height {
        return Err("Dimensiones inválidas al decodificar plano adaptativo".into());
    }

    let mut recon = vec![0i16; width * height];
    for y in 0..height {
        let kind = PredictorKind::from_u8(filters[y])
            .ok_or_else(|| format!("Predictor espacial desconocido: {}", filters[y]))?;
        let row_off = y * width;
        for x in 0..width {
            let a = if x > 0 { recon[row_off + x - 1] } else { 0 };
            let b = if y > 0 { recon[row_off - width + x] } else { 0 };
            let c = if x > 0 && y > 0 {
                recon[row_off - width + x - 1]
            } else {
                0
            };
            let pred = predict_sample(kind, a, b, c);
            let q = residuals[row_off + x];
            let rec = (pred + dequantize_residual(q, epsilon)).clamp(min_val, max_val);
            recon[row_off + x] = rec;
        }
    }

    Ok(recon)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn prediccion_adaptativa_lossless_es_exacta() {
        let w = 16;
        let h = 16;
        let mut plane = Vec::with_capacity(w * h);
        for y in 0..h {
            for x in 0..w {
                plane.push(((x * 13 + y * 7) % 256) as i16);
            }
        }
        let (filters, residuals, recon) = encode_plane_adaptive(&plane, w, h, 0, 0, 255);
        assert_eq!(recon, plane);
        let decoded = decode_plane_adaptive(&filters, &residuals, w, h, 0, 0, 255).unwrap();
        assert_eq!(decoded, plane);
    }

    #[test]
    fn prediccion_near_lossless_respeta_cota_epsilon() {
        let w = 24;
        let h = 18;
        let eps = 3u8;
        let mut plane = Vec::with_capacity(w * h);
        for y in 0..h {
            for x in 0..w {
                plane.push((((x * 37) ^ (y * 53)) % 256) as i16);
            }
        }
        let (filters, residuals, recon) = encode_plane_adaptive(&plane, w, h, eps, 0, 255);
        let decoded = decode_plane_adaptive(&filters, &residuals, w, h, eps, 0, 255).unwrap();
        assert_eq!(decoded, recon);
        for (&orig, &dec) in plane.iter().zip(decoded.iter()) {
            assert!((orig - dec).abs() <= eps as i16);
        }
    }
}
