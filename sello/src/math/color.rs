//! Transformada reversible de color `YCoCg-R` y utilidades para canal alpha.
//!
//! `YCoCg-R` separa la luminancia (`Y`) de las diferencias cromáticas (`Co`, `Cg`)
//! usando únicamente sumas, restas y desplazamientos de bits. A diferencia de YCbCr
//! tradicional, su inversa es **exacta bit a bit** para todo RGB de 8 bits.

/// Transforma un píxel RGB8 a componentes enteros exactos `(Y, Co, Cg)`.
///
/// Rangos de salida garantizados:
/// - `Y`: `0..=255`
/// - `Co`: `-255..=255`
/// - `Cg`: `-255..=255`
#[inline]
pub fn rgb_to_ycocg_r(r: u8, g: u8, b: u8) -> (i16, i16, i16) {
    let r = r as i16;
    let g = g as i16;
    let b = b as i16;

    // Lifting reversible: el desplazamiento aritmético `>> 1` trunca hacia -∞
    // en enteros con signo en Rust, preservando la paridad exacta al invertir.
    let co = r - b;
    let t = b + (co >> 1);
    let cg = g - t;
    let y = t + (cg >> 1);
    (y, co, cg)
}

/// Revierte exactamente `(Y, Co, Cg)` a `(R, G, B)`.
///
/// En modo sin pérdida recupera los valores originales idénticos; el `clamp`
/// solo protege desbordamientos si en un futuro se cuantiza en este dominio.
#[inline]
pub fn ycocg_r_to_rgb(y: i16, co: i16, cg: i16) -> (u8, u8, u8) {
    let t = y - (cg >> 1);
    let g = cg + t;
    let b = t - (co >> 1);
    let r = b + co;
    (
        r.clamp(0, 255) as u8,
        g.clamp(0, 255) as u8,
        b.clamp(0, 255) as u8,
    )
}

/// Convierte un fotograma `RGBA8` intercalado en 4 planos independientes `(Y, Co, Cg, A)`.
pub fn rgba_to_ycocg_planes(rgba: &[u8]) -> (Vec<i16>, Vec<i16>, Vec<i16>, Vec<i16>) {
    let pixels = rgba.len() / 4;
    let mut y_plane = Vec::with_capacity(pixels);
    let mut co_plane = Vec::with_capacity(pixels);
    let mut cg_plane = Vec::with_capacity(pixels);
    let mut a_plane = Vec::with_capacity(pixels);

    for px in rgba.chunks_exact(4) {
        let (y, co, cg) = rgb_to_ycocg_r(px[0], px[1], px[2]);
        y_plane.push(y);
        co_plane.push(co);
        cg_plane.push(cg);
        a_plane.push(px[3] as i16);
    }

    (y_plane, co_plane, cg_plane, a_plane)
}

/// Reconstruye un fotograma `RGBA8` intercalado a partir de 4 planos `(Y, Co, Cg, A)`.
pub fn ycocg_planes_to_rgba(
    y_plane: &[i16],
    co_plane: &[i16],
    cg_plane: &[i16],
    a_plane: &[i16],
) -> Vec<u8> {
    let pixels = y_plane.len();
    let mut rgba = Vec::with_capacity(pixels * 4);

    for i in 0..pixels {
        let (r, g, b) = ycocg_r_to_rgb(y_plane[i], co_plane[i], cg_plane[i]);
        rgba.push(r);
        rgba.push(g);
        rgba.push(b);
        rgba.push(a_plane[i].clamp(0, 255) as u8);
    }

    rgba
}

/// Limpia los valores RGB ocultos donde `alpha == 0`.
///
/// Esto NO cambia el aspecto visual del sticker, pero elimina ruido invisible
/// en el fondo transparente para reducir drásticamente el tamaño final.
pub fn clean_transparent_rgb(rgba: &mut [u8]) {
    for px in rgba.chunks_exact_mut(4) {
        if px[3] == 0 {
            px[0] = 0;
            px[1] = 0;
            px[2] = 0;
        }
    }
}

/// Separa un fotograma `RGBA8` en 4 planos directos `(R, G, B, A)`.
/// Se emplea en modo `near-lossless` para acotar el error exacto por canal RGB.
pub fn rgba_to_direct_planes(rgba: &[u8]) -> [Vec<i16>; 4] {
    let pixels = rgba.len() / 4;
    let mut r = Vec::with_capacity(pixels);
    let mut g = Vec::with_capacity(pixels);
    let mut b = Vec::with_capacity(pixels);
    let mut a = Vec::with_capacity(pixels);

    for px in rgba.chunks_exact(4) {
        r.push(px[0] as i16);
        g.push(px[1] as i16);
        b.push(px[2] as i16);
        a.push(px[3] as i16);
    }

    [r, g, b, a]
}

/// Reconstruye un fotograma `RGBA8` a partir de 4 planos directos `(R, G, B, A)`.
pub fn direct_planes_to_rgba(planes: &[Vec<i16>; 4]) -> Vec<u8> {
    let pixels = planes[0].len();
    let mut rgba = Vec::with_capacity(pixels * 4);
    for i in 0..pixels {
        rgba.push(planes[0][i].clamp(0, 255) as u8);
        rgba.push(planes[1][i].clamp(0, 255) as u8);
        rgba.push(planes[2][i].clamp(0, 255) as u8);
        rgba.push(planes[3][i].clamp(0, 255) as u8);
    }
    rgba
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn ycocg_r_es_exactamente_reversible() {
        // Muestrea todo el cubo RGB en pasos compactos + extremos críticos.
        let extremos = [0u8, 1, 2, 127, 128, 254, 255];
        for &r in &extremos {
            for &g in &extremos {
                for &b in &extremos {
                    let (y, co, cg) = rgb_to_ycocg_r(r, g, b);
                    let (rr, gg, bb) = ycocg_r_to_rgb(y, co, cg);
                    assert_eq!((rr, gg, bb), (r, g, b));
                }
            }
        }
    }

    #[test]
    fn clean_alpha_solo_borra_pixeles_invisibles() {
        let mut buf = vec![120, 45, 200, 0, 10, 20, 30, 1, 50, 60, 70, 255];
        clean_transparent_rgb(&mut buf);
        assert_eq!(buf, vec![0, 0, 0, 0, 10, 20, 30, 1, 50, 60, 70, 255]);
    }
}
