//! Módulo `bench`: mide peso, velocidad de codificación/decodificación y fidelidad
//! de **Sello** frente a WebP lossless (máxima compresión), APNG, GIF, WebM VP9 lossless
//! y MP4 H.264 lossless.
//!
//! `ffmpeg` se invoca exclusivamente como proceso externo para generar los archivos de
//! comparación; el formato Sello no contiene ni enlaza ninguna librería WebP o de video.

pub mod synthetic;

use std::fs;
use std::io::Write;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::time::{Instant, SystemTime, UNIX_EPOCH};

use crate::codec::{
    EncodeOptions, StickerInput, compare_audio_pcm16, compare_frames_rgba, decode_sticker,
    encode_sticker,
};

#[derive(Debug, Clone)]
struct BenchRow {
    label: String,
    bytes: usize,
    raw_bytes: usize,
    encode_ms: f64,
    decode_ms: Option<f64>,
    fidelity: String,
}

fn temp_bench_dir() -> PathBuf {
    let stamp = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_nanos())
        .unwrap_or(0);
    std::env::temp_dir().join(format!("sello_bench_{stamp}"))
}

fn run_ffmpeg_comparison(
    label: &str,
    input: &StickerInput,
    raw_bytes: usize,
    out_path: &Path,
    extra_args: &[&str],
) -> Result<BenchRow, String> {
    let fps_str = format!("{}/{}", input.fps_num, input.fps_den);
    let size_str = format!("{}x{}", input.width, input.height);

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
    ])
    .args(extra_args)
    .arg(out_path)
    .stdin(Stdio::piped())
    .stdout(Stdio::null())
    .stderr(Stdio::piped());

    let start = Instant::now();
    let mut child = cmd
        .spawn()
        .map_err(|e| format!("No se pudo lanzar ffmpeg para {label}: {e}"))?;

    if let Some(mut stdin) = child.stdin.take() {
        for frame in &input.frames {
            stdin
                .write_all(frame)
                .map_err(|e| format!("Error escribiendo frames a ffmpeg ({label}): {e}"))?;
        }
    }

    let output = child
        .wait_with_output()
        .map_err(|e| format!("Error esperando a ffmpeg ({label}): {e}"))?;
    let encode_ms = start.elapsed().as_secs_f64() * 1000.0;

    if !output.status.success() {
        let stderr = String::from_utf8_lossy(&output.stderr);
        return Err(format!("ffmpeg falló para {label}: {}", stderr.trim()));
    }

    let bytes = fs::metadata(out_path)
        .map_err(|e| format!("No se pudo leer tamaño de {}: {e}", out_path.display()))?
        .len() as usize;

    Ok(BenchRow {
        label: label.to_string(),
        bytes,
        raw_bytes,
        encode_ms,
        decode_ms: None,
        fidelity: "Externo (sin audio)".into(),
    })
}

