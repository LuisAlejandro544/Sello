//! Lógica de los comandos CLI (`encode`, `decode`, `info`, `view`, `bench`, `doctor`, `menu`)
//! y puente externo opcional con `ffmpeg` únicamente para leer/exportar videos y comparativas.

use std::fs::{self, File};
use std::io::{BufWriter, Read, Write};
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::time::Instant;

use clap::{Parser, Subcommand, ValueEnum};

use crate::bench::run_benchmark;
use crate::bench::synthetic::{SyntheticScene, generate_synthetic_sticker};
use crate::codec::{
    AudioTrack, EncodeOptions, ImageEncodeOptions, StickerInput, StreamEncoder, clamp_target_fps,
    decode_sticker, encode_image_sticker, inspect_sticker,
};
use crate::container::{
    FLAG_CLEAN_ALPHA, FLAG_HAS_AUDIO, FLAG_LOOP, FLAG_LOSSY, FLAG_LOSSY_AUDIO, FLAG_NEAR_LOSSLESS,
    ResolutionPreset,
};
use crate::doctor::run_doctor;
use crate::image_edit::{
    TextOverlayOptions, TextPosition, crop_rgba, draw_text_overlay, fit_dimensions, parse_crop_arg,
    parse_rgb_arg, resize_rgba_bilinear,
};
use crate::menu::run_interactive_menu;
use crate::progress::{ProgressBar, format_bytes};
use crate::viewer::view_sticker;

#[derive(Parser)]
#[command(
    name = "sello",
    version,
    about = "CLI del formato propio de stickers animados Sello (.sllo) en Rust."
)]
pub struct Cli {
    /// Sin subcomando se abre el menú interactivo para Termux y consola.
    #[command(subcommand)]
    pub command: Option<Commands>,
}

#[derive(Clone, Copy, ValueEnum)]
pub enum PresetArg {
    Pequeno,
    Tipico,
    Grande,
}

impl PresetArg {
    fn to_dims(self) -> (u16, u16) {
        match self {
            Self::Pequeno => ResolutionPreset::Pequeno.dimensions().unwrap(),
            Self::Tipico => ResolutionPreset::Tipico.dimensions().unwrap(),
            Self::Grande => ResolutionPreset::Grande.dimensions().unwrap(),
        }
    }
}

#[derive(Clone, Copy, ValueEnum)]
pub enum SceneArg {
    Grafico,
    Video,
}

impl From<SceneArg> for SyntheticScene {
    fn from(v: SceneArg) -> Self {
        match v {
            SceneArg::Grafico => SyntheticScene::Grafico,
            SceneArg::Video => SyntheticScene::Video,
        }
    }
}

#[derive(Clone, Copy, ValueEnum)]
pub enum TextPosArg {
    Top,
    Center,
    Bottom,
}

impl From<TextPosArg> for TextPosition {
    fn from(v: TextPosArg) -> Self {
        match v {
            TextPosArg::Top => TextPosition::Top,
            TextPosArg::Center => TextPosition::Center,
            TextPosArg::Bottom => TextPosition::Bottom,
        }
    }
}

#[derive(Subcommand)]
pub enum Commands {
    /// Abre el menú interactivo para elegir video de galería, convertir y visualizar.
    Menu,

    /// Diagnostica arquitectura (32/64 bits), RAM, almacenamiento Termux y códecs FFmpeg.
    Doctor,

    /// Reproduce un archivo `.sllo` en el visor nativo ANSI TrueColor de consola.
    View {
        /// Archivo `.sllo` a visualizar.
        input: PathBuf,
        /// Ancho máximo en columnas de terminal (opcional).
        #[arg(long)]
        width: Option<usize>,
        /// Reproduce una sola vuelta y termina.
        #[arg(long)]
        once: bool,
        /// Detiene la reproducción tras `N` fotogramas.
        #[arg(long)]
        max_frames: Option<u32>,
    },

    /// Codifica en streaming (RAM mínima) un video real o escena sintética en `.sllo`.
    Encode {
        /// Ruta al video de entrada (.mp4, .webm, .mov, .gif, etc.). Si se omite, genera uno sintético.
        #[arg(short, long)]
        input: Option<PathBuf>,
        /// Archivo de salida `.sllo`.
        #[arg(short, long)]
        output: PathBuf,
        /// Perfil de resolución estándar (`pequeno` 256x256, `tipico` 512x512, `grande` 1024x1024).
        #[arg(long, value_enum, default_value_t = PresetArg::Tipico)]
        preset: PresetArg,
        /// Escena sintética cuando no se pasa `--input`.
        #[arg(long, value_enum, default_value_t = SceneArg::Grafico)]
        scene: SceneArg,
        /// Tasa de fotogramas objetivo (máx 60).
        #[arg(long, default_value_t = 60)]
        fps: u32,
        /// Segundo inicial dentro del video de entrada.
        #[arg(long, default_value_t = 0.0)]
        start: f64,
        /// Duración máxima en segundos (1..=60). Si se indica, limita los fotogramas.
        #[arg(long)]
        duration: Option<f64>,
        /// Número máximo de fotogramas a codificar (máx 3600 = 60s a 60fps).
        #[arg(long, default_value_t = 60)]
        frames: u32,
        /// Tolerancia `near-lossless` (`0` = sin pérdida bit a bit, `1..=8` = error máximo acotado).
        #[arg(long, default_value_t = 0)]
        epsilon: u8,
        /// Distancia entre keyframes para arranque y seek instantáneo.
        #[arg(long, default_value_t = 30)]
        gop: u16,
        /// Limpia RGB invisible en píxeles totalmente transparentes (`alpha == 0`).
        #[arg(long)]
        clean_alpha: bool,
        /// Omite la pista de audio si existe.
        #[arg(long)]
        no_audio: bool,
    },

