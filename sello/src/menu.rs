//! Interfaz interactiva de consola (`sello` o `sello menu`) pensada para Termux.
//!
//! Permite desde el teléfono, sin recordar comandos largos:
//! 1. Elegir un video de la galería de Android (`DCIM`, `Movies`, `Download`, `Pictures`).
//! 2. Configurar resolución (`256`, `512`, `1024`), FPS (`1..=60`), inicio, duración,
//!    calidad (`lossless` o `near-lossless ε`), audio y limpieza de alpha.
//! 3. Codificar en **streaming** (RAM mínima) con barra de progreso en vivo.
//! 4. Reproducir cualquier `.sllo` en el visor ANSI TrueColor nativo.
//! 5. Inspeccionar, hacer benchmarks y ejecutar `sello doctor`.

use std::fs;
use std::io::{self, Write};
use std::path::{Path, PathBuf};

use crate::bench::run_benchmark;
use crate::bench::synthetic::{SyntheticScene, generate_synthetic_sticker};
use crate::cli::{encode_synthetic_streaming, encode_video_streaming_to_file, load_video_via_ffmpeg, print_sticker_info};
use crate::codec::EncodeOptions;
use crate::container::ResolutionPreset;
use crate::doctor::{default_stickers_dir, run_doctor};
use crate::viewer::view_sticker;

fn prompt_line(label: &str, default_val: &str) -> Result<String, String> {
    if default_val.is_empty() {
        print!("{label}: ");
    } else {
        print!("{label} [{default_val}]: ");
    }
    io::stdout()
        .flush()
        .map_err(|e| format!("Error mostrando prompt: {e}"))?;
    let mut line = String::new();
    io::stdin()
        .read_line(&mut line)
        .map_err(|e| format!("Error leyendo entrada: {e}"))?;
    let trimmed = line.trim();
    if trimmed.is_empty() {
        Ok(default_val.to_string())
    } else {
        Ok(trimmed.to_string())
    }
}

fn prompt_yes_no(label: &str, default_yes: bool) -> Result<bool, String> {
    let hint = if default_yes { "S/n" } else { "s/N" };
    let ans = prompt_line(&format!("{label} ({hint})"), "")?;
    if ans.is_empty() {
        return Ok(default_yes);
    }
    let lower = ans.to_ascii_lowercase();
    Ok(matches!(lower.as_str(), "s" | "si" | "sí" | "y" | "yes" | "1"))
}

fn is_ext(path: &Path, exts: &[&str]) -> bool {
    path.extension()
        .and_then(|e| e.to_str())
        .map(|ext| exts.iter().any(|k| ext.eq_ignore_ascii_case(k)))
        .unwrap_or(false)
}

/// Busca archivos con ciertas extensiones en carpetas típicas de galería de Termux y local.
fn scan_files(dirs: &[PathBuf], exts: &[&str], limit: usize) -> Vec<PathBuf> {
    let mut found = Vec::new();
    for dir in dirs {
        if !dir.exists() {
            continue;
        }
        let Ok(entries) = fs::read_dir(dir) else {
            continue;
        };
        for entry in entries.flatten() {
            let p = entry.path();
            if p.is_file() && is_ext(&p, exts) {
                found.push(p);
                if found.len() >= limit {
                    return found;
                }
            }
        }
    }
    found.sort();
    found
}

fn gallery_dirs() -> Vec<PathBuf> {
    let mut dirs = vec![PathBuf::from(".")];
    if let Some(home) = std::env::var_os("HOME") {
        let h = PathBuf::from(home);
        dirs.push(h.join("storage").join("dcim").join("Camera"));
        dirs.push(h.join("storage").join("movies"));
        dirs.push(h.join("storage").join("downloads"));
        dirs.push(h.join("storage").join("shared").join("DCIM").join("Camera"));
        dirs.push(h.join("storage").join("shared").join("Movies"));
        dirs.push(h.join("storage").join("shared").join("Download"));
        dirs.push(h.join("storage").join("shared").join("Pictures"));
        dirs.push(h.join("storage").join("shared").join("Stickers"));
    }
    dirs
}

fn sticker_dirs() -> Vec<PathBuf> {
    let mut dirs = vec![PathBuf::from("."), PathBuf::from("Stickers")];
    if let Some(home) = std::env::var_os("HOME") {
        dirs.push(PathBuf::from(home).join("storage").join("shared").join("Stickers"));
    }
    dirs
}

