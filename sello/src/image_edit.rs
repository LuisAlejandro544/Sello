//! Herramientas enteras de edición básica de imágenes para stickers estáticos en el CLI:
//! - Recorte rectangular validado (`crop_rgba`).
//! - Redimensionado proporcional bilineal entero (`resize_rgba_fit`).
//! - Superposición de texto estilo sticker con fuente bitmap `5×7` propia y borde oscuro
//!   para legibilidad sobre fotos (sin librerías externas ni punto flotante).

/// Opciones para renderizar texto sobre un fotograma `RGBA8`.
#[derive(Debug, Clone)]
pub struct TextOverlayOptions {
    pub text: String,
    /// Posición vertical: `top`, `center` o `bottom`.
    pub position: TextPosition,
    /// Escala entera de la fuente (`None` = cálculo automático según el ancho).
    pub scale: Option<usize>,
    /// Color principal `RGB`.
    pub color: [u8; 3],
    /// Color del contorno `RGB`.
    pub outline_color: [u8; 3],
}

/// Posición vertical soportada para el texto superpuesto.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TextPosition {
    Top,
    Center,
    Bottom,
}

/// Recorta un rectángulo exacto `(x, y, crop_w, crop_h)` de un buffer `RGBA8`.
pub fn crop_rgba(
    rgba: &[u8],
    src_w: usize,
    src_h: usize,
    x: usize,
    y: usize,
    crop_w: usize,
    crop_h: usize,
) -> Result<Vec<u8>, String> {
    let expected = src_w
        .checked_mul(src_h)
        .and_then(|v| v.checked_mul(4))
        .ok_or_else(|| "Desbordamiento de tamaño de imagen fuente".to_string())?;
    if rgba.len() != expected {
        return Err(format!(
            "Tamaño RGBA inesperado: {} bytes (esperados {expected})",
            rgba.len()
        ));
    }
    if crop_w == 0 || crop_h == 0 {
        return Err("El recorte debe tener ancho y alto mayores que 0".into());
    }
    let end_x = x
        .checked_add(crop_w)
        .ok_or_else(|| "Desbordamiento en coordenada X de recorte".to_string())?;
    let end_y = y
        .checked_add(crop_h)
        .ok_or_else(|| "Desbordamiento en coordenada Y de recorte".to_string())?;
    if end_x > src_w || end_y > src_h {
        return Err(format!(
            "El recorte ({x},{y},{crop_w}x{crop_h}) se sale de la imagen ({src_w}x{src_h})"
        ));
    }

    let mut out = Vec::with_capacity(crop_w * crop_h * 4);
    for row in 0..crop_h {
        let start = ((y + row) * src_w + x) * 4;
        out.extend_from_slice(&rgba[start..start + crop_w * 4]);
    }
    Ok(out)
}

/// Calcula dimensiones proporcionales que caben dentro de `max_side × max_side` (sin estirar).
pub fn fit_dimensions(src_w: usize, src_h: usize, max_side: usize) -> (usize, usize) {
    if src_w == 0 || src_h == 0 || max_side == 0 {
        return (1, 1);
    }
    if src_w <= max_side && src_h <= max_side {
        return (src_w, src_h);
    }
    if src_w >= src_h {
        let new_w = max_side;
        let new_h = ((src_h as u64 * max_side as u64 + (src_w as u64 / 2)) / src_w as u64)
            .max(1) as usize;
        (new_w, new_h.min(max_side))
    } else {
        let new_h = max_side;
        let new_w = ((src_w as u64 * max_side as u64 + (src_h as u64 / 2)) / src_h as u64)
            .max(1) as usize;
        (new_w.min(max_side), new_h)
    }
}

