//! Cálculo de métricas exactas de fidelidad entre entrada original y salida decodificada.
//!
//! Incluye error máximo (`MaxError`), error absoluto medio (`MAE`), relación señal-ruido
//! pico (`PSNR`) y verificación booleana bit a bit para video RGBA y audio PCM16.

/// Informe cuantitativo de fidelidad visual y sonora.
#[derive(Debug, Clone)]
pub struct QualityReport {
    pub bit_exact: bool,
    pub max_error: u8,
    pub mae: f64,
    pub psnr_db: f64,
}

/// Compara dos secuencias de fotogramas `RGBA8` píxel por píxel y canal por canal.
pub fn compare_frames_rgba(orig: &[Vec<u8>], decoded: &[Vec<u8>]) -> Result<QualityReport, String> {
    if orig.len() != decoded.len() {
        return Err("Cantidad distinta de fotogramas al calcular métricas".into());
    }
    let mut sum_abs = 0u64;
    let mut sum_sq = 0u128;
    let mut total_samples = 0u64;
    let mut max_error = 0u8;

    for (f_idx, (a, b)) in orig.iter().zip(decoded.iter()).enumerate() {
        if a.len() != b.len() {
            return Err(format!("Tamaño distinto en el fotograma {f_idx}"));
        }
        for (&va, &vb) in a.iter().zip(b.iter()) {
            let d = va.abs_diff(vb);
            if d > max_error {
                max_error = d;
            }
            sum_abs += d as u64;
            sum_sq += (d as u128) * (d as u128);
            total_samples += 1;
        }
    }

    if total_samples == 0 {
        return Err("No hay muestras para comparar".into());
    }

    let mae = sum_abs as f64 / total_samples as f64;
    let mse = sum_sq as f64 / total_samples as f64;
    let psnr_db = if mse == 0.0 {
        f64::INFINITY
    } else {
        10.0 * ((255.0 * 255.0) / mse).log10()
    };

    Ok(QualityReport {
        bit_exact: max_error == 0,
        max_error,
        mae,
        psnr_db,
    })
}

/// Compara dos pistas de audio PCM16 y devuelve `(bit_exact, max_error)`.
pub fn compare_audio_pcm16(orig: &[i16], decoded: &[i16]) -> Result<(bool, i32), String> {
    if orig.len() != decoded.len() {
        return Err(format!(
            "Longitud de audio distinta: original={}, decodificado={}",
            orig.len(),
            decoded.len()
        ));
    }
    let mut max_err = 0i32;
    for (&a, &b) in orig.iter().zip(decoded.iter()) {
        let d = (a as i32 - b as i32).abs();
        if d > max_err {
            max_err = d;
        }
    }
    Ok((max_err == 0, max_err))
}