fn pick_file(label: &str, dirs: &[PathBuf], exts: &[&str]) -> Result<Option<PathBuf>, String> {
    let files = scan_files(dirs, exts, 25);
    println!("\n--- {label} ---");
    if files.is_empty() {
        println!("No se encontraron archivos automáticamente en las carpetas revisadas.");
    } else {
        for (i, f) in files.iter().enumerate() {
            let size_kb = fs::metadata(f).map(|m| m.len() as f64 / 1024.0).unwrap_or(0.0);
            println!("  {:>2}. {} ({:.1} KB)", i + 1, f.display(), size_kb);
        }
    }
    let choice = prompt_line("Escribe el número o pega la ruta completa (vacío para cancelar)", "")?;
    if choice.is_empty() {
        return Ok(None);
    }
    if let Ok(idx) = choice.parse::<usize>()
        && idx >= 1
        && idx <= files.len()
    {
        return Ok(Some(files[idx - 1].clone()));
    }
    let path = PathBuf::from(choice);
    if !path.exists() {
        return Err(format!("El archivo no existe: {}", path.display()));
    }
    Ok(Some(path))
}

fn wizard_convert() -> Result<(), String> {
    let video_exts = ["mp4", "mov", "mkv", "webm", "gif", "avi", "3gp", "m4v"];
    let Some(input_path) = pick_file("Elegir video de tu galería o carpeta actual", &gallery_dirs(), &video_exts)? else {
        return Ok(());
    };

    println!("\nResolución del sticker:");
    println!("  1. Pequeño (256x256) - rápido y ligero");
    println!("  2. Típico  (512x512) - estándar");
    println!("  3. Grande  (1024x1024) - máxima nitidez");
    let res_choice = prompt_line("Elige opción", "2")?;
    let (w, h) = match res_choice.as_str() {
        "1" => ResolutionPreset::Pequeno.dimensions().unwrap(),
        "3" => ResolutionPreset::Grande.dimensions().unwrap(),
        _ => ResolutionPreset::Tipico.dimensions().unwrap(),
    };

    let fps: u32 = prompt_line("FPS objetivo (1..=60)", "30")?
        .parse()
        .unwrap_or(30)
        .clamp(1, 60);

    let start_secs: f64 = prompt_line("Segundo de inicio", "0")?
        .parse::<f64>()
        .unwrap_or(0.0)
        .max(0.0);

    let dur_input = prompt_line("Duración en segundos (1..=60)", "5")?;
    let duration_secs: f64 = dur_input.parse::<f64>().unwrap_or(5.0).clamp(0.1, 60.0);
    let max_frames = ((duration_secs * fps as f64).round() as u32).clamp(1, fps * 60);

    let epsilon: u8 = prompt_line("Calidad: 0 = lossless exacto, 1..=8 = near-lossless mínimo", "0")?
        .parse()
        .unwrap_or(0)
        .min(8);

    let include_audio = prompt_yes_no("¿Incluir audio?", true)?;
    let clean_alpha = prompt_yes_no("¿Limpiar RGB oculto donde alpha=0?", false)?;

    let out_dir = default_stickers_dir();
    let _ = fs::create_dir_all(&out_dir);
    let stem = input_path
        .file_stem()
        .and_then(|s| s.to_str())
        .unwrap_or("sticker");
    let default_name = format!(
        "{stem}_{w}x{h}_{fps}fps_{}.sllo",
        if include_audio { "audio" } else { "mudo" }
    );
    let default_out = out_dir.join(default_name);
    let out_str = prompt_line("Archivo de salida", &default_out.to_string_lossy())?;
    let output_path = PathBuf::from(out_str);
    if let Some(parent) = output_path.parent()
        && !parent.as_os_str().is_empty()
    {
        let _ = fs::create_dir_all(parent);
    }

    let opts = EncodeOptions {
        epsilon,
        gop_size: fps.min(60) as u16,
        clean_alpha,
        loop_playback: true,
    };

    println!("\nIniciando codificación en streaming (RAM mínima)...");
    encode_video_streaming_to_file(
        &input_path,
        &output_path,
        w,
        h,
        fps,
        start_secs,
        Some(duration_secs),
        max_frames,
        include_audio,
        &opts,
    )?;

    let _ = print_sticker_info(&output_path);

    if prompt_yes_no("¿Abrir ahora en el visor nativo de terminal?", true)? {
        view_sticker(&output_path, None, true, None)?;
    }

    Ok(())
}