/// Redimensiona un buffer `RGBA8` usando interpolación bilineal 100 % entera.
pub fn resize_rgba_bilinear(
    rgba: &[u8],
    src_w: usize,
    src_h: usize,
    dst_w: usize,
    dst_h: usize,
) -> Vec<u8> {
    if src_w == dst_w && src_h == dst_h {
        return rgba.to_vec();
    }
    let mut out = vec![0u8; dst_w * dst_h * 4];
    for dy in 0..dst_h {
        // Coordenada fija Q8 (0..255) para interpolación exacta sin punto flotante.
        let sy_q8 = if dst_h > 1 {
            (dy as u64 * ((src_h - 1) as u64 * 256)) / (dst_h - 1) as u64
        } else {
            0
        };
        let y0 = (sy_q8 >> 8) as usize;
        let y1 = (y0 + 1).min(src_h - 1);
        let wy = (sy_q8 & 0xFF) as u64;
        let iwy = 256 - wy;

        for dx in 0..dst_w {
            let sx_q8 = if dst_w > 1 {
                (dx as u64 * ((src_w - 1) as u64 * 256)) / (dst_w - 1) as u64
            } else {
                0
            };
            let x0 = (sx_q8 >> 8) as usize;
            let x1 = (x0 + 1).min(src_w - 1);
            let wx = (sx_q8 & 0xFF) as u64;
            let iwx = 256 - wx;

            let p00 = (y0 * src_w + x0) * 4;
            let p01 = (y0 * src_w + x1) * 4;
            let p10 = (y1 * src_w + x0) * 4;
            let p11 = (y1 * src_w + x1) * 4;
            let dst_off = (dy * dst_w + dx) * 4;

            for c in 0..4 {
                let top = rgba[p00 + c] as u64 * iwx + rgba[p01 + c] as u64 * wx;
                let bot = rgba[p10 + c] as u64 * iwx + rgba[p11 + c] as u64 * wx;
                let val = (top * iwy + bot * wy + 32768) >> 16;
                out[dst_off + c] = val.min(255) as u8;
            }
        }
    }
    out
}

/// Normaliza caracteres comunes en español a ASCII imprimible para la fuente bitmap `5×7`.
fn normalize_char(ch: char) -> char {
    match ch {
        'á' | 'Á' | 'à' | 'À' | 'ä' | 'Ä' | 'â' | 'Â' => 'A',
        'é' | 'É' | 'è' | 'È' | 'ë' | 'Ë' | 'ê' | 'Ê' => 'E',
        'í' | 'Í' | 'ì' | 'Ì' | 'ï' | 'Ï' | 'î' | 'Î' => 'I',
        'ó' | 'Ó' | 'ò' | 'Ò' | 'ö' | 'Ö' | 'ô' | 'Ô' => 'O',
        'ú' | 'Ú' | 'ù' | 'Ù' | 'ü' | 'Ü' | 'û' | 'Û' => 'U',
        'ñ' | 'Ñ' => 'N',
        '¿' => '?',
        '¡' => '!',
        c => c.to_ascii_uppercase(),
    }
}