    /// Crea un sticker de imagen fija (.sllo) con lossy propio, recorte, texto y audio comprimido.
    Image {
        /// Ruta a la imagen de entrada (.jpg, .png, .webp, .bmp, etc.).
        #[arg(short, long)]
        input: PathBuf,
        /// Archivo de salida `.sllo`.
        #[arg(short, long)]
        output: PathBuf,
        /// Lado máximo del sticker (`pequeno` 256, `tipico` 512, `grande` 1024).
        #[arg(long, value_enum, default_value_t = PresetArg::Tipico)]
        preset: PresetArg,
        /// Recorte rectangular opcional en píxeles de la imagen original: `X,Y,W,H`.
        #[arg(long)]
        crop: Option<String>,
        /// Texto opcional estilo sticker (admite `\n` para varias líneas).
        #[arg(long)]
        text: Option<String>,
        /// Posición vertical del texto (`top`, `center`, `bottom`).
        #[arg(long, value_enum, default_value_t = TextPosArg::Bottom)]
        text_pos: TextPosArg,
        /// Escala entera opcional de la fuente (`1..=12`).
        #[arg(long)]
        text_scale: Option<usize>,
        /// Color del texto en formato `R,G,B`.
        #[arg(long, default_value = "255,255,255")]
        text_color: String,
        /// Color del contorno del texto en formato `R,G,B`.
        #[arg(long, default_value = "0,0,0")]
        outline_color: String,
        /// Calidad del modo lossy propio `YCoCg + DCT 8×8` (`4:4:4` si `q>=90`, `4:2:0` si `q<90`; `1..=100`).
        #[arg(long, default_value_t = 70)]
        quality: u8,
        /// Guarda la imagen sin pérdida exacta (`ε=0`) en lugar de usar el modo lossy.
        #[arg(long)]
        lossless: bool,
        /// Limpia RGB invisible en píxeles totalmente transparentes (`alpha == 0`).
        #[arg(long)]
        clean_alpha: bool,
        /// Archivo de audio opcional (`.mp3`, `.wav`, `.ogg`, `.m4a`, `.mp4`, etc.).
        #[arg(long)]
        audio: Option<PathBuf>,
        /// Segundo inicial del audio.
        #[arg(long, default_value_t = 0.0)]
        audio_start: f64,
        /// Duración máxima del audio en segundos (`0.1..=60.0`).
        #[arg(long, default_value_t = 5.0)]
        audio_duration: f64,
        /// Calidad de compresión de audio propia (`1..=100`, `100` = lossless exacto).
        #[arg(long, default_value_t = 50)]
        audio_quality: u8,
        /// Frecuencia de muestreo del audio en Hz (`8000..=48000`).
        #[arg(long, default_value_t = 16000)]
        audio_rate: u32,
        /// Mezcla el audio a mono (1 canal) para reducir aún más el peso.
        #[arg(long)]
        mono: bool,
    },

    /// Decodifica y verifica CRC32 de un archivo `.sllo`; opcionalmente exporta video con ffmpeg.
    Decode {
        /// Archivo `.sllo` de entrada.
        #[arg(short, long)]
        input: PathBuf,
        /// Ruta opcional de salida de video (p. ej. `salida.mp4` o `salida.mkv`).
        #[arg(short, long)]
        output: Option<PathBuf>,
    },

    /// Inspecciona cabecera, índice de keyframes, audio y compresión de un `.sllo`.
    Info {
        /// Archivo `.sllo` a inspeccionar.
        input: PathBuf,
    },

    /// Compara Sello contra WebP lossless máxima compresión y contenedores de video.
    Bench {
        /// Video real opcional para medir con contenido propio.
        #[arg(short, long)]
        input: Option<PathBuf>,
        /// Perfil de resolución estándar.
        #[arg(long, value_enum, default_value_t = PresetArg::Tipico)]
        preset: PresetArg,
        /// Escena sintética cuando no se pasa `--input`.
        #[arg(long, value_enum, default_value_t = SceneArg::Grafico)]
        scene: SceneArg,
        /// Fotogramas por segundo (máx 60).
        #[arg(long, default_value_t = 60)]
        fps: u32,
        /// Segundo inicial del video real.
        #[arg(long, default_value_t = 0.0)]
        start: f64,
        /// Cantidad de fotogramas a evaluar.
        #[arg(long, default_value_t = 30)]
        frames: u32,
        /// Omite comparativas externas con ffmpeg (WebP/APNG/GIF/WebM/MP4).
        #[arg(long)]
        no_external: bool,
    },
}

