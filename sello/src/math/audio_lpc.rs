//! Códec matemático de audio entero sin pérdida para el formato Sello.
//!
//! Flujo de codificación por bloque de muestras PCM16:
//! 1. Si el audio es estéreo, aplica lifting **Mid/Side** exactamente reversible.
//! 2. Evalúa predictores lineales enteros de orden `0..=3` y escoge el de menor energía.
//! 3. Devuelve los residuos en `i32` para evitar cualquier desbordamiento incluso con
//!    saltos extremos de `-32768` a `+32767`.

/// Lifting Mid/Side exacto bit a bit para estéreo PCM16.
///
/// `s = l - r`
/// `m = r + (s >> 1)`
#[inline]
pub fn stereo_to_mid_side(l: i16, r: i16) -> (i32, i32) {
    let li = l as i32;
    let ri = r as i32;
    let s = li - ri;
    let m = ri + (s >> 1);
    (m, s)
}

/// Inversa exacta bit a bit del lifting Mid/Side.
#[inline]
pub fn mid_side_to_stereo(m: i32, s: i32) -> (i16, i16) {
    let r = m - (s >> 1);
    let l = r + s;
    (l as i16, r as i16)
}

/// Calcula el predictor lineal entero de orden `order` (`0..=3`) en la posición `i`.
#[inline]
pub fn predict_audio_sample(samples: &[i32], i: usize, order: u8) -> i32 {
    match order {
        0 => 0,
        1 => {
            if i >= 1 {
                samples[i - 1]
            } else {
                0
            }
        }
        2 => {
            if i >= 2 {
                2 * samples[i - 1] - samples[i - 2]
            } else if i == 1 {
                samples[0]
            } else {
                0
            }
        }
        3 => {
            if i >= 3 {
                3 * samples[i - 1] - 3 * samples[i - 2] + samples[i - 3]
            } else if i == 2 {
                2 * samples[1] - samples[0]
            } else if i == 1 {
                samples[0]
            } else {
                0
            }
        }
        _ => 0,
    }
}

/// Selecciona el mejor orden LPC (`0..=3`) y calcula los residuos exactos de un canal.
pub fn encode_audio_channel(samples: &[i32]) -> (u8, Vec<i32>) {
    let mut best_order = 0u8;
    let mut best_score = u64::MAX;
    let mut best_residuals = Vec::with_capacity(samples.len());
    let mut current = Vec::with_capacity(samples.len());

    for order in 0u8..=3 {
        current.clear();
        let mut score = 0u64;
        for (i, &val) in samples.iter().enumerate() {
            let r = val - predict_audio_sample(samples, i, order);
            score += r.unsigned_abs() as u64;
            current.push(r);
        }
        if score < best_score {
            best_score = score;
            best_order = order;
            best_residuals.clear();
            best_residuals.extend_from_slice(&current);
        }
    }

    (best_order, best_residuals)
}

/// Reconstruye exactamente un canal de audio a partir de `order` y sus residuos.
pub fn decode_audio_channel(order: u8, residuals: &[i32]) -> Result<Vec<i32>, String> {
    if order > 3 {
        return Err(format!("Orden de predictor de audio inválido: {order}"));
    }
    let mut out = Vec::with_capacity(residuals.len());
    for (i, &res) in residuals.iter().enumerate() {
        let pred = predict_audio_sample(&out, i, order);
        out.push(pred + res);
    }
    Ok(out)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn mid_side_es_exacto_en_extremos_pcm16() {
        let casos = [
            (i16::MIN, i16::MAX),
            (i16::MAX, i16::MIN),
            (0, 0),
            (-3, 4),
            (12345, -23456),
            (-32768, -32768),
            (32767, 32767),
        ];
        for (l, r) in casos {
            let (m, s) = stereo_to_mid_side(l, r);
            assert_eq!(mid_side_to_stereo(m, s), (l, r));
        }
    }

    #[test]
    fn predictor_lpc_reconstruye_onda_exacta() {
        let onda: Vec<i32> = (0..256)
            .map(|i| (((i * i) % 1000) as i32) - 500)
            .collect();
        let (order, res) = encode_audio_channel(&onda);
        let back = decode_audio_channel(order, &res).unwrap();
        assert_eq!(back, onda);
    }
}
