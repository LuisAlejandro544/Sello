//! Diagnóstico del entorno (`sello doctor`) para Termux, Android, Linux y escritorio.
//!
//! Comprueba arquitectura (32 o 64 bits), núcleos de CPU, memoria RAM disponible,
//! permisos de almacenamiento en Termux y disponibilidad de `ffmpeg` junto con los
//! códecs externos usados solo para leer videos y ejecutar comparativas.

use std::fs;
use std::path::Path;
use std::process::Command;

/// Detecta si el CLI está corriendo dentro de Termux.
pub fn is_termux() -> bool {
    std::env::var_os("TERMUX_VERSION").is_some()
        || Path::new("/data/data/com.termux/files/usr/bin/pkg").exists()
}

/// Devuelve la carpeta recomendada para guardar stickers en el dispositivo actual.
pub fn default_stickers_dir() -> std::path::PathBuf {
    if let Some(home) = std::env::var_os("HOME") {
        let shared = Path::new(&home).join("storage").join("shared").join("Stickers");
        if Path::new(&home).join("storage").join("shared").exists() {
            return shared;
        }
    }
    std::path::PathBuf::from("Stickers")
}

/// Lee memoria total y disponible desde `/proc/meminfo` (Linux / Android / Termux).
fn read_meminfo_mb() -> Option<(u64, u64)> {
    let text = fs::read_to_string("/proc/meminfo").ok()?;
    let mut total_kb = None;
    let mut avail_kb = None;
    for line in text.lines() {
        if let Some(rest) = line.strip_prefix("MemTotal:") {
            total_kb = rest.split_whitespace().next()?.parse::<u64>().ok();
        } else if let Some(rest) = line.strip_prefix("MemAvailable:") {
            avail_kb = rest.split_whitespace().next()?.parse::<u64>().ok();
        }
    }
    Some((total_kb? / 1024, avail_kb.unwrap_or(0) / 1024))
}

fn check_ffmpeg_encoder(encoders_output: &str, name: &str) -> bool {
    encoders_output
        .lines()
        .any(|line| line.split_whitespace().nth(1) == Some(name))
}

/// Imprime un informe legible y rápido del dispositivo y dependencias externas.
pub fn run_doctor() -> Result<(), String> {
    let bits = usize::BITS;
    let arch = std::env::consts::ARCH;
    let os = std::env::consts::OS;
    let cores = std::thread::available_parallelism()
        .map(|n| n.get())
        .unwrap_or(1);

    println!("=== Diagnóstico Sello Doctor ===");
    println!("Sistema / Arch:   {os} / {arch} ({bits} bits)");
    println!("Núcleos CPU:      {cores}");
    if let Some((total_mb, avail_mb)) = read_meminfo_mb() {
        println!("Memoria RAM:      {avail_mb} MB libres / {total_mb} MB totales");
    } else {
        println!("Memoria RAM:      (no disponible en este sistema)");
    }

    let termux = is_termux();
    println!("Entorno Termux:   {}", if termux { "Sí" } else { "No" });
    if termux {
        let storage_ok = std::env::var_os("HOME")
            .map(|h| Path::new(&h).join("storage").join("shared").exists())
            .unwrap_or(false);
        println!(
            "Permiso galería:  {}",
            if storage_ok {
                "OK (~/storage/shared accesible)"
            } else {
                "Pendiente (ejecuta: termux-setup-storage)"
            }
        );
    }
    println!("Carpeta Stickers: {}", default_stickers_dir().display());
    println!("Núcleo .sllo:     OK (100% Rust entero, sin depender de FFmpeg)");

    println!("\n--- Puente externo FFmpeg (solo lectura/exportación/bench) ---");
    match Command::new("ffmpeg").arg("-version").output() {
        Ok(out) if out.status.success() => {
            let first = String::from_utf8_lossy(&out.stdout)
                .lines()
                .next()
                .unwrap_or("versión desconocida")
                .to_string();
            println!("FFmpeg:           OK ({first})");

            if let Ok(enc_out) = Command::new("ffmpeg")
                .args(["-hide_banner", "-encoders"])
                .output()
            {
                let text = String::from_utf8_lossy(&enc_out.stdout);
                for (label, enc) in [
                    ("WebP lossless", "libwebp"),
                    ("APNG", "apng"),
                    ("GIF", "gif"),
                    ("WebM VP9", "libvpx-vp9"),
                    ("H.264 RGB", "libx264rgb"),
                    ("H.264 MP4", "libx264"),
                    ("Audio AAC", "aac"),
                ] {
                    let ok = check_ffmpeg_encoder(&text, enc);
                    println!(
                        "  - {:<14} {}",
                        format!("{label}:"),
                        if ok { "OK" } else { "no disponible" }
                    );
                }
            }
        }
        _ => {
            println!("FFmpeg:           NO encontrado en PATH");
            if termux {
                println!("  Instálalo con:  pkg install ffmpeg");
            } else {
                println!("  (encode/decode directo de .sllo funciona sin FFmpeg; es necesario para leer videos .mp4)");
            }
        }
    }

    Ok(())
}