/// Detecta la tasa de fotogramas real `(fps_num, fps_den)` de un video usando `ffprobe`.
pub fn probe_video_fps(path: &Path) -> Option<(u32, u32)> {
    let out = Command::new("ffprobe")
        .args([
            "-v",
            "error",
            "-select_streams",
            "v:0",
            "-show_entries",
            "stream=avg_frame_rate,r_frame_rate",
            "-of",
            "default=noprint_wrappers=1:nokey=1",
        ])
        .arg(path)
        .output()
        .ok()?;
    if !out.status.success() {
        return None;
    }
    let text = String::from_utf8_lossy(&out.stdout);
    for line in text.lines() {
        let trimmed = line.trim();
        let Some((n_str, d_str)) = trimmed.split_once('/') else {
            continue;
        };
        if let (Ok(n), Ok(d)) = (n_str.parse::<u32>(), d_str.parse::<u32>())
            && n > 0
            && d > 0
        {
            return Some((n, d));
        }
    }
    None
}

/// Resuelve los FPS efectivos sin duplicar fotogramas si el origen tiene menor tasa.
fn resolve_effective_fps(path: &Path, requested_fps: u32) -> (u32, u32) {
    let Some((src_n, src_d)) = probe_video_fps(path) else {
        return (requested_fps.clamp(1, 60), 1);
    };
    let (eff_n, eff_d, clamped) = clamp_target_fps(src_n, src_d, requested_fps);
    if clamped {
        eprintln!(
            "Aviso: el video origen es de ~{eff_n} fps; se ajustó de {requested_fps} a {eff_n} fps para no duplicar fotogramas."
        );
    }
    (eff_n, eff_d)
}

/// Codifica un video real leyendo **1 fotograma RGBA a la vez** desde ffmpeg (RAM mínima).
#[allow(clippy::too_many_arguments)]
pub fn encode_video_streaming_to_file(
    path: &Path,
    output_path: &Path,
    width: u16,
    height: u16,
    fps: u32,
    start_secs: f64,
    duration_secs: Option<f64>,
    max_frames: u32,
    include_audio: bool,
    options: &EncodeOptions,
) -> Result<(), String> {
    if !path.exists() {
        return Err(format!("No existe el archivo de entrada: {}", path.display()));
    }

    let (eff_fps, eff_fps_den) = resolve_effective_fps(path, fps);

    let eff_frames = match duration_secs {
        Some(d) => ((d.clamp(0.1, 60.0) * eff_fps.max(1) as f64).round() as u32).clamp(1, 3600),
        None => max_frames.clamp(1, 3600),
    };
    let eff_dur = eff_frames as f64 / eff_fps.max(1) as f64;

    let audio = if include_audio {
        load_audio_via_ffmpeg(path, 24000, start_secs, eff_dur)
    } else {
        None
    };

    let out_file = File::create(output_path)
        .map_err(|e| format!("No se pudo crear {}: {e}", output_path.display()))?;
    let writer = BufWriter::new(out_file);
    let mut encoder =
        StreamEncoder::new(writer, width, height, eff_fps, eff_fps_den, audio, options)?;

    let scale = format!("scale={width}:{height}:flags=lanczos,fps={eff_fps}");
    let start_str = format!("{start_secs:.3}");
    let frames_str = eff_frames.to_string();

    let mut cmd = Command::new("ffmpeg");
    cmd.args(["-hide_banner", "-loglevel", "error"]);
    if start_secs > 0.0 {
        cmd.args(["-ss", &start_str]);
    }
    cmd.arg("-i")
        .arg(path)
        .args([
            "-vf",
            &scale,
            "-frames:v",
            &frames_str,
            "-f",
            "rawvideo",
            "-pix_fmt",
            "rgba",
            "pipe:1",
        ])
        .stdout(Stdio::piped())
        .stderr(Stdio::piped());

    let mut child = cmd
        .spawn()
        .map_err(|e| format!("Error ejecutando ffmpeg para streaming: {e}"))?;

    let mut stdout = child
        .stdout
        .take()
        .ok_or_else(|| "No se pudo abrir stdout de ffmpeg".to_string())?;

    let frame_size = width as usize * height as usize * 4;
    let mut frame_buf = vec![0u8; frame_size];
    let mut count = 0u32;
    let mut bar = ProgressBar::new("Codificando", Some(eff_frames));
    let t0 = Instant::now();

    loop {
        match stdout.read_exact(&mut frame_buf) {
            Ok(()) => {
                let written = encoder.push_frame(&frame_buf)?;
                count += 1;
                bar.update(count, written, false);
            }
            Err(err) if err.kind() == std::io::ErrorKind::UnexpectedEof => {
                break;
            }
            Err(err) => {
                let _ = child.kill();
                return Err(format!("Error leyendo fotograma desde ffmpeg: {err}"));
            }
        }
    }

    let status = child
        .wait_with_output()
        .map_err(|e| format!("Error esperando cierre de ffmpeg: {e}"))?;
    if !status.status.success() && count == 0 {
        return Err(format!(
            "ffmpeg no pudo decodificar {}: {}",
            path.display(),
            String::from_utf8_lossy(&status.stderr).trim()
        ));
    }

    if count == 0 {
        return Err("El video no produjo ningún fotograma válido".into());
    }

    let stats = encoder.finish()?;
    bar.finish(stats.total_bytes);

    let elapsed_ms = t0.elapsed().as_secs_f64() * 1000.0;
    let raw_video_bytes = frame_size as u64 * stats.frame_count as u64;
    println!(
        "Listo: {} ({}, ratio {:.2}x, {} frames: {} I / {} P, {} audio chunks, {:.1}s, ε={})",
        output_path.display(),
        format_bytes(stats.total_bytes),
        raw_video_bytes as f64 / stats.total_bytes.max(1) as f64,
        stats.frame_count,
        stats.keyframe_count,
        stats.delta_frame_count,
        stats.audio_chunk_count,
        elapsed_ms / 1000.0,
        options.epsilon
    );
    Ok(())
}