/// Devuelve el mapa de bits `5×7` (7 filas de 5 bits en los bits bajos) para cada carácter.
fn glyph_5x7(ch: char) -> [u8; 7] {
    match ch {
        'A' => [0b01110, 0b10001, 0b10001, 0b11111, 0b10001, 0b10001, 0b10001],
        'B' => [0b11110, 0b10001, 0b10001, 0b11110, 0b10001, 0b10001, 0b11110],
        'C' => [0b01110, 0b10001, 0b10000, 0b10000, 0b10000, 0b10001, 0b01110],
        'D' => [0b11100, 0b10010, 0b10001, 0b10001, 0b10001, 0b10010, 0b11100],
        'E' => [0b11111, 0b10000, 0b10000, 0b11110, 0b10000, 0b10000, 0b11111],
        'F' => [0b11111, 0b10000, 0b10000, 0b11110, 0b10000, 0b10000, 0b10000],
        'G' => [0b01110, 0b10001, 0b10000, 0b10111, 0b10001, 0b10001, 0b01110],
        'H' => [0b10001, 0b10001, 0b10001, 0b11111, 0b10001, 0b10001, 0b10001],
        'I' => [0b11111, 0b00100, 0b00100, 0b00100, 0b00100, 0b00100, 0b11111],
        'J' => [0b00111, 0b00010, 0b00010, 0b00010, 0b10010, 0b10010, 0b01100],
        'K' => [0b10001, 0b10010, 0b10100, 0b11000, 0b10100, 0b10010, 0b10001],
        'L' => [0b10000, 0b10000, 0b10000, 0b10000, 0b10000, 0b10000, 0b11111],
        'M' => [0b10001, 0b11011, 0b10101, 0b10101, 0b10001, 0b10001, 0b10001],
        'N' => [0b10001, 0b11001, 0b10101, 0b10011, 0b10001, 0b10001, 0b10001],
        'O' => [0b01110, 0b10001, 0b10001, 0b10001, 0b10001, 0b10001, 0b01110],
        'P' => [0b11110, 0b10001, 0b10001, 0b11110, 0b10000, 0b10000, 0b10000],
        'Q' => [0b01110, 0b10001, 0b10001, 0b10001, 0b10101, 0b10010, 0b01101],
        'R' => [0b11110, 0b10001, 0b10001, 0b11110, 0b10100, 0b10010, 0b10001],
        'S' => [0b01111, 0b10000, 0b10000, 0b01110, 0b00001, 0b00001, 0b11110],
        'T' => [0b11111, 0b00100, 0b00100, 0b00100, 0b00100, 0b00100, 0b00100],
        'U' => [0b10001, 0b10001, 0b10001, 0b10001, 0b10001, 0b10001, 0b01110],
        'V' => [0b10001, 0b10001, 0b10001, 0b10001, 0b10001, 0b01010, 0b00100],
        'W' => [0b10001, 0b10001, 0b10001, 0b10101, 0b10101, 0b11011, 0b10001],
        'X' => [0b10001, 0b10001, 0b01010, 0b00100, 0b01010, 0b10001, 0b10001],
        'Y' => [0b10001, 0b10001, 0b01010, 0b00100, 0b00100, 0b00100, 0b00100],
        'Z' => [0b11111, 0b00001, 0b00010, 0b00100, 0b01000, 0b10000, 0b11111],
        '0' => [0b01110, 0b10001, 0b10011, 0b10101, 0b11001, 0b10001, 0b01110],
        '1' => [0b00100, 0b01100, 0b00100, 0b00100, 0b00100, 0b00100, 0b01110],
        '2' => [0b01110, 0b10001, 0b00001, 0b00110, 0b01000, 0b10000, 0b11111],
        '3' => [0b11110, 0b00001, 0b00001, 0b01110, 0b00001, 0b00001, 0b11110],
        '4' => [0b00010, 0b00110, 0b01010, 0b10010, 0b11111, 0b00010, 0b00010],
        '5' => [0b11111, 0b10000, 0b10000, 0b11110, 0b00001, 0b00001, 0b11110],
        '6' => [0b01110, 0b10000, 0b10000, 0b11110, 0b10001, 0b10001, 0b01110],
        '7' => [0b11111, 0b00001, 0b00010, 0b00100, 0b01000, 0b01000, 0b01000],
        '8' => [0b01110, 0b10001, 0b10001, 0b01110, 0b10001, 0b10001, 0b01110],
        '9' => [0b01110, 0b10001, 0b10001, 0b01111, 0b00001, 0b00001, 0b01110],
        '!' => [0b00100, 0b00100, 0b00100, 0b00100, 0b00100, 0b00000, 0b00100],
        '?' => [0b01110, 0b10001, 0b00010, 0b00100, 0b00100, 0b00000, 0b00100],
        '.' => [0b00000, 0b00000, 0b00000, 0b00000, 0b00000, 0b01100, 0b01100],
        ',' => [0b00000, 0b00000, 0b00000, 0b00000, 0b00100, 0b00100, 0b01000],
        ':' => [0b00000, 0b01100, 0b01100, 0b00000, 0b01100, 0b01100, 0b00000],
        ';' => [0b00000, 0b00100, 0b00100, 0b00000, 0b00100, 0b00100, 0b01000],
        '-' => [0b00000, 0b00000, 0b00000, 0b11111, 0b00000, 0b00000, 0b00000],
        '_' => [0b00000, 0b00000, 0b00000, 0b00000, 0b00000, 0b00000, 0b11111],
        '+' => [0b00000, 0b00100, 0b00100, 0b11111, 0b00100, 0b00100, 0b00000],
        '=' => [0b00000, 0b00000, 0b11111, 0b00000, 0b11111, 0b00000, 0b00000],
        '/' => [0b00001, 0b00010, 0b00100, 0b00100, 0b01000, 0b10000, 0b00000],
        '(' => [0b00010, 0b00100, 0b01000, 0b01000, 0b01000, 0b00100, 0b00010],
        ')' => [0b01000, 0b00100, 0b00010, 0b00010, 0b00010, 0b00100, 0b01000],
        '[' => [0b01110, 0b01000, 0b01000, 0b01000, 0b01000, 0b01000, 0b01110],
        ']' => [0b01110, 0b00010, 0b00010, 0b00010, 0b00010, 0b00010, 0b01110],
        '#' => [0b01010, 0b11111, 0b01010, 0b01010, 0b11111, 0b01010, 0b00000],
        '*' => [0b00000, 0b10101, 0b01110, 0b11111, 0b01110, 0b10101, 0b00000],
        '\'' => [0b00100, 0b00100, 0b01000, 0b00000, 0b00000, 0b00000, 0b00000],
        '"' => [0b01010, 0b01010, 0b00000, 0b00000, 0b00000, 0b00000, 0b00000],
        '%' => [0b11001, 0b11010, 0b00100, 0b00100, 0b01011, 0b10011, 0b00000],
        ' ' => [0b00000; 7],
        _ => [0b11111, 0b10001, 0b10001, 0b10001, 0b10001, 0b10001, 0b11111],
    }
}

