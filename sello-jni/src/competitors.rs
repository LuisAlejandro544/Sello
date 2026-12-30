//! Códecs competidores reales aislados exclusivamente para Benchmarks en Android.
//!
//! Ninguno de estos formatos forma parte de `.sllo`: se ejecutan sobre exactamente
//! los mismos fotogramas `RGBA8` para ofrecer una comparativa justa y verificable:
//! - **APNG lossless** mediante el crate permisivo `png` (`MIT OR Apache-2.0`).
//! - **GIF animado** mediante el crate permisivo `gif` (`MIT OR Apache-2.0`).

use std::io::Cursor;
use std::time::Instant;

use gif::{ColorOutput, DecodeOptions, Encoder as GifEncoder, Frame as GifFrame, Repeat};
use png::{BitDepth, ColorType, Compression, Encoder as PngEncoder};
use sello::codec::{StickerInput, compare_frames_rgba};

use crate::json::{escape, fmt_psnr_json};

/// Resultado estandarizado de un benchmark en formato JSON para Kotlin.
pub fn format_bench_json(
    id: &str,
    label: &str,
    category: &str,
    bytes: usize,
    raw_bytes: usize,
    encode_ms: f64,
    decode_ms: f64,
    bit_exact: bool,
    max_error: u8,
    mae: f64,
    psnr_db: f64,
    has_audio: bool,
    license: &str,
    note: &str,
) -> String {
    let ratio = if bytes > 0 {
        raw_bytes as f64 / bytes as f64
    } else {
        0.0
    };
    format!(
        "{{\"ok\":true,\"id\":\"{}\",\"label\":\"{}\",\"category\":\"{}\",\"available\":true,\"bytes\":{},\"rawBytes\":{},\"ratio\":{:.4},\"encodeMs\":{:.3},\"decodeMs\":{:.3},\"bitExact\":{},\"maxError\":{},\"mae\":{:.6},\"psnrDb\":{},\"hasAudio\":{},\"license\":\"{}\",\"note\":\"{}\"}}",
        escape(id),
        escape(label),
        escape(category),
        bytes,
        raw_bytes,
        ratio,
        encode_ms,
        decode_ms,
        bit_exact,
        max_error,
        mae,
        fmt_psnr_json(psnr_db),
        has_audio,
        escape(license),
        escape(note),
    )
}

/// Ejecuta encode + decode real de **APNG animado sin pérdida** (`png 0.18.1`).
pub fn bench_apng(input: &StickerInput) -> Result<String, String> {
    let frame_count = input.frames.len() as u32;
    if frame_count == 0 {
        return Err("No hay fotogramas para APNG".into());
    }
    let width = input.width as u32;
    let height = input.height as u32;
    let raw_bytes = input.frames.iter().map(|f| f.len()).sum::<usize>();
    let delay_num = input.fps_den.min(u16::MAX as u32).max(1) as u16;
    let delay_den = input.fps_num.min(u16::MAX as u32).max(1) as u16;

    // 1. Codificación APNG real (RGBA8 sin pérdida).
    let t_enc = Instant::now();
    let mut encoded = Vec::with_capacity(raw_bytes / 2);
    {
        let mut enc = PngEncoder::new(&mut encoded, width, height);
        enc.set_color(ColorType::Rgba);
        enc.set_depth(BitDepth::Eight);
        enc.set_compression(Compression::Fast);
        enc.set_animated(frame_count, 0)
            .map_err(|e| format!("Error configurando APNG: {e}"))?;
        let mut writer = enc
            .write_header()
            .map_err(|e| format!("Error escribiendo cabecera APNG: {e}"))?;
        for frame in &input.frames {
            writer
                .set_frame_delay(delay_num, delay_den)
                .map_err(|e| format!("Error configurando retardo APNG: {e}"))?;
            writer
                .write_image_data(frame)
                .map_err(|e| format!("Error escribiendo frame APNG: {e}"))?;
        }
        writer
            .finish()
            .map_err(|e| format!("Error finalizando APNG: {e}"))?;
    }
    let encode_ms = t_enc.elapsed().as_secs_f64() * 1000.0;

    // 2. Decodificación APNG real para medir tiempo y fidelidad exacta.
    let t_dec = Instant::now();
    let mut decoded_frames = Vec::with_capacity(input.frames.len());
    {
        let decoder = png::Decoder::new(Cursor::new(&encoded));
        let mut reader = decoder
            .read_info()
            .map_err(|e| format!("Error leyendo APNG: {e}"))?;
        let buf_len = reader
            .output_buffer_size()
            .ok_or_else(|| "Tamaño de buffer APNG desconocido".to_string())?;
        let mut frame_buf = vec![0u8; buf_len];
        for _ in 0..input.frames.len() {
            let info = reader
                .next_frame(&mut frame_buf)
                .map_err(|e| format!("Error decodificando frame APNG: {e}"))?;
            decoded_frames.push(frame_buf[..info.buffer_size()].to_vec());
        }
    }
    let decode_ms = t_dec.elapsed().as_secs_f64() * 1000.0;

    let q = compare_frames_rgba(&input.frames, &decoded_frames)?;
    Ok(format_bench_json(
        "apng_lossless",
        "APNG Lossless",
        "competitor",
        encoded.len(),
        raw_bytes,
        encode_ms,
        decode_ms,
        q.bit_exact,
        q.max_error,
        q.mae,
        q.psnr_db,
        false,
        "MIT / Apache-2.0",
        "RGBA8 sin pérdida (sin audio)",
    ))
}