/// Codifica una escena sintética usando `StreamEncoder` y barra de progreso en vivo.
#[allow(clippy::too_many_arguments)]
pub fn encode_synthetic_streaming(
    scene: SyntheticScene,
    output_path: &Path,
    width: u16,
    height: u16,
    fps: u32,
    frames: u32,
    include_audio: bool,
    options: &EncodeOptions,
) -> Result<(), String> {
    let sticker = generate_synthetic_sticker(scene, width, height, frames, fps, include_audio);
    let out_file = File::create(output_path)
        .map_err(|e| format!("No se pudo crear {}: {e}", output_path.display()))?;
    let writer = BufWriter::new(out_file);
    let mut encoder = StreamEncoder::new(writer, width, height, fps, 1, sticker.audio, options)?;
    let mut bar = ProgressBar::new("Codificando", Some(sticker.frames.len() as u32));
    let t0 = Instant::now();

    for (i, frame) in sticker.frames.iter().enumerate() {
        let written = encoder.push_frame(frame)?;
        bar.update((i + 1) as u32, written, false);
    }
    let stats = encoder.finish()?;
    bar.finish(stats.total_bytes);

    let raw_video_bytes = width as u64 * height as u64 * 4 * stats.frame_count as u64;
    println!(
        "Listo: {} ({}, ratio {:.2}x, {:.2}s, ε={})",
        output_path.display(),
        format_bytes(stats.total_bytes),
        raw_video_bytes as f64 / stats.total_bytes.max(1) as f64,
        t0.elapsed().as_secs_f64(),
        options.epsilon
    );
    Ok(())
}

/// Extrae fotogramas RGBA y pista PCM16 estéreo opcional en memoria (solo para `bench`).
pub fn load_video_via_ffmpeg(
    path: &Path,
    width: u16,
    height: u16,
    fps: u32,
    start_secs: f64,
    max_frames: u32,
    include_audio: bool,
) -> Result<StickerInput, String> {
    if !path.exists() {
        return Err(format!("No existe el archivo de entrada: {}", path.display()));
    }
    let (eff_fps, eff_fps_den) = resolve_effective_fps(path, fps);
    let scale = format!("scale={width}:{height}:flags=lanczos,fps={eff_fps}");
    let start_str = format!("{start_secs:.3}");
    let frames_str = max_frames.to_string();

    let mut cmd = Command::new("ffmpeg");
    cmd.args(["-hide_banner", "-loglevel", "error"]);
    if start_secs > 0.0 {
        cmd.args(["-ss", &start_str]);
    }
    let output = cmd
        .arg("-i")
        .arg(path)
        .args([
            "-vf",
            &scale,
            "-frames:v",
            &frames_str,
            "-f",
            "rawvideo",
            "-pix_fmt",
            "rgba",
            "pipe:1",
        ])
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .output()
        .map_err(|e| format!("Error ejecutando ffmpeg para leer video: {e}"))?;

    if !output.status.success() {
        return Err(format!(
            "ffmpeg no pudo leer {}: {}",
            path.display(),
            String::from_utf8_lossy(&output.stderr).trim()
        ));
    }

    let frame_size = width as usize * height as usize * 4;
    if output.stdout.len() < frame_size {
        return Err("El video no produjo ningún fotograma válido".into());
    }

    let frames: Vec<Vec<u8>> = output
        .stdout
        .chunks_exact(frame_size)
        .map(|c| c.to_vec())
        .collect();

    let audio = if include_audio {
        load_audio_via_ffmpeg(
            path,
            24000,
            start_secs,
            frames.len() as f64 / eff_fps.max(1) as f64,
        )
    } else {
        None
    };

    Ok(StickerInput {
        width,
        height,
        fps_num: eff_fps,
        fps_den: eff_fps_den,
        frames,
        audio,
    })
}

fn load_audio_via_ffmpeg(
    path: &Path,
    sample_rate: u32,
    start_secs: f64,
    max_secs: f64,
) -> Option<AudioTrack> {
    load_audio_track_via_ffmpeg(path, sample_rate, 2, start_secs, max_secs)
}

