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

/// Calcula el paso de cuantización entero para el modo de audio lossy propio.
///
/// `quality = 100` devuelve `1` (sin pérdida). Valores menores incrementan el paso
/// cuadráticamente en enteros; el canal `Side` usa el doble de paso para ahorrar bits.
#[inline]
pub fn audio_quant_step(quality: u8, is_side: bool) -> i32 {
    let q = quality.clamp(1, 100) as i32;
    let u = 100 - q;
    let base = 1 + (u * u) / 10;
    if is_side { base * 2 } else { base }
}

/// División entera con redondeo simétrico al entero más cercano.
#[inline]
fn div_round_i64(val: i64, divisor: i64) -> i64 {
    let half = divisor / 2;
    if val >= 0 {
        (val + half) / divisor
    } else {
        (val - half) / divisor
    }
}

/// Codifica un canal de audio usando LPC de lazo cerrado cuantizado (`q_step >= 1`).
///
/// El codificador reconstruye las mismas muestras cuantizadas que el decodificador para
/// evitar deriva acumulada (*drift*) entre muestras consecutivas.
pub fn encode_audio_channel_lossy(samples: &[i32], q_step: i32) -> (u8, Vec<i32>) {
    let step = q_step.max(1);
    if step == 1 {
        return encode_audio_channel(samples);
    }

    let step64 = step as i64;
    let mut best_order = 0u8;
    let mut best_score = u64::MAX;
    let mut best_q = Vec::with_capacity(samples.len());
    let mut current_q = Vec::with_capacity(samples.len());
    let mut recon = Vec::with_capacity(samples.len());

    for order in 0u8..=3 {
        current_q.clear();
        recon.clear();
        let mut score = 0u64;
        for (i, &val) in samples.iter().enumerate() {
            let pred = predict_audio_sample(&recon, i, order) as i64;
            let err = val as i64 - pred;
            let q = div_round_i64(err, step64);
            // Rango seguro para canales mono, Mid y Side (l - r cabe en -65535..=65535).
            let rec = (pred + q * step64).clamp(-65_535, 65_535) as i32;
            score += q.unsigned_abs();
            current_q.push(q as i32);
            recon.push(rec);
        }
        if score < best_score {
            best_score = score;
            best_order = order;
            best_q.clear();
            best_q.extend_from_slice(&current_q);
        }
    }

    (best_order, best_q)
}

/// Reconstruye un canal de audio cuantizado a partir de `order`, residuos `q` y `q_step`.
pub fn decode_audio_channel_lossy(
    order: u8,
    q_residuals: &[i32],
    q_step: i32,
) -> Result<Vec<i32>, String> {
    if order > 3 {
        return Err(format!("Orden de predictor de audio inválido: {order}"));
    }
    if q_step < 1 {
        return Err(format!("Paso de cuantización de audio inválido: {q_step}"));
    }
    let step64 = q_step as i64;
    let mut out = Vec::with_capacity(q_residuals.len());
    for (i, &q) in q_residuals.iter().enumerate() {
        let pred = predict_audio_sample(&out, i, order) as i64;
        let rec = (pred + (q as i64) * step64).clamp(-65_535, 65_535) as i32;
        out.push(rec);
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

    #[test]
    fn audio_lossy_mantiene_error_acotado_por_paso() {
        let onda: Vec<i32> = (0..256)
            .map(|i| ((i * 213) % 12000) as i32 - 6000)
            .collect();
        let step = audio_quant_step(50, false);
        let (order, q_res) = encode_audio_channel_lossy(&onda, step);
        let back = decode_audio_channel_lossy(order, &q_res, step).unwrap();
        for (&orig, &rec) in onda.iter().zip(back.iter()) {
            assert!(
                (orig - rec).abs() <= step,
                "Error de audio {} superó paso {step}",
                (orig - rec).abs()
            );
        }
    }
}
