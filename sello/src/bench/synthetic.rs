//! Generador determinista de stickers animados de prueba con audio estéreo PCM16.
//!
//! Permite ejecutar pruebas y benchmarks reproducibles antes de recibir un video real:
//! - `grafico`: estilo sticker ilustrado con fondo transparente y bordes nítidos (pocos colores).
//! - `video`: escena compleja con degradados suaves, textura y objeto en movimiento.

use crate::codec::{AudioTrack, StickerInput};

/// Escena sintética para evaluar el rendimiento del códec.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SyntheticScene {
    Grafico,
    Video,
}

/// Genera un sticker animado determinista con pista de audio estéreo de 24 kHz.
pub fn generate_synthetic_sticker(
    scene: SyntheticScene,
    width: u16,
    height: u16,
    frames: u32,
    fps: u32,
    with_audio: bool,
) -> StickerInput {
    let w = width as usize;
    let h = height as usize;
    let mut out_frames = Vec::with_capacity(frames as usize);

    for f in 0..frames {
        let mut rgba = vec![0u8; w * h * 4];
        let phase = f as f32 / frames.max(1) as f32;
        let cx = (w as f32 * 0.5) + (phase * std::f32::consts::TAU).cos() * (w as f32 * 0.14);
        let cy = (h as f32 * 0.5) + (phase * std::f32::consts::TAU).sin() * (h as f32 * 0.10);
        let radius = w.min(h) as f32 * 0.24;

        match scene {
            SyntheticScene::Grafico => {
                // Fondo transparente y figura animada de colores limpios (ideal para paleta/skip).
                for y in 0..h {
                    for x in 0..w {
                        let dx = x as f32 - cx;
                        let dy = y as f32 - cy;
                        let d2 = dx * dx + dy * dy;
                        let r2 = radius * radius;
                        if d2 <= r2 {
                            let idx = (y * w + x) * 4;
                            if d2 <= r2 * 0.35 {
                                rgba[idx] = 255;
                                rgba[idx + 1] = 214;
                                rgba[idx + 2] = 64;
                                rgba[idx + 3] = 255;
                            } else if d2 <= r2 * 0.78 {
                                rgba[idx] = 36;
                                rgba[idx + 1] = 160;
                                rgba[idx + 2] = 242;
                                rgba[idx + 3] = 255;
                            } else {
                                rgba[idx] = 18;
                                rgba[idx + 1] = 38;
                                rgba[idx + 2] = 64;
                                rgba[idx + 3] = 255;
                            }
                        }
                    }
                }
            }
            SyntheticScene::Video => {
                // Degradado con movimiento continuo y sprite circular para simular clip de video.
                let shift = (f as usize) * 2;
                for y in 0..h {
                    for x in 0..w {
                        let idx = (y * w + x) * 4;
                        let base_r = (((x + shift) * 255) / w.max(1)) as u8;
                        let base_g = ((y * 255) / h.max(1)) as u8;
                        let base_b = ((((x ^ y) + shift) % 180) + 40) as u8;

                        let dx = x as f32 - cx;
                        let dy = y as f32 - cy;
                        let d = (dx * dx + dy * dy).sqrt();
                        if d <= radius {
                            let t = 1.0 - (d / radius);
                            rgba[idx] = (base_r as f32 * (1.0 - t) + 250.0 * t) as u8;
                            rgba[idx + 1] = (base_g as f32 * (1.0 - t) + 120.0 * t) as u8;
                            rgba[idx + 2] = (base_b as f32 * (1.0 - t) + 80.0 * t) as u8;
                            rgba[idx + 3] = 255;
                        } else {
                            rgba[idx] = base_r;
                            rgba[idx + 1] = base_g;
                            rgba[idx + 2] = base_b;
                            rgba[idx + 3] = 255;
                        }
                    }
                }
            }
        }

        out_frames.push(rgba);
    }

    let audio = if with_audio {
        let sample_rate = 24000u32;
        let total_frames = ((sample_rate as u64 * frames as u64) / fps.max(1) as u64) as usize;
        let mut samples = Vec::with_capacity(total_frames * 2);
        for i in 0..total_frames {
            let t = i as f32 / sample_rate as f32;
            let l = ((t * 440.0 * std::f32::consts::TAU).sin() * 9000.0) as i16;
            let r = ((t * 554.37 * std::f32::consts::TAU).sin() * 9000.0) as i16;
            samples.push(l);
            samples.push(r);
        }
        Some(AudioTrack {
            sample_rate,
            channels: 2,
            samples,
        })
    } else {
        None
    };

    StickerInput {
        width,
        height,
        fps_num: fps,
        fps_den: 1,
        frames: out_frames,
        audio,
    }
}