fn load_audio_track_via_ffmpeg(
    path: &Path,
    sample_rate: u32,
    channels: u8,
    start_secs: f64,
    max_secs: f64,
) -> Option<AudioTrack> {
    let ch = channels.clamp(1, 2);
    let sr_str = sample_rate.to_string();
    let ch_str = ch.to_string();
    let start_str = format!("{start_secs:.3}");
    let dur_str = format!("{max_secs:.3}");

    let mut cmd = Command::new("ffmpeg");
    cmd.args(["-hide_banner", "-loglevel", "error"]);
    if start_secs > 0.0 {
        cmd.args(["-ss", &start_str]);
    }
    let output = cmd
        .arg("-i")
        .arg(path)
        .args([
            "-vn",
            "-t",
            &dur_str,
            "-ac",
            &ch_str,
            "-ar",
            &sr_str,
            "-f",
            "s16le",
            "pipe:1",
        ])
        .stdout(Stdio::piped())
        .stderr(Stdio::null())
        .output()
        .ok()?;

    if !output.status.success() || output.stdout.len() < 2 * ch as usize {
        return None;
    }

    let samples: Vec<i16> = output
        .stdout
        .chunks_exact(2)
        .map(|b| i16::from_le_bytes([b[0], b[1]]))
        .collect();

    let aligned_len = samples.len() - (samples.len() % ch as usize);
    if aligned_len == 0 {
        return None;
    }
    Some(AudioTrack {
        sample_rate,
        channels: ch,
        samples: samples[..aligned_len].to_vec(),
    })
}

/// Obtiene dimensiones reales `(width, height)` de una imagen usando `ffprobe`.
fn probe_image_dims(path: &Path) -> Result<(usize, usize), String> {
    let out = Command::new("ffprobe")
        .args([
            "-v",
            "error",
            "-select_streams",
            "v:0",
            "-show_entries",
            "stream=width,height",
            "-of",
            "csv=s=x:p=0",
        ])
        .arg(path)
        .output()
        .map_err(|e| format!("No se pudo ejecutar ffprobe para leer dimensiones: {e}"))?;
    if !out.status.success() {
        return Err(format!(
            "ffprobe no pudo leer {}: {}",
            path.display(),
            String::from_utf8_lossy(&out.stderr).trim()
        ));
    }
    let text = String::from_utf8_lossy(&out.stdout);
    let first = text.lines().next().unwrap_or("").trim();
    let mut parts = first.split('x');
    let (Some(w_str), Some(h_str)) = (parts.next(), parts.next()) else {
        return Err(format!("Dimensiones inesperadas devueltas por ffprobe: '{first}'"));
    };
    let w = w_str
        .parse::<usize>()
        .map_err(|_| format!("Ancho inválido en ffprobe: '{w_str}'"))?;
    let h = h_str
        .parse::<usize>()
        .map_err(|_| format!("Alto inválido en ffprobe: '{h_str}'"))?;
    if w == 0 || h == 0 {
        return Err("La imagen de entrada tiene dimensiones inválidas".into());
    }
    Ok((w, h))
}

/// Decodifica una imagen a `RGBA8` usando `ffmpeg` como proceso externo aislado.
fn load_image_rgba_via_ffmpeg(path: &Path) -> Result<(Vec<u8>, usize, usize), String> {
    if !path.exists() {
        return Err(format!("No existe la imagen de entrada: {}", path.display()));
    }
    let (w, h) = probe_image_dims(path)?;
    let output = Command::new("ffmpeg")
        .args(["-hide_banner", "-loglevel", "error", "-i"])
        .arg(path)
        .args(["-frames:v", "1", "-f", "rawvideo", "-pix_fmt", "rgba", "pipe:1"])
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .output()
        .map_err(|e| format!("Error ejecutando ffmpeg para leer imagen: {e}"))?;

    if !output.status.success() {
        return Err(format!(
            "ffmpeg no pudo leer {}: {}",
            path.display(),
            String::from_utf8_lossy(&output.stderr).trim()
        ));
    }
    let expected = w
        .checked_mul(h)
        .and_then(|v| v.checked_mul(4))
        .ok_or_else(|| "Imagen demasiado grande".to_string())?;
    if output.stdout.len() < expected {
        return Err(format!(
            "Salida RGBA incompleta ({} bytes, esperados {expected})",
            output.stdout.len()
        ));
    }
    Ok((output.stdout[..expected].to_vec(), w, h))
}

