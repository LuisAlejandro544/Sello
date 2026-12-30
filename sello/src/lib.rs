//! Biblioteca núcleo del formato binario **Sello** (`.sllo`).
//!
//! Expone únicamente la matemática entera determinista, el contenedor verificable
//! por CRC32, el codificador/decodificador en streaming y el generador sintético
//! para pruebas y benchmarks. No incluye ni enlaza WebP, VP9, H.264 ni `ffmpeg`.

pub mod codec;
pub mod container;
pub mod entropy;
pub mod math;

#[path = "bench/synthetic.rs"]
pub mod synthetic;
