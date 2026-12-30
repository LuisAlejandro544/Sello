//! Punto de entrada de la herramienta CLI **Sello** (`.sllo`).
//!
//! Organiza el proyecto de forma modular:
//! - `math`: transformadas y predictores enteros puros (sin punto flotante).
//! - `entropy`: codificadores propios (`RLE0+Rice`, `LZ-Sello`, `rANS`).
//! - `container`: formato binario `.sllo`, cabecera de 48 bytes, chunks e índice CRC32.
//! - `codec`: codificador/decodificador streaming (baja RAM) de stickers animados con audio.
//! - `bench`: comparativa frente a WebP lossless y contenedores de stickers de video.
//! - `progress`: barra de progreso en vivo en consola.
//! - `doctor`: diagnóstico de dispositivo, arquitectura (32/64 bits), Termux y FFmpeg.
//! - `viewer`: visor nativo ANSI TrueColor de medios bloques (`▀`) en streaming.
//! - `menu`: interfaz interactiva de consola para elegir videos de la galería en Termux.
//! - `image_edit`: recorte, escalado proporcional y texto bitmap para stickers de imagen.

use sello::{codec, container, entropy, math};

mod bench;
mod cli;
mod doctor;
mod image_edit;
mod menu;
mod progress;
mod viewer;

fn main() {
    if let Err(err) = cli::run_cli() {
        eprintln!("Error: {err}");
        std::process::exit(1);
    }
}

#[cfg(test)]
mod tests {
    use std::io::Cursor;

    use crate::bench::synthetic::{SyntheticScene, generate_synthetic_sticker};
    use crate::codec::{
        EncodeOptions, StreamEncoder, compare_audio_pcm16, compare_frames_rgba, decode_sticker,
        encode_sticker, inspect_sticker,
    };
    use crate::viewer::render_frame_ansi;

    #[test]
    fn pipeline_completo_lossless_video_y_audio_es_exacto() {
        let input = generate_synthetic_sticker(SyntheticScene::Grafico, 128, 128, 8, 60, true);
        let opts = EncodeOptions::default();
        let encoded = encode_sticker(&input, &opts).unwrap();

        let info = inspect_sticker(&encoded).unwrap();
        assert_eq!(info.header.frame_count, 8);
        assert_eq!(info.header.audio_channels, 2);

        let decoded = decode_sticker(&encoded).unwrap();
        let q = compare_frames_rgba(&input.frames, &decoded.frames).unwrap();
        assert!(q.bit_exact, "Se esperaba reconstrucción bit a bit exacta");

        let (audio_ok, audio_max) = compare_audio_pcm16(
            &input.audio.as_ref().unwrap().samples,
            &decoded.audio.as_ref().unwrap().samples,
        )
        .unwrap();
        assert!(audio_ok, "Error máximo en audio inesperado: {audio_max}");
    }

    #[test]
    fn streaming_encoder_produce_archivo_identico_y_exacto() {
        let input = generate_synthetic_sticker(SyntheticScene::Video, 64, 64, 5, 30, true);
        let opts = EncodeOptions {
            epsilon: 0,
            gop_size: 3,
            clean_alpha: false,
            loop_playback: true,
        };

        let mut cursor = Cursor::new(Vec::new());
        let mut enc = StreamEncoder::new(
            &mut cursor,
            input.width,
            input.height,
            input.fps_num,
            input.fps_den,
            input.audio.clone(),
            &opts,
        )
        .unwrap();
        for f in &input.frames {
            enc.push_frame(f).unwrap();
        }
        let stats = enc.finish().unwrap();
        assert_eq!(stats.frame_count, 5);

        let streamed = cursor.into_inner();
        let batch = encode_sticker(&input, &opts).unwrap();
        assert_eq!(streamed, batch);

        let decoded = decode_sticker(&streamed).unwrap();
        let q = compare_frames_rgba(&input.frames, &decoded.frames).unwrap();
        assert!(q.bit_exact);
    }

    #[test]
    fn pipeline_completo_near_lossless_respeta_epsilon() {
        let input = generate_synthetic_sticker(SyntheticScene::Video, 96, 96, 6, 30, false);
        let eps = 2u8;
        let opts = EncodeOptions {
            epsilon: eps,
            gop_size: 4,
            clean_alpha: true,
            loop_playback: true,
        };
        let encoded = encode_sticker(&input, &opts).unwrap();
        let decoded = decode_sticker(&encoded).unwrap();
        let q = compare_frames_rgba(&input.frames, &decoded.frames).unwrap();
        assert!(
            q.max_error <= eps,
            "MaxError {} superó epsilon {}",
            q.max_error,
            eps
        );
    }

    #[test]
    fn visor_ansi_renderiza_medios_bloques() {
        let frame = vec![255u8, 0, 0, 255, 0, 255, 0, 128, 0, 0, 255, 0, 255, 255, 0, 255];
        let rendered = render_frame_ansi(&frame, 2, 2, 2, 2);
        assert!(rendered.contains('▀'));
        assert!(rendered.contains("\x1b[38;2;"));
    }
}