/// Ejecuta el benchmark completo comparando Sello con WebP lossless y contenedores de video.
pub fn run_benchmark(input: &StickerInput, title: &str, compare_external: bool) -> Result<(), String> {
    let raw_video_bytes = input.frames.iter().map(|f| f.len()).sum::<usize>();
    let raw_audio_bytes = input
        .audio
        .as_ref()
        .map(|a| a.samples.len() * 2)
        .unwrap_or(0);
    let raw_total = raw_video_bytes + raw_audio_bytes;

    let mut rows = Vec::new();

    // 1. Sello Lossless (epsilon = 0)
    for (label, opts) in [
        (
            "Sello Lossless (ε=0)",
            EncodeOptions {
                epsilon: 0,
                gop_size: 30,
                clean_alpha: false,
                loop_playback: true,
            },
        ),
        (
            "Sello Lossless+AlphaClean",
            EncodeOptions {
                epsilon: 0,
                gop_size: 30,
                clean_alpha: true,
                loop_playback: true,
            },
        ),
        (
            "Sello Near-Lossless (ε=1)",
            EncodeOptions {
                epsilon: 1,
                gop_size: 30,
                clean_alpha: true,
                loop_playback: true,
            },
        ),
    ] {
        let t0 = Instant::now();
        let encoded = encode_sticker(input, &opts)?;
        let encode_ms = t0.elapsed().as_secs_f64() * 1000.0;

        let t1 = Instant::now();
        let decoded = decode_sticker(&encoded)?;
        let decode_ms = t1.elapsed().as_secs_f64() * 1000.0;

        let q = compare_frames_rgba(&input.frames, &decoded.frames)?;
        let audio_note = match (&input.audio, &decoded.audio) {
            (Some(orig), Some(dec)) => {
                let (ok, max_e) = compare_audio_pcm16(&orig.samples, &dec.samples)?;
                if ok {
                    " | audio exacto"
                } else {
                    let _ = max_e;
                    " | audio dif"
                }
            }
            _ => "",
        };

        let fidelity = if q.bit_exact {
            format!("EXACTO (MaxErr=0{audio_note})")
        } else {
            format!(
                "MaxErr={} MAE={:.3} PSNR={:.2}dB{audio_note}",
                q.max_error, q.mae, q.psnr_db
            )
        };

        rows.push(BenchRow {
            label: label.to_string(),
            bytes: encoded.len(),
            raw_bytes: raw_total,
            encode_ms,
            decode_ms: Some(decode_ms),
            fidelity,
        });
    }

    // 2. Comparativa externa con WebP lossless máxima compresión y contenedores de video.
    if compare_external {
        let ffmpeg_ok = Command::new("ffmpeg")
            .arg("-version")
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .status()
            .is_ok();

        if ffmpeg_ok {
            let dir = temp_bench_dir();
            let _ = fs::create_dir_all(&dir);

            let candidates: Vec<(&str, &str, Vec<&str>)> = vec![
                (
                    "WebP Lossless (lvl 6 máx)",
                    "out.webp",
                    vec![
                        "-c:v",
                        "libwebp",
                        "-lossless",
                        "1",
                        "-compression_level",
                        "6",
                        "-q:v",
                        "100",
                        "-loop",
                        "0",
                        "-an",
                    ],
                ),
                (
                    "APNG (lossless)",
                    "out.apng",
                    vec!["-c:v", "apng", "-plays", "0", "-f", "apng", "-an"],
                ),
                (
                    "GIF (paleta global)",
                    "out.gif",
                    vec!["-vf", "split[s0][s1];[s0]palettegen[p];[s1][p]paletteuse", "-an"],
                ),
                (
                    "WebM VP9 Lossless",
                    "out.webm",
                    vec![
                        "-c:v",
                        "libvpx-vp9",
                        "-lossless",
                        "1",
                        "-b:v",
                        "0",
                        "-cpu-used",
                        "4",
                        "-an",
                    ],
                ),
                (
                    "MP4 H.264 RGB (qp=0)",
                    "out.mp4",
                    vec![
                        "-c:v",
                        "libx264rgb",
                        "-qp",
                        "0",
                        "-preset",
                        "fast",
                        "-pix_fmt",
                        "rgb24",
                        "-an",
                    ],
                ),
            ];

            for (label, filename, args) in candidates {
                let path = dir.join(filename);
                match run_ffmpeg_comparison(label, input, raw_video_bytes, &path, &args) {
                    Ok(row) => rows.push(row),
                    Err(err) => eprintln!("[aviso] Omitiendo {label}: {err}"),
                }
            }

            let _ = fs::remove_dir_all(&dir);
        } else {
            eprintln!("[aviso] ffmpeg no está disponible; solo se ejecutó el benchmark interno de Sello.");
        }
    }

    println!("\n=== Benchmark Sello: {title} ===");
    println!(
        "Entrada: {}x{}, {} frames @ {:.2} fps | RAW video: {:.1} KB | RAW audio: {:.1} KB",
        input.width,
        input.height,
        input.frames.len(),
        input.fps_num as f64 / input.fps_den as f64,
        raw_video_bytes as f64 / 1024.0,
        raw_audio_bytes as f64 / 1024.0
    );
    println!(
        "{:<28} {:>10} {:>9} {:>10} {:>10}  {}",
        "Formato", "Tamaño", "Ratio", "Encode", "Decode", "Fidelidad"
    );
    println!("{}", "-".repeat(100));

    for row in rows {
        let ratio = row.raw_bytes as f64 / row.bytes.max(1) as f64;
        let dec_str = row
            .decode_ms
            .map(|ms| format!("{ms:.1} ms"))
            .unwrap_or_else(|| "-".into());
        println!(
            "{:<28} {:>7.1} KB {:>8.2}x {:>7.1} ms {:>10}  {}",
            row.label,
            row.bytes as f64 / 1024.0,
            ratio,
            row.encode_ms,
            dec_str,
            row.fidelity
        );
    }

    Ok(())
}