fn wizard_view() -> Result<(), String> {
    let Some(path) = pick_file("Elegir sticker .sllo para ver", &sticker_dirs(), &["sllo"])? else {
        return Ok(());
    };
    view_sticker(&path, None, true, None)
}

fn wizard_info() -> Result<(), String> {
    let Some(path) = pick_file("Elegir sticker .sllo para inspeccionar", &sticker_dirs(), &["sllo"])? else {
        return Ok(());
    };
    print_sticker_info(&path)
}

fn wizard_bench() -> Result<(), String> {
    let use_real = prompt_yes_no("¿Usar un video real de tu galería?", false)?;
    let (w, h) = match prompt_line("Resolución (1=256x256, 2=512x512, 3=1024x1024)", "1")?.as_str() {
        "2" => ResolutionPreset::Tipico.dimensions().unwrap(),
        "3" => ResolutionPreset::Grande.dimensions().unwrap(),
        _ => ResolutionPreset::Pequeno.dimensions().unwrap(),
    };
    let fps: u32 = prompt_line("FPS", "30")?.parse().unwrap_or(30).clamp(1, 60);
    let frames: u32 = prompt_line("Cantidad de frames (recomendado 15..=60 en móvil)", "20")?
        .parse()
        .unwrap_or(20)
        .clamp(1, 3600);
    let compare_ext = prompt_yes_no("¿Comparar contra WebP lossless, APNG, GIF, VP9 y H.264?", true)?;

    if use_real {
        let video_exts = ["mp4", "mov", "mkv", "webm", "gif", "avi", "3gp", "m4v"];
        let Some(path) = pick_file("Elegir video para benchmark", &gallery_dirs(), &video_exts)? else {
            return Ok(());
        };
        let input = load_video_via_ffmpeg(&path, w, h, fps, 0.0, frames, true)?;
        run_benchmark(&input, &format!("Video real ({})", path.display()), compare_ext)
    } else {
        let scene = match prompt_line("Escena (1=Gráfico transparente, 2=Tipo video)", "1")?.as_str() {
            "2" => SyntheticScene::Video,
            _ => SyntheticScene::Grafico,
        };
        let sticker = generate_synthetic_sticker(scene, w, h, frames, fps, true);
        run_benchmark(&sticker, "Escena sintética desde menú", compare_ext)
    }
}

/// Menú principal interactivo de Sello para Termux y consola.
pub fn run_interactive_menu() -> Result<(), String> {
    loop {
        println!("\n==========================================");
        println!("   SELLO (.sllo) - Stickers Animados");
        println!("==========================================");
        println!("  1. Convertir video de galería a .sllo");
        println!("  2. Ver sticker .sllo (visor nativo)");
        println!("  3. Inspeccionar archivo .sllo (info)");
        println!("  4. Ejecutar benchmark / comparativa");
        println!("  5. Diagnóstico del dispositivo (doctor)");
        println!("  6. Generar sticker sintético rápido");
        println!("  0. Salir");
        let opt = prompt_line("Selecciona una opción", "1")?;

        let res = match opt.as_str() {
            "1" => wizard_convert(),
            "2" => wizard_view(),
            "3" => wizard_info(),
            "4" => wizard_bench(),
            "5" => run_doctor(),
            "6" => {
                let dir = default_stickers_dir();
                let _ = fs::create_dir_all(&dir);
                let out = dir.join("demo_sello_256_60fps.sllo");
                let opts = EncodeOptions {
                    epsilon: 0,
                    gop_size: 30,
                    clean_alpha: true,
                    loop_playback: true,
                };
                encode_synthetic_streaming(SyntheticScene::Grafico, &out, 256, 256, 60, 60, true, &opts)?;
                let _ = print_sticker_info(&out);
                Ok(())
            }
            "0" | "q" | "salir" => break,
            _ => {
                println!("Opción no válida.");
                Ok(())
            }
        };

        if let Err(err) = res {
            eprintln!("Error: {err}");
        }
    }
    Ok(())
}
