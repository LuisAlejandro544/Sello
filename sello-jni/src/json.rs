//! Utilidad mínima para serializar cadenas y reportes JSON sin dependencias adicionales.

/// Escapa caracteres especiales para incrustar un texto dentro de una cadena JSON.
pub fn escape(s: &str) -> String {
    let mut out = String::with_capacity(s.len() + 2);
    for ch in s.chars() {
        match ch {
            '"' => out.push_str("\\\""),
            '\\' => out.push_str("\\\\"),
            '\n' => out.push_str("\\n"),
            '\r' => out.push_str("\\r"),
            '\t' => out.push_str("\\t"),
            c if (c as u32) < 0x20 => out.push(' '),
            c => out.push(c),
        }
    }
    out
}

/// Formatea un valor `f64` evitando `NaN`/`Infinity` en JSON estándar.
/// Devuelve `-1.0` cuando el PSNR es infinito (`lossless` bit a bit exacto).
pub fn fmt_psnr_json(psnr: f64) -> String {
    if psnr.is_infinite() {
        "-1.0".to_string()
    } else if psnr.is_nan() {
        "0.0".to_string()
    } else {
        format!("{psnr:.4}")
    }
}