/// Exporta una imagen fija `RGBA8` a `.png`, `.jpg`, `.webp` o `.bmp` usando `ffmpeg`.
fn export_image_via_ffmpeg(
    out_path: &Path,
    width: u16,
    height: u16,
    rgba: &[u8],
) -> Result<(), String> {
    let size_str = format!("{width}x{height}");
    let mut child = Command::new("ffmpeg")
        .args([
            "-y",
            "-hide_banner",
            "-loglevel",
            "error",
            "-f",
            "rawvideo",
            "-pix_fmt",
            "rgba",
            "-s",
            &size_str,
            "-i",
            "pipe:0",
            "-frames:v",
            "1",
        ])
        .arg(out_path)
        .stdin(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .map_err(|e| format!("No se pudo ejecutar ffmpeg para exportar imagen: {e}"))?;

    if let Some(mut stdin) = child.stdin.take() {
        stdin
            .write_all(rgba)
            .map_err(|e| format!("Error escribiendo imagen de salida: {e}"))?;
    }
    let out = child
        .wait_with_output()
        .map_err(|e| format!("Error esperando exportación de imagen: {e}"))?;
    if !out.status.success() {
        return Err(format!(
            "ffmpeg falló al exportar imagen: {}",
            String::from_utf8_lossy(&out.stderr).trim()
        ));
    }
    Ok(())
}

/// Crea un sticker `.sllo` de imagen fija con recorte, texto, lossy propio y audio comprimido.
#[allow(clippy::too_many_arguments)]
fn encode_image_command(
    input_path: &Path,
    output_path: &Path,
    preset: PresetArg,
    crop_spec: Option<&str>,
    text: Option<&str>,
    text_pos: TextPosArg,
    text_scale: Option<usize>,
    text_color_spec: &str,
    outline_color_spec: &str,
    quality: u8,
    lossless: bool,
    clean_alpha: bool,
    audio_path: Option<&Path>,
    audio_start: f64,
    audio_duration: f64,
    audio_quality: u8,
    audio_rate: u32,
    mono: bool,
) -> Result<(), String> {
    let t0 = Instant::now();
    let (mut rgba, mut w, mut h) = load_image_rgba_via_ffmpeg(input_path)?;

    if let Some(spec) = crop_spec {
        let (cx, cy, cw, ch) = parse_crop_arg(spec)?;
        rgba = crop_rgba(&rgba, w, h, cx, cy, cw, ch)?;
        w = cw;
        h = ch;
    }

    let (max_side, _) = preset.to_dims();
    let (fit_w, fit_h) = fit_dimensions(w, h, max_side as usize);
    if fit_w != w || fit_h != h {
        rgba = resize_rgba_bilinear(&rgba, w, h, fit_w, fit_h);
        w = fit_w;
        h = fit_h;
    }

    if let Some(txt) = text {
        let color = parse_rgb_arg(text_color_spec)?;
        let outline_color = parse_rgb_arg(outline_color_spec)?;
        draw_text_overlay(
            &mut rgba,
            w,
            h,
            &TextOverlayOptions {
                text: txt.to_string(),
                position: text_pos.into(),
                scale: text_scale,
                color,
                outline_color,
            },
        );
    }

    let clamped_rate = audio_rate.clamp(8000, 48000);
    let clamped_dur = audio_duration.clamp(0.1, 60.0);
    let audio = match audio_path {
        Some(ap) => {
            if !ap.exists() {
                return Err(format!("No existe el archivo de audio: {}", ap.display()));
            }
            let ch = if mono { 1 } else { 2 };
            let loaded = load_audio_track_via_ffmpeg(
                ap,
                clamped_rate,
                ch,
                audio_start.max(0.0),
                clamped_dur,
            );
            if loaded.is_none() {
                return Err(format!(
                    "No se pudo extraer audio válido de {} (revisa ffmpeg y el archivo)",
                    ap.display()
                ));
            }
            loaded
        }
        None => None,
    };

    let opts = ImageEncodeOptions {
        lossy_quality: if lossless {
            None
        } else {
            Some(quality.clamp(1, 100))
        },
        audio_quality: Some(audio_quality.clamp(1, 100)),
        clean_alpha,
        loop_playback: true,
    };

    let encoded = encode_image_sticker(&rgba, w as u16, h as u16, audio.as_ref(), &opts)?;
    fs::write(output_path, &encoded)
        .map_err(|e| format!("No se pudo escribir {}: {e}", output_path.display()))?;

    let raw_img_bytes = (w * h * 4) as u64;
    let raw_audio_bytes = audio
        .as_ref()
        .map(|a| (a.samples.len() * 2) as u64)
        .unwrap_or(0);
    let info = inspect_sticker(&encoded)?;
    let mode_label = match opts.lossy_quality {
        Some(q) if (info.header.flags & crate::container::FLAG_LOSSY) != 0 => {
            format!("lossy q={q}")
        }
        Some(q) => format!("lossless (auto desde q={q})"),
        None => "lossless".into(),
    };
    let audio_label = match &audio {
        Some(a) => format!(
            "{}ch {}Hz q={}",
            a.channels,
            a.sample_rate,
            audio_quality.clamp(1, 100)
        ),
        None => "sin audio".into(),
    };

    println!(
        "Listo: {} ({}x{}, {}, ratio vs RAW {:.2}x, {}, audio: {}, {:.0} ms)",
        output_path.display(),
        w,
        h,
        format_bytes(encoded.len() as u64),
        (raw_img_bytes + raw_audio_bytes) as f64 / encoded.len().max(1) as f64,
        mode_label,
        audio_label,
        t0.elapsed().as_secs_f64() * 1000.0
    );
    Ok(())
}

fn export_video_via_ffmpeg(
    out_path: &Path,
    width: u16,
    height: u16,
    fps_num: u32,
    fps_den: u32,
    frames: &[Vec<u8>],
    audio: Option<&AudioTrack>,
) -> Result<(), String> {
    let size_str = format!("{width}x{height}");
    let fps_str = format!("{fps_num}/{fps_den}");

    let temp_audio_path = audio.map(|_| {
        let nanos = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map(|d| d.as_nanos())
            .unwrap_or(0);
        std::env::temp_dir().join(format!("sello_dec_audio_{nanos}.s16le"))
    });

    if let (Some(track), Some(ap)) = (audio, temp_audio_path.as_ref()) {
        let mut raw_pcm = Vec::with_capacity(track.samples.len() * 2);
        for &s in &track.samples {
            raw_pcm.extend_from_slice(&s.to_le_bytes());
        }
        fs::write(ap, raw_pcm)
            .map_err(|e| format!("No se pudo escribir audio temporal: {e}"))?;
    }

    let mut cmd = Command::new("ffmpeg");
    cmd.args([
        "-y",
        "-hide_banner",
        "-loglevel",
        "error",
        "-f",
        "rawvideo",
        "-pix_fmt",
        "rgba",
        "-s",
        &size_str,
        "-r",
        &fps_str,
        "-i",
        "pipe:0",
    ]);

    if let (Some(track), Some(ap)) = (audio, temp_audio_path.as_ref()) {
        cmd.args([
            "-f",
            "s16le",
            "-ar",
            &track.sample_rate.to_string(),
            "-ac",
            &track.channels.to_string(),
            "-i",
        ])
        .arg(ap);
    }

    let ext = out_path
        .extension()
        .and_then(|e| e.to_str())
        .unwrap_or("")
        .to_ascii_lowercase();

    if ext == "mp4" || ext == "m4v" {
        cmd.args([
            "-c:v",
            "libx264",
            "-preset",
            "fast",
            "-crf",
            "16",
            "-pix_fmt",
            "yuv420p",
            "-movflags",
            "+faststart",
        ]);
        if audio.is_some() {
            cmd.args(["-c:a", "aac", "-b:a", "128k", "-shortest"]);
        }
    } else {
        cmd.args(["-c:v", "libx264rgb", "-qp", "0"]);
        if audio.is_some() {
            cmd.args(["-c:a", "flac"]);
        }
    }

    let mut child = cmd
        .arg(out_path)
        .stdin(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .map_err(|e| format!("No se pudo ejecutar ffmpeg para exportar: {e}"))?;

    if let Some(mut stdin) = child.stdin.take() {
        for f in frames {
            stdin
                .write_all(f)
                .map_err(|e| format!("Error escribiendo frames de salida: {e}"))?;
        }
    }

    let out = child
        .wait_with_output()
        .map_err(|e| format!("Error esperando exportación ffmpeg: {e}"))?;
    if let Some(ap) = temp_audio_path {
        let _ = fs::remove_file(ap);
    }
    if !out.status.success() {
        return Err(format!(
            "ffmpeg falló al exportar: {}",
            String::from_utf8_lossy(&out.stderr).trim()
        ));
    }
    Ok(())
}

/// Imprime el resumen e integridad CRC32 de un archivo `.sllo`.
pub fn print_sticker_info(path: &Path) -> Result<(), String> {
    let bytes =
        fs::read(path).map_err(|e| format!("No se pudo leer {}: {e}", path.display()))?;
    let info = inspect_sticker(&bytes)?;
    let h = &info.header;
    let mut flags = Vec::new();
    if (h.flags & FLAG_LOOP) != 0 {
        flags.push("loop");
    }
    if (h.flags & FLAG_HAS_AUDIO) != 0 {
        if (h.flags & FLAG_LOSSY_AUDIO) != 0 {
            flags.push("audio-lossy");
        } else {
            flags.push("audio");
        }
    }
    if (h.flags & FLAG_LOSSY) != 0 {
        flags.push("lossy");
    } else if (h.flags & FLAG_NEAR_LOSSLESS) != 0 {
        flags.push("near-lossless");
    } else {
        flags.push("lossless");
    }
    if (h.flags & FLAG_CLEAN_ALPHA) != 0 {
        flags.push("clean-alpha");
    }

    println!("\n=== Información de {} ===", path.display());
    println!("Resolución:       {}x{} [{}]", h.width, h.height, h.preset.label());
    println!("FPS:              {:.2} ({}/{})", h.fps_display(), h.fps_num, h.fps_den);
    println!(
        "Duración:         {:.2} s ({} fotogramas)",
        h.duration_ms() as f64 / 1000.0,
        h.frame_count
    );
    println!(
        "GOP / Keyframes:  {} / {} I-frames, {} P-frames",
        h.gop_size, info.keyframe_count, info.delta_frame_count
    );
    println!("Modo / Epsilon:   ε={} ({})", h.epsilon, flags.join(", "));
    println!(
        "Audio:            {} ch, {} Hz ({} chunks)",
        h.audio_channels, h.audio_sample_rate, info.audio_chunk_count
    );
    println!(
        "Tamaño total:     {} bytes ({})",
        info.total_bytes,
        format_bytes(info.total_bytes as u64)
    );
    println!(
        "Ratio vs RAW vid: {:.2}x",
        info.raw_video_bytes as f64 / info.total_bytes.max(1) as f64
    );
    println!(
        "Payload video/au: {} B / {} B",
        info.video_payload_bytes, info.audio_payload_bytes
    );
    println!("CRC32:            Cabecera, chunks e índice verificados OK");
    Ok(())
}

/// Ejecuta el subcomando elegido por el usuario (o abre el menú interactivo si no hay args).
pub fn run_cli() -> Result<(), String> {
    let cli = Cli::parse();

    let Some(command) = cli.command else {
        return run_interactive_menu();
    };

    match command {
        Commands::Menu => run_interactive_menu(),

        Commands::Doctor => run_doctor(),

        Commands::View {
            input,
            width,
            once,
            max_frames,
        } => view_sticker(&input, width, !once, max_frames),

        Commands::Encode {
            input,
            output,
            preset,
            scene,
            fps,
            start,
            duration,
            frames,
            epsilon,
            gop,
            clean_alpha,
            no_audio,
        } => {
            let (w, h) = preset.to_dims();
            let opts = EncodeOptions {
                epsilon,
                gop_size: gop,
                clean_alpha,
                loop_playback: true,
            };
            match input {
                Some(path) => encode_video_streaming_to_file(
                    &path,
                    &output,
                    w,
                    h,
                    fps,
                    start,
                    duration,
                    frames,
                    !no_audio,
                    &opts,
                ),
                None => encode_synthetic_streaming(
                    scene.into(),
                    &output,
                    w,
                    h,
                    fps,
                    frames,
                    !no_audio,
                    &opts,
                ),
            }
        }

        Commands::Image {
            input,
            output,
            preset,
            crop,
            text,
            text_pos,
            text_scale,
            text_color,
            outline_color,
            quality,
            lossless,
            clean_alpha,
            audio,
            audio_start,
            audio_duration,
            audio_quality,
            audio_rate,
            mono,
        } => encode_image_command(
            &input,
            &output,
            preset,
            crop.as_deref(),
            text.as_deref(),
            text_pos,
            text_scale,
            &text_color,
            &outline_color,
            quality,
            lossless,
            clean_alpha,
            audio.as_deref(),
            audio_start,
            audio_duration,
            audio_quality,
            audio_rate,
            mono,
        ),

        Commands::Decode { input, output } => {
            let bytes = fs::read(&input)
                .map_err(|e| format!("No se pudo leer {}: {e}", input.display()))?;
            let t0 = Instant::now();
            let decoded = decode_sticker(&bytes)?;
            let elapsed_ms = t0.elapsed().as_secs_f64() * 1000.0;
            let fps_dec = decoded.frames.len() as f64 / (elapsed_ms / 1000.0).max(0.0001);
            let key_count = decoded.index.iter().filter(|e| e.is_keyframe).count();

            println!(
                "Decodificado OK: {}x{}, {} frames ({} I-frames indexados), audio={} | {:.1} ms ({:.1} fps de decode)",
                decoded.header.width,
                decoded.header.height,
                decoded.frames.len(),
                key_count,
                decoded
                    .audio
                    .as_ref()
                    .map(|a| format!("{}ch {}Hz ({} muestras)", a.channels, a.sample_rate, a.samples.len()))
                    .unwrap_or_else(|| "no".into()),
                elapsed_ms,
                fps_dec
            );

            if let Some(out_path) = output {
                let ext = out_path
                    .extension()
                    .and_then(|e| e.to_str())
                    .unwrap_or("")
                    .to_ascii_lowercase();
                let is_img = matches!(ext.as_str(), "png" | "jpg" | "jpeg" | "webp" | "bmp");
                if decoded.frames.len() == 1 && is_img {
                    export_image_via_ffmpeg(
                        &out_path,
                        decoded.header.width,
                        decoded.header.height,
                        &decoded.frames[0],
                    )?;
                    println!("Exportada imagen de inspección en {}", out_path.display());
                } else {
                    export_video_via_ffmpeg(
                        &out_path,
                        decoded.header.width,
                        decoded.header.height,
                        decoded.header.fps_num,
                        decoded.header.fps_den,
                        &decoded.frames,
                        decoded.audio.as_ref(),
                    )?;
                    println!("Exportado video de inspección en {}", out_path.display());
                }
            }
            Ok(())
        }

        Commands::Info { input } => print_sticker_info(&input),

        Commands::Bench {
            input,
            preset,
            scene,
            fps,
            start,
            frames,
            no_external,
        } => {
            let (w, h) = preset.to_dims();
            let (sticker, title) = match input {
                Some(path) => {
                    let s = load_video_via_ffmpeg(&path, w, h, fps, start, frames, true)?;
                    (s, format!("Video real ({})", path.display()))
                }
                None => {
                    let sc: SyntheticScene = scene.into();
                    let label = match sc {
                        SyntheticScene::Grafico => "Sintético gráfico (sticker transparente)",
                        SyntheticScene::Video => "Sintético tipo video (degradado + movimiento)",
                    };
                    (generate_synthetic_sticker(sc, w, h, frames, fps, true), label.into())
                }
            };
            run_benchmark(&sticker, &title, !no_external)
        }
    }
}