/// Ejecuta encode + decode real de **GIF animado** (`gif 0.14.2`, paleta 256 + LZW).
pub fn bench_gif(input: &StickerInput) -> Result<String, String> {
    if input.frames.is_empty() {
        return Err("No hay fotogramas para GIF".into());
    }
    let width = input.width;
    let height = input.height;
    let raw_bytes = input.frames.iter().map(|f| f.len()).sum::<usize>();
    // El retardo de GIF usa centésimas de segundo (10 ms).
    let delay_cs = ((100u64 * input.fps_den as u64) / input.fps_num.max(1) as u64)
        .clamp(1, u16::MAX as u64) as u16;

    // 1. Codificación GIF real (cuantización NeuQuant a 256 colores + transparencia 1 bit).
    let t_enc = Instant::now();
    let mut encoded = Vec::with_capacity(raw_bytes / 4);
    {
        let mut enc = GifEncoder::new(&mut encoded, width, height, &[])
            .map_err(|e| format!("Error inicializando GIF: {e}"))?;
        enc.set_repeat(Repeat::Infinite)
            .map_err(|e| format!("Error configurando bucle GIF: {e}"))?;
        for orig in &input.frames {
            let mut copy = orig.clone();
            let mut frame = GifFrame::from_rgba(width, height, &mut copy);
            frame.delay = delay_cs;
            enc.write_frame(&frame)
                .map_err(|e| format!("Error escribiendo frame GIF: {e}"))?;
        }
    }
    let encode_ms = t_enc.elapsed().as_secs_f64() * 1000.0;

    // 2. Decodificación GIF real expandiendo a RGBA para comparar con el original.
    let t_dec = Instant::now();
    let mut decoded_frames = Vec::with_capacity(input.frames.len());
    {
        let mut opts = DecodeOptions::new();
        opts.set_color_output(ColorOutput::RGBA);
        let mut decoder = opts
            .read_info(Cursor::new(&encoded))
            .map_err(|e| format!("Error leyendo GIF: {e}"))?;
        while let Some(frame) = decoder
            .read_next_frame()
            .map_err(|e| format!("Error decodificando frame GIF: {e}"))?
        {
            decoded_frames.push(frame.buffer.to_vec());
        }
    }
    let decode_ms = t_dec.elapsed().as_secs_f64() * 1000.0;

    if decoded_frames.len() != input.frames.len() {
        return Err(format!(
            "GIF devolvió {} fotogramas en lugar de {}",
            decoded_frames.len(),
            input.frames.len()
        ));
    }

    let q = compare_frames_rgba(&input.frames, &decoded_frames)?;
    Ok(format_bench_json(
        "gif_lzw",
        "GIF Animado",
        "competitor",
        encoded.len(),
        raw_bytes,
        encode_ms,
        decode_ms,
        q.bit_exact,
        q.max_error,
        q.mae,
        q.psnr_db,
        false,
        "MIT / Apache-2.0",
        "Paleta 256 colores + LZW (sin audio)",
    ))
}
