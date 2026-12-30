//! Visor nativo en consola para stickers `.sllo` (`sello view`).
//!
//! Renderiza cada fotograma en **streaming** (un solo fotograma en RAM a la vez)
//! usando caracteres de medio bloque Unicode (`▀`) con color ANSI TrueColor de 24 bits:
//! cada celda muestra **2 píxeles verticales** (color superior = foreground, inferior = background).
//! Las zonas transparentes (`alpha < 255`) se componen sobre un tablero de ajedrez oscuro
//! sutil para distinguir visualmente la transparencia en Termux.

use std::io::{self, Write};
use std::path::Path;
use std::thread;
use std::time::{Duration, Instant};

use crate::codec::decode_sticker_streaming;

/// Detecta el ancho disponible en columnas de terminal (útil en pantallas verticales de móvil).
fn detect_terminal_size() -> (usize, usize) {
    let cols = std::env::var("COLUMNS")
        .ok()
        .and_then(|v| v.parse::<usize>().ok())
        .filter(|&n| n >= 16)
        .unwrap_or(56);
    let rows = std::env::var("LINES")
        .ok()
        .and_then(|v| v.parse::<usize>().ok())
        .filter(|&n| n >= 10)
        .unwrap_or(28);
    (cols, rows)
}

/// Compone un píxel RGBA sobre un fondo de tablero oscuro para mostrar transparencia.
#[inline]
fn composite_checker(r: u8, g: u8, b: u8, a: u8, x: usize, y: usize) -> (u8, u8, u8) {
    if a == 255 {
        return (r, g, b);
    }
    let bg = if ((x / 4) + (y / 4)).is_multiple_of(2) {
        28u16
    } else {
        48u16
    };
    let alpha = a as u16;
    let inv = 255u16 - alpha;
    let cr = ((r as u16 * alpha + bg * inv) / 255) as u8;
    let cg = ((g as u16 * alpha + bg * inv) / 255) as u8;
    let cb = ((b as u16 * alpha + bg * inv) / 255) as u8;
    (cr, cg, cb)
}

/// Convierte un fotograma RGBA8 en una cadena ANSI TrueColor de medios bloques (`▀`).
pub fn render_frame_ansi(
    rgba: &[u8],
    src_w: usize,
    src_h: usize,
    target_cols: usize,
    target_rows_px: usize,
) -> String {
    let mut out = String::with_capacity(target_cols * target_rows_px * 16);
    let rows_px = target_rows_px - (target_rows_px % 2);
    let mut y_cell = 0usize;

    while y_cell + 1 < rows_px {
        let sy_top = (y_cell * src_h) / rows_px;
        let sy_bot = ((y_cell + 1) * src_h) / rows_px;

        for x_cell in 0..target_cols {
            let sx = (x_cell * src_w) / target_cols;
            let ti = (sy_top * src_w + sx) * 4;
            let bi = (sy_bot * src_w + sx) * 4;

            let (tr, tg, tb) = composite_checker(
                rgba[ti],
                rgba[ti + 1],
                rgba[ti + 2],
                rgba[ti + 3],
                sx,
                sy_top,
            );
            let (br, bg, bb) = composite_checker(
                rgba[bi],
                rgba[bi + 1],
                rgba[bi + 2],
                rgba[bi + 3],
                sx,
                sy_bot,
            );

            // `\x1b[38;2;...m` = píxel superior, `\x1b[48;2;...m` = píxel inferior.
            use std::fmt::Write as _;
            let _ = write!(out, "\x1b[38;2;{tr};{tg};{tb};48;2;{br};{bg};{bb}m▀");
        }
        out.push_str("\x1b[0m\n");
        y_cell += 2;
    }

    out
}

/// Reproduce un archivo `.sllo` directamente dentro de la terminal en streaming de baja RAM.
pub fn view_sticker(
    path: &Path,
    width_override: Option<usize>,
    loop_forever: bool,
    max_frames: Option<u32>,
) -> Result<(), String> {
    let (term_cols, term_rows) = detect_terminal_size();
    let max_cols = width_override.unwrap_or_else(|| term_cols.saturating_sub(2)).clamp(12, 160);
    let max_px_rows = term_rows.saturating_sub(4).max(8) * 2;

    let mut stdout = io::stdout();
    // Limpia pantalla y oculta cursor durante la reproducción.
    let _ = write!(stdout, "\x1b[2J\x1b[?25l");
    let _ = stdout.flush();

    let mut total_rendered = 0u32;
    let result = (|| -> Result<(), String> {
        loop {
            let mut next_frame_due = Instant::now();
            let mut loop_stopped_early = false;

            let header = decode_sticker_streaming(path, |frame_idx, rgba, hdr, is_key| {
                let src_w = hdr.width as usize;
                let src_h = hdr.height as usize;

                // Ajusta manteniendo proporción cuadrada/original en celdas de terminal (~2:1).
                let mut cols = max_cols.min(src_w);
                let mut px_rows = ((cols * src_h) / src_w.max(1)).max(2);
                if px_rows > max_px_rows {
                    px_rows = max_px_rows;
                    cols = ((px_rows * src_w) / src_h.max(1)).max(2);
                }

                let frame_str = render_frame_ansi(rgba, src_w, src_h, cols, px_rows);
                let frame_dur = Duration::from_secs_f64(hdr.fps_den as f64 / hdr.fps_num.max(1) as f64);

                let now = Instant::now();
                if next_frame_due > now {
                    thread::sleep(next_frame_due - now);
                }
                next_frame_due = Instant::now() + frame_dur;

                let mut out = io::stdout().lock();
                let _ = write!(out, "\x1b[H{frame_str}");
                let audio_tag = if hdr.audio_channels > 0 {
                    format!("audio {}Hz", hdr.audio_sample_rate)
                } else {
                    "sin audio".into()
                };
                let _ = write!(
                    out,
                    "\x1b[0mSello {} | {}x{} {:.0}fps | frame {}/{} {} | {} | Ctrl+C salir\x1b[K",
                    path.file_name()
                        .and_then(|n| n.to_str())
                        .unwrap_or("sticker.sllo"),
                    hdr.width,
                    hdr.height,
                    hdr.fps_display(),
                    frame_idx + 1,
                    hdr.frame_count,
                    if is_key { "[I]" } else { "[P]" },
                    audio_tag
                );
                let _ = out.flush();

                total_rendered += 1;
                if let Some(limit) = max_frames
                    && total_rendered >= limit
                {
                    loop_stopped_early = true;
                    return Ok(false);
                }
                Ok(true)
            })?;

            if loop_stopped_early || !loop_forever || header.frame_count <= 1 {
                break;
            }
        }
        Ok(())
    })();

    // Restaura siempre cursor y colores al salir.
    let _ = write!(stdout, "\x1b[0m\x1b[?25h\n");
    let _ = stdout.flush();
    result
}