/// Divide el texto en líneas respetando saltos explícitos `\n` y el ancho máximo disponible.
fn wrap_text(text: &str, max_chars: usize) -> Vec<Vec<char>> {
    let max_c = max_chars.max(1);
    let mut lines = Vec::new();
    for raw_line in text.split("\\n").flat_map(|s| s.split('\n')) {
        let mut current: Vec<char> = Vec::new();
        for word in raw_line.split_whitespace() {
            let word_chars: Vec<char> = word.chars().map(normalize_char).collect();
            if current.is_empty() {
                for chunk in word_chars.chunks(max_c) {
                    if !current.is_empty() {
                        lines.push(std::mem::take(&mut current));
                    }
                    current.extend_from_slice(chunk);
                }
            } else if current.len() + 1 + word_chars.len() <= max_c {
                current.push(' ');
                current.extend_from_slice(&word_chars);
            } else {
                lines.push(std::mem::take(&mut current));
                for chunk in word_chars.chunks(max_c) {
                    if !current.is_empty() {
                        lines.push(std::mem::take(&mut current));
                    }
                    current.extend_from_slice(chunk);
                }
            }
        }
        if !current.is_empty() {
            lines.push(current);
        }
    }
    lines
}

#[inline]
fn set_pixel(rgba: &mut [u8], width: usize, height: usize, x: i32, y: i32, rgb: [u8; 3]) {
    if x < 0 || y < 0 || x as usize >= width || y as usize >= height {
        return;
    }
    let off = (y as usize * width + x as usize) * 4;
    rgba[off] = rgb[0];
    rgba[off + 1] = rgb[1];
    rgba[off + 2] = rgb[2];
    rgba[off + 3] = 255;
}

/// Dibuja texto estilo sticker (relleno + borde sólido) sobre un fotograma `RGBA8`.
pub fn draw_text_overlay(rgba: &mut [u8], width: usize, height: usize, opts: &TextOverlayOptions) {
    if opts.text.trim().is_empty() || width < 8 || height < 8 {
        return;
    }

    let scale = opts
        .scale
        .unwrap_or_else(|| (width / 96).clamp(2, 6))
        .clamp(1, 12);
    let char_advance = 6 * scale;
    let line_height = 9 * scale;
    let margin_x = (width / 20).max(4);
    let max_chars = ((width.saturating_sub(margin_x * 2)) / char_advance).max(1);

    let lines = wrap_text(&opts.text, max_chars);
    if lines.is_empty() {
        return;
    }

    let total_h = lines.len() * line_height - 2 * scale;
    let margin_y = (height / 18).max(4);
    let start_y = match opts.position {
        TextPosition::Top => margin_y as i32,
        TextPosition::Center => ((height.saturating_sub(total_h)) / 2) as i32,
        TextPosition::Bottom => (height.saturating_sub(total_h + margin_y)) as i32,
    };

    let border = (scale / 2).max(1) as i32;

    // Primera pasada: contorno sólido para que el texto sea legible sobre cualquier fondo.
    for (li, line) in lines.iter().enumerate() {
        let line_w = line.len() * char_advance - scale;
        let start_x = ((width.saturating_sub(line_w)) / 2) as i32;
        let base_y = start_y + (li * line_height) as i32;

        for (ci, &ch) in line.iter().enumerate() {
            let glyph = glyph_5x7(ch);
            let gx = start_x + (ci * char_advance) as i32;
            for (gr, &bits) in glyph.iter().enumerate() {
                for gc in 0..5usize {
                    if (bits & (1 << (4 - gc))) == 0 {
                        continue;
                    }
                    let px = gx + (gc * scale) as i32;
                    let py = base_y + (gr * scale) as i32;
                    for oy in -border..(scale as i32 + border) {
                        for ox in -border..(scale as i32 + border) {
                            set_pixel(rgba, width, height, px + ox, py + oy, opts.outline_color);
                        }
                    }
                }
            }
        }
    }

    // Segunda pasada: relleno principal del texto.
    for (li, line) in lines.iter().enumerate() {
        let line_w = line.len() * char_advance - scale;
        let start_x = ((width.saturating_sub(line_w)) / 2) as i32;
        let base_y = start_y + (li * line_height) as i32;

        for (ci, &ch) in line.iter().enumerate() {
            let glyph = glyph_5x7(ch);
            let gx = start_x + (ci * char_advance) as i32;
            for (gr, &bits) in glyph.iter().enumerate() {
                for gc in 0..5usize {
                    if (bits & (1 << (4 - gc))) == 0 {
                        continue;
                    }
                    let px = gx + (gc * scale) as i32;
                    let py = base_y + (gr * scale) as i32;
                    for oy in 0..scale as i32 {
                        for ox in 0..scale as i32 {
                            set_pixel(rgba, width, height, px + ox, py + oy, opts.color);
                        }
                    }
                }
            }
        }
    }
}

