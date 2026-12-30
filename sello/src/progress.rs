//! Indicador de progreso en vivo para consola (Termux, Linux, Windows, macOS).
//!
//! Muestra barra ASCII/Unicode, porcentaje, fotograma actual, velocidad real en FPS,
//! tiempo estimado restante (ETA) y tamaño acumulado del archivo `.sllo` en `stderr`
//! para no interferir con tuberías de salida estándar.

use std::io::{self, Write};
use std::time::Instant;

/// Barra de progreso incremental con límite de refresco para no frenar la codificación.
pub struct ProgressBar {
    label: String,
    total_frames: Option<u32>,
    started_at: Instant,
    last_draw: Instant,
    done_frames: u32,
}

impl ProgressBar {
    /// Crea una nueva barra de progreso. Si `total_frames` es `None`, muestra progreso abierto.
    pub fn new(label: impl Into<String>, total_frames: Option<u32>) -> Self {
        let now = Instant::now();
        Self {
            label: label.into(),
            total_frames,
            started_at: now,
            last_draw: now,
            done_frames: 0,
        }
    }

    /// Actualiza el contador y redibuja en la misma línea si corresponde.
    pub fn update(&mut self, done_frames: u32, written_bytes: u64, force: bool) {
        self.done_frames = done_frames;
        let since_draw = self.last_draw.elapsed().as_millis();
        if !force && since_draw < 80 && Some(done_frames) != self.total_frames {
            return;
        }
        self.last_draw = Instant::now();

        let elapsed = self.started_at.elapsed().as_secs_f64().max(0.001);
        let fps = done_frames as f64 / elapsed;
        let size_str = format_bytes(written_bytes);

        let mut stderr = io::stderr().lock();
        if let Some(total) = self.total_frames.filter(|&t| t > 0) {
            let ratio = (done_frames as f64 / total as f64).clamp(0.0, 1.0);
            let width = 18usize;
            let filled = (ratio * width as f64).round() as usize;
            let bar: String = (0..width)
                .map(|i| if i < filled { '#' } else { '-' })
                .collect();
            let pct = (ratio * 100.0).round() as u32;
            let remaining = total.saturating_sub(done_frames) as f64;
            let eta_secs = if fps > 0.05 { remaining / fps } else { 0.0 };
            let _ = write!(
                stderr,
                "\r{} [{}] {:>3}% | {}/{} | {:.1} fps | ETA {:.0}s | {}   ",
                self.label, bar, pct, done_frames, total, fps, eta_secs, size_str
            );
        } else {
            let _ = write!(
                stderr,
                "\r{} | {} frames | {:.1} fps | {}   ",
                self.label, done_frames, fps, size_str
            );
        }
        let _ = stderr.flush();
    }

    /// Cierra la línea de progreso imprimiendo el resumen final.
    pub fn finish(&mut self, written_bytes: u64) {
        self.update(self.done_frames, written_bytes, true);
        let mut stderr = io::stderr().lock();
        let _ = writeln!(stderr);
        let _ = stderr.flush();
    }
}

/// Formatea un tamaño en bytes a B / KB / MB legible en pantalla móvil.
pub fn format_bytes(bytes: u64) -> String {
    if bytes >= 1024 * 1024 {
        format!("{:.2} MB", bytes as f64 / (1024.0 * 1024.0))
    } else if bytes >= 1024 {
        format!("{:.1} KB", bytes as f64 / 1024.0)
    } else {
        format!("{bytes} B")
    }
}
