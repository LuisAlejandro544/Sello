//! Módulo `math`: reúne toda la matemática entera propia del formato Sello.
//!
//! No utiliza aritmética de punto flotante en ninguna transformación ni predictor,
//! garantizando resultados idénticos bit a bit en procesadores de 32 bits, 64 bits
//! y futuros destinos WebAssembly.

pub mod audio_lpc;
pub mod color;
pub mod lossy;
pub mod lossy_intra;
pub mod motion;
pub mod predict;