/// Parsea una cadena `X,Y,W,H` usada por `--crop`.
pub fn parse_crop_arg(spec: &str) -> Result<(usize, usize, usize, usize), String> {
    let parts: Vec<&str> = spec.split(',').map(|s| s.trim()).collect();
    if parts.len() != 4 {
        return Err("Formato inválido para --crop. Usa X,Y,W,H (ejemplo: 100,50,512,512)".into());
    }
    let parse_u = |s: &str, name: &str| -> Result<usize, String> {
        s.parse::<usize>()
            .map_err(|_| format!("Valor inválido para {name} en --crop: '{s}'"))
    };
    let x = parse_u(parts[0], "X")?;
    let y = parse_u(parts[1], "Y")?;
    let w = parse_u(parts[2], "W")?;
    let h = parse_u(parts[3], "H")?;
    if w == 0 || h == 0 {
        return Err("El ancho y alto en --crop deben ser mayores que 0".into());
    }
    Ok((x, y, w, h))
}

/// Parsea un color `R,G,B` en rango `0..=255`.
pub fn parse_rgb_arg(spec: &str) -> Result<[u8; 3], String> {
    let parts: Vec<&str> = spec.split(',').map(|s| s.trim()).collect();
    if parts.len() != 3 {
        return Err("Formato inválido de color. Usa R,G,B (ejemplo: 255,255,255)".into());
    }
    let mut rgb = [0u8; 3];
    for i in 0..3 {
        rgb[i] = parts[i]
            .parse::<u8>()
            .map_err(|_| format!("Componente de color inválido (0..=255): '{}'", parts[i]))?;
    }
    Ok(rgb)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn recorte_exacto_y_validacion_limites() {
        let mut img = vec![0u8; 4 * 4 * 4];
        // Marca píxel (2, 1) en rojo opaco.
        let off = (1 * 4 + 2) * 4;
        img[off..off + 4].copy_from_slice(&[255, 0, 0, 255]);

        let cropped = crop_rgba(&img, 4, 4, 1, 1, 2, 2).unwrap();
        assert_eq!(cropped.len(), 2 * 2 * 4);
        assert_eq!(&cropped[4..8], &[255, 0, 0, 255]);

        assert!(crop_rgba(&img, 4, 4, 3, 1, 2, 2).is_err());
        assert!(crop_rgba(&img, 4, 4, 0, 0, 0, 2).is_err());
    }

    #[test]
    fn redimensionado_proporcional_y_texto_escriben_pixeles() {
        assert_eq!(fit_dimensions(1000, 500, 512), (512, 256));
        assert_eq!(fit_dimensions(400, 800, 512), (256, 512));
        assert_eq!(fit_dimensions(300, 200, 512), (300, 200));

        let mut img = vec![20u8; 128 * 128 * 4];
        let before = img.clone();
        draw_text_overlay(
            &mut img,
            128,
            128,
            &TextOverlayOptions {
                text: "HOLA!".into(),
                position: TextPosition::Bottom,
                scale: Some(2),
                color: [255, 255, 255],
                outline_color: [0, 0, 0],
            },
        );
        assert_ne!(img, before);
        assert!(img.chunks_exact(4).any(|p| p == [255, 255, 255, 255]));
    }
}
