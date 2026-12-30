//! Codificador y decodificador **`submodo 7`** (`YCoCg-R + Intra 8×8/4×4 + DCT v4`).
//!
//! Evolución 100 % entera, propia y determinista (32 bits, 64 bits y WebAssembly, sin
//! punto flotante ni librerías externas) que añade sobre `submodo 6`:
//! - **Matrices de cuantización recalibradas para `YCoCg-R` intra** (curva suave sin el
//!   pico `Q[0,0]=16` de JPEG pensado para DCT sin predicción).
//! - **Predicción intra espacial en lazo cerrado** (`DC`, `Vertical`, `Horizontal`,
//!   `Diagonal Down-Left`, `Diagonal Down-Right` y `Planar`) con señalización compacta
//!   usando *Most Probable Mode* (`MPM`).
//! - **Partición adaptativa `8×8` / `4×4` en luminancia (`Y`)** decidida por RDO entero
//!   (`SSD + λ · bits`), manteniendo `8×8` en crominancia para no desperdiciar señalización.
//! - **Transformada `DCT 4×4` entera** con la misma escala ortonormal relativa que `DCT 8×8`.
//! - **Cuantización *trellis* simple / RDO** (descarta `±1` caros y poda bloques casi planos).
//! - **`rANS` multicontexto enriquecido (`12` contextos)** para tokens AC combinando
//!   banda de frecuencia y energía del coeficiente anterior (con soporte `8×8` y `4×4`).
//! - **Filtro *deblocking* entero adaptativo** en `q <= 65` (respeta bordes fuertes y `alpha=0`).

use super::color::{rgb_to_ycocg_r, ycocg_r_to_rgb};
use super::lossy::{
    ChromaMode, LOSSY_BLOCK, ZIGZAG_8X8, dct_2d_forward_raw, dct_2d_inverse_precise, div_round_i32,
    downsample_420, upsample_420,
};

/// Cantidad de modos de predicción intra espacial soportados (`0..=5`).
pub const INTRA_MODE_COUNT: usize = 6;

/// Modos de predicción intra espacial enteros para bloques `8×8` y `4×4`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[repr(u8)]
pub enum IntraMode {
    /// Promedio entero de vecinos superior e izquierdo (o `bias` si no existen).
    Dc = 0,
    /// Propagación vertical desde la fila superior reconstruida.
    Vertical = 1,
    /// Propagación horizontal desde la columna izquierda reconstruida.
    Horizontal = 2,
    /// Diagonal descendente hacia la izquierda (`/`).
    DiagDownLeft = 3,
    /// Diagonal descendente hacia la derecha (`\`).
    DiagDownRight = 4,
    /// Interpolación bilineal suave desde bordes superior e izquierdo (ideal en degradados).
    Planar = 5,
}

impl IntraMode {
    #[inline]
    pub fn from_u8(v: u8) -> Result<Self, String> {
        match v {
            0 => Ok(Self::Dc),
            1 => Ok(Self::Vertical),
            2 => Ok(Self::Horizontal),
            3 => Ok(Self::DiagDownLeft),
            4 => Ok(Self::DiagDownRight),
            5 => Ok(Self::Planar),
            _ => Err(format!("Modo intra inválido en submodo 7: {v}")),
        }
    }
}

/// Orden de escaneo zigzag para bloques de `4×4` `(fila_freq, col_freq)`.
const ZIGZAG_4X4: [(usize, usize); 16] = [
    (0, 0),
    (0, 1),
    (1, 0),
    (2, 0),
    (1, 1),
    (0, 2),
    (0, 3),
    (1, 2),
    (2, 1),
    (3, 0),
    (3, 1),
    (2, 2),
    (1, 3),
    (2, 3),
    (3, 2),
    (3, 3),
];

/// Número de contextos `rANS` para tokens AC en `submodo 7` (`4` bandas × `3` estados previos).
pub const AC_V4_NUM_CTX: usize = 12;

/// Matriz perceptual `8×8` recalibrada para residuos intra en luminancia **`YCoCg-R`**.
///
/// A diferencia de la tabla JPEG (1992), reduce `Q[0,0]` porque el DC ya fue predicho
/// espacialmente y suaviza la rampa de frecuencias medias/altas para evitar bloques duros.
const LUMA_QUANT_YCOCGR_8X8: [u8; 64] = [
    10, 10, 11, 14, 19, 27, 36, 46,
    10, 11, 13, 16, 22, 31, 41, 50,
    11, 13, 16, 20, 27, 37, 48, 57,
    14, 16, 20, 26, 35, 47, 58, 67,
    19, 22, 27, 35, 46, 59, 71, 80,
    27, 31, 37, 47, 59, 73, 85, 93,
    36, 41, 48, 58, 71, 85, 97, 105,
    46, 50, 57, 67, 80, 93, 105, 112,
];

/// Matriz perceptual `8×8` recalibrada para crominancia intra **`Co`/`Cg`** en `YCoCg-R`.
///
/// La sensibilidad humana a crominancia de alta frecuencia es baja; el factor `2×` adicional
/// respecto a `Y` compensa el doble rango dinámico de `Co`/`Cg` (`-255..=255`).
const CHROMA_QUANT_YCOCGR_8X8: [u8; 64] = [
    13, 15, 20, 31, 48, 68, 86, 99,
    15, 18, 25, 38, 58, 78, 94, 104,
    20, 25, 35, 52, 74, 92, 104, 112,
    31, 38, 52, 70, 90, 104, 112, 118,
    48, 58, 74, 90, 104, 114, 120, 124,
    68, 78, 92, 104, 114, 120, 124, 126,
    86, 94, 104, 112, 120, 124, 126, 128,
    99, 104, 112, 118, 124, 126, 128, 128,
];

/// Matriz perceptual `4×4` recalibrada para sub-bloques intra de luminancia (`Y`).
const LUMA_QUANT_YCOCGR_4X4: [u8; 16] = [
    10, 12, 17, 25,
    12, 16, 22, 31,
    17, 22, 30, 41,
    25, 31, 41, 54,
];

/// Paso de cuantización entero para `DCT 8×8 v4` (`submodo 7`).
#[inline]
pub fn dct_quant_step_v4(quality: u8, is_chroma: bool, row_freq: usize, col_freq: usize) -> i32 {
    let q = quality.clamp(1, 100) as i32;
    if q == 100 {
        return if is_chroma { 8 } else { 4 };
    }
    let idx = row_freq * 8 + col_freq;
    let scale_pct = if q < 50 { 5000 / q } else { 200 - 2 * q };
    if is_chroma {
        let base = CHROMA_QUANT_YCOCGR_8X8[idx] as i32;
        ((base * scale_pct * 16 + 50) / 100).max(8)
    } else {
        let base = LUMA_QUANT_YCOCGR_8X8[idx] as i32;
        ((base * scale_pct * 8 + 50) / 100).max(4)
    }
}

/// Paso de cuantización entero para `DCT 4×4 v4` (escala raw `× 2048` = misma energía ortonormal).
#[inline]
pub fn dct_quant_step_4x4_v4(quality: u8, row_freq: usize, col_freq: usize) -> i32 {
    let q = quality.clamp(1, 100) as i32;
    if q == 100 {
        return 4;
    }
    let idx = row_freq * 4 + col_freq;
    let scale_pct = if q < 50 { 5000 / q } else { 200 - 2 * q };
    let base = LUMA_QUANT_YCOCGR_4X4[idx] as i32;
    ((base * scale_pct * 8 + 50) / 100).max(4)
}

/// División entera con zona muerta (*dead-zone*) simétrica.
#[inline]
fn div_deadzone_i32(val: i32, step: i32, offset: i32) -> i32 {
    if val >= 0 {
        (val + offset) / step
    } else {
        -((-val + offset) / step)
    }
}

/// Offset de zona muerta entero para coeficientes AC en `submodo 7`.
#[inline]
fn ac_deadzone_offset_v4(quality: u8, step: i32) -> i32 {
    if quality >= 98 {
        step / 2
    } else if quality >= 88 {
        (step * 7) / 16
    } else if quality >= 70 {
        (step * 3) / 8
    } else {
        step / 3
    }
}

/// Transformada `DCT-II` 1D entera de 4 puntos sin división intermedia (`escala = 128`).
///
/// Reutiliza las mismas constantes `64`, `83`, `36` que la `DCT 8×8` para mantener
/// idéntica ortogonalidad entera y total determinismo entre 32 bits, 64 bits y WASM.
#[inline]
fn dct_1d_4_forward_raw(x: &[i32; 4], out: &mut [i32; 4]) {
    let s0 = x[0] + x[3];
    let d0 = x[0] - x[3];
    let s1 = x[1] + x[2];
    let d1 = x[1] - x[2];

    out[0] = 64 * (s0 + s1);
    out[2] = 64 * (s0 - s1);
    out[1] = 83 * d0 + 36 * d1;
    out[3] = 36 * d0 - 83 * d1;
}

/// Transformada inversa `DCT-II` 1D entera de 4 puntos sin división intermedia.
#[inline]
fn dct_1d_4_inverse_raw(y: &[i32; 4], out: &mut [i32; 4]) {
    let e0 = 64 * (y[0] + y[2]);
    let e1 = 64 * (y[0] - y[2]);
    let o0 = 83 * y[1] + 36 * y[3];
    let o1 = 36 * y[1] - 83 * y[3];

    out[0] = e0 + o0;
    out[3] = e0 - o0;
    out[1] = e1 + o1;
    out[2] = e1 - o1;
}

/// Transformada `DCT-II` 2D entera de `4×4` sin doble redondeo (`escala ortonormal = 16384`).
pub fn dct_2d_4_forward_raw(block: &mut [i32; 16]) {
    let mut src = [0i32; 4];
    let mut dst = [0i32; 4];
    for r in 0..4 {
        let off = r * 4;
        src.copy_from_slice(&block[off..off + 4]);
        dct_1d_4_forward_raw(&src, &mut dst);
        block[off..off + 4].copy_from_slice(&dst);
    }
    for c in 0..4 {
        for r in 0..4 {
            src[r] = block[r * 4 + c];
        }
        dct_1d_4_forward_raw(&src, &mut dst);
        for r in 0..4 {
            block[r * 4 + c] = dst[r];
        }
    }
}

/// Transformada inversa `DCT-II` 2D entera de `4×4` precisa (`8 × 128 × 128 = 64 × 2048`).
pub fn dct_2d_4_inverse_precise(block: &mut [i32; 16]) {
    let mut src = [0i32; 4];
    let mut dst = [0i32; 4];
    for c in 0..4 {
        for r in 0..4 {
            src[r] = block[r * 4 + c];
        }
        dct_1d_4_inverse_raw(&src, &mut dst);
        for r in 0..4 {
            block[r * 4 + c] = div_round_i32(dst[r], 64);
        }
    }
    for r in 0..4 {
        let off = r * 4;
        src.copy_from_slice(&block[off..off + 4]);
        dct_1d_4_inverse_raw(&src, &mut dst);
        for c in 0..4 {
            block[off + c] = div_round_i32(dst[c], 2048);
        }
    }
}

/// Referencias de borde reconstruidas disponibles para predecir un bloque `N×N` (`4` u `8`).
struct IntraNeighbors {
    has_top: bool,
    has_left: bool,
    top: [i32; 16], // [0..N] fila superior, [N..2N] extensión top-right (repite borde si falta).
    left: [i32; 16], // [0..N] columna izquierda, [N..2N] extensión bottom-left.
    top_left: i32,
}

impl IntraNeighbors {
    /// Extrae referencias exclusivamente de píxeles ya reconstruidos en `recon`.
    fn gather(
        recon: &[i16],
        width: usize,
        height: usize,
        x0: usize,
        y0: usize,
        n: usize,
        bias: i32,
    ) -> Self {
        let has_top = y0 > 0;
        let has_left = x0 > 0;
        let mut top = [bias; 16];
        let mut left = [bias; 16];

        if has_top {
            let ry = y0 - 1;
            let last_valid_x = (x0 + n - 1).min(width - 1);
            for i in 0..n {
                let sx = (x0 + i).min(width - 1);
                top[i] = recon[ry * width + sx] as i32;
            }
            // Permite usar top-right real si ya está reconstruido en la fila superior.
            let right_edge = recon[ry * width + last_valid_x] as i32;
            for i in n..(2 * n) {
                let sx = x0 + i;
                top[i] = if sx < width {
                    recon[ry * width + sx] as i32
                } else {
                    right_edge
                };
            }
        }

        if has_left {
            let rx = x0 - 1;
            let last_valid_y = (y0 + n - 1).min(height - 1);
            for i in 0..n {
                let sy = (y0 + i).min(height - 1);
                left[i] = recon[sy * width + rx] as i32;
            }
            let bottom_edge = recon[last_valid_y * width + rx] as i32;
            for i in n..(2 * n) {
                left[i] = bottom_edge;
            }
        }

        let top_left = if has_top && has_left {
            recon[(y0 - 1) * width + (x0 - 1)] as i32
        } else if has_top {
            top[0]
        } else if has_left {
            left[0]
        } else {
            bias
        };

        Self {
            has_top,
            has_left,
            top,
            left,
            top_left,
        }
    }

    /// Calcula el bloque predicho `N×N` usando únicamente aritmética entera exacta.
    fn predict(&self, mode: IntraMode, n: usize, bias: i32, out: &mut [i32]) {
        match mode {
            IntraMode::Dc => {
                let dc = match (self.has_top, self.has_left) {
                    (true, true) => {
                        let mut sum = 0i32;
                        for i in 0..n {
                            sum += self.top[i] + self.left[i];
                        }
                        let shift = if n == 8 { 4 } else { 3 };
                        (sum + (1 << (shift - 1))) >> shift
                    }
                    (true, false) => {
                        let mut sum = 0i32;
                        for i in 0..n {
                            sum += self.top[i];
                        }
                        let shift = if n == 8 { 3 } else { 2 };
                        (sum + (1 << (shift - 1))) >> shift
                    }
                    (false, true) => {
                        let mut sum = 0i32;
                        for i in 0..n {
                            sum += self.left[i];
                        }
                        let shift = if n == 8 { 3 } else { 2 };
                        (sum + (1 << (shift - 1))) >> shift
                    }
                    (false, false) => bias,
                };
                for v in &mut out[..n * n] {
                    *v = dc;
                }
            }
            IntraMode::Vertical => {
                for r in 0..n {
                    let row = &mut out[r * n..(r + 1) * n];
                    row.copy_from_slice(&self.top[..n]);
                }
            }
            IntraMode::Horizontal => {
                for r in 0..n {
                    let val = self.left[r];
                    out[r * n..(r + 1) * n].fill(val);
                }
            }
            IntraMode::DiagDownLeft => {
                for r in 0..n {
                    for c in 0..n {
                        let k = r + c;
                        let a = self.top[k];
                        let b = self.top[k + 1];
                        let d = self.top[(k + 2).min(2 * n - 1)];
                        out[r * n + c] = (a + 2 * b + d + 2) >> 2;
                    }
                }
            }
            IntraMode::DiagDownRight => {
                for r in 0..n {
                    for c in 0..n {
                        let v = if r == c {
                            (self.left[0] + 2 * self.top_left + self.top[0] + 2) >> 2
                        } else if c > r {
                            let idx = c - r;
                            let a = if idx >= 2 {
                                self.top[idx - 2]
                            } else {
                                self.top_left
                            };
                            let b = self.top[idx - 1];
                            let d = self.top[idx];
                            (a + 2 * b + d + 2) >> 2
                        } else {
                            let idx = r - c;
                            let a = if idx >= 2 {
                                self.left[idx - 2]
                            } else {
                                self.top_left
                            };
                            let b = self.left[idx - 1];
                            let d = self.left[idx];
                            (a + 2 * b + d + 2) >> 2
                        };
                        out[r * n + c] = v;
                    }
                }
            }
            IntraMode::Planar => {
                let n_i = n as i32;
                let shift = if n == 8 { 4 } else { 3 };
                let tr = self.top[n];
                let bl = self.left[n];
                for r in 0..n {
                    let ri = r as i32;
                    let lv = self.left[r];
                    for c in 0..n {
                        let ci = c as i32;
                        let tv = self.top[c];
                        let h = (n_i - 1 - ci) * lv + (ci + 1) * tr;
                        let v = (n_i - 1 - ri) * tv + (ri + 1) * bl;
                        out[r * n + c] = (h + v + n_i) >> shift;
                    }
                }
            }
        }
    }
}

/// Calcula el *Most Probable Mode* (`MPM`) a partir de los bloques vecinos izquierdo y superior.
#[inline]
fn mpm_mode(left: Option<u8>, up: Option<u8>) -> u8 {
    match (left, up) {
        (Some(l), Some(u)) => l.min(u),
        (Some(l), None) => l,
        (None, Some(u)) => u,
        (None, None) => IntraMode::Dc as u8,
    }
}

/// Codifica un modo intra `0..6` relativo al `MPM`: `0` significa "igual a MPM", `1..=5` el resto.
#[inline]
fn encode_mode_sym(mode: u8, mpm: u8) -> u8 {
    if mode == mpm {
        0
    } else if mode < mpm {
        mode + 1
    } else {
        mode
    }
}

/// Invierte `encode_mode_sym` recuperando exactamente el modo intra `0..6`.
#[inline]
fn decode_mode_sym(sym: u8, mpm: u8) -> Result<u8, String> {
    if sym >= INTRA_MODE_COUNT as u8 {
        return Err(format!("Símbolo MPM de modo intra inválido: {sym}"));
    }
    let mode = if sym == 0 {
        mpm
    } else if sym <= mpm {
        sym - 1
    } else {
        sym
    };
    Ok(mode)
}

/// Clasifica la posición zigzag en una banda `0..4` tanto para bloques `8×8` como `4×4`.
#[inline]
pub fn ac_v4_ctx(k: usize, is_4x4: bool, prev_cat_bucket: u8) -> usize {
    let band = if is_4x4 {
        match k {
            0..=1 => 0,
            2..=4 => 1,
            5..=8 => 2,
            _ => 3,
        }
    } else {
        match k {
            0..=2 => 0,
            3..=8 => 1,
            9..=20 => 2,
            _ => 3,
        }
    };
    band * 3 + (prev_cat_bucket.min(2) as usize)
}

/// Estimación rápida en enteros del coste en bits (`× 8`, es decir en octavos de bit)
/// para un coeficiente cuantizado no nulo en `zigzag`.
#[inline]
fn est_coeff_bits_q3(zero_run: usize, mag: u32) -> i64 {
    let cat = (32 - mag.leading_zeros()) as i64;
    // Token base (~2.5–6 bits según run y categoría) + bits de signo y magnitud (`cat` bits).
    let run_cost = if zero_run == 0 {
        0
    } else if zero_run <= 2 {
        8
    } else if zero_run <= 6 {
        14
    } else {
        20
    };
    let zrl_cost = ((zero_run / 16) as i64) * 28;
    let tok_cost = 14 + (cat * 6) + run_cost + zrl_cost;
    tok_cost + cat * 8
}

/// Calcula el multiplicador lagrangiano entero `λ` en escala compatible con `coeff^2` y bits `q3`.
///
/// Calibrado conservadoramente (`~0.55 * Q^2 / 8` en dominio pixel) para podar ruido `±1`
/// sin lavar detalles finos ni texto.
#[inline]
fn trellis_lambda_pixel_q3(quality: u8, is_chroma: bool) -> i64 {
    let q = quality.clamp(1, 100) as i64;
    if q >= 98 {
        return 0;
    }
    let avg_step = if is_chroma {
        dct_quant_step_v4(quality, true, 1, 1) as i64 / 16
    } else {
        dct_quant_step_v4(quality, false, 1, 1) as i64 / 8
    };
    // Escalado por `1/8` bit (`q3`) y ajuste suave en calidades altas vs bajas.
    let weight = if q >= 85 {
        3
    } else if q >= 60 {
        4
    } else {
        5
    };
    (avg_step * avg_step * weight) / 64
}

/// Estima en enteros (`q3`: octavos de bit) el coste de todos los coeficientes AC de un bloque.
fn estimate_ac_bits_q3(ac: &[i16]) -> i64 {
    let mut last_nz = None;
    for i in (0..ac.len()).rev() {
        if ac[i] != 0 {
            last_nz = Some(i);
            break;
        }
    }
    let Some(end_idx) = last_nz else {
        return 10; // Único token EOB (~1.25 bits).
    };

    let mut bits = 0i64;
    let mut zero_run = 0usize;
    for &v in &ac[..=end_idx] {
        if v == 0 {
            zero_run += 1;
            continue;
        }
        bits += est_coeff_bits_q3(zero_run, v.unsigned_abs() as u32);
        zero_run = 0;
    }
    if end_idx + 1 < ac.len() {
        bits += 12; // Token EOB final.
    }
    bits
}

/// Cuantización **trellis simple / RDO** en enteros sobre los coeficientes AC de un bloque.
///
/// Evalúa para cada coeficiente pequeño si ponerlo en `0` (o bajar su magnitud en `1`)
/// reduce el coste total `D + λ · R`, y comprueba también si podar el bloque completo a
/// `EOB` resulta rentable en zonas planas o con ruido débil.
fn trellis_optimize_ac(
    raw_coeffs: &[i32],
    steps_raw: &[i32],
    ac_out: &mut [i16],
    quality: u8,
    is_chroma: bool,
    ortho_shift: u32,
) {
    let count = ac_out.len();
    if quality >= 98 {
        return;
    }
    // `λ` en dominio coeficiente-cuadrado: como `raw_coeffs` están en escala `2^ortho_shift`
    // respecto a la energía de píxel, usamos `err_px2 = (diff^2) >> ortho_shift`.
    let q = quality.clamp(1, 100) as i64;
    let base_step = if is_chroma {
        dct_quant_step_v4(quality, true, 0, 1) as i64
    } else {
        dct_quant_step_v4(quality, false, 0, 1) as i64
    };
    let step_unit = if is_chroma {
        base_step / 16
    } else {
        base_step / 8
    }
    .max(1);

    let mult = if q >= 88 {
        28
    } else if q >= 70 {
        42
    } else if q >= 45 {
        54
    } else {
        66
    };
    // λ por octavo de bit en unidades de error cuadrático de píxel (aprox 0.5–0.8 × step²/8).
    let lambda_q3 = ((step_unit * step_unit * mult) / 512).max(1);

    let mut total_bits = estimate_ac_bits_q3(ac_out);

    // Pasada inversa (de alta a baja frecuencia): maximiza recortes que adelantan EOB.
    for k in (0..count).rev() {
        let cur_q = ac_out[k];
        if cur_q == 0 {
            continue;
        }
        let abs_q = cur_q.unsigned_abs() as i32;
        if abs_q > 3 {
            continue;
        }
        let coeff = raw_coeffs[k] as i64;
        let step = steps_raw[k] as i64;
        let err_keep = (coeff - (cur_q as i64) * step).abs();
        let d_keep = ((err_keep * err_keep) >> ortho_shift) as i64;

        // Candidato 1: anular el coeficiente (poner a 0).
        let d_zero = ((coeff * coeff) >> ortho_shift) as i64;
        let saved_val = ac_out[k];
        ac_out[k] = 0;
        let bits_zero = estimate_ac_bits_q3(ac_out);
        let cost_keep = d_keep + lambda_q3 * total_bits;
        let cost_zero = d_zero + lambda_q3 * bits_zero;
        if cost_zero <= cost_keep {
            total_bits = bits_zero;
            continue;
        }

        // Candidato 2: si era ±2 o ±3, probar bajar magnitud en 1 (puede reducir `cat` en 1 bit).
        if abs_q >= 2 {
            let shrunk = if saved_val > 0 {
                saved_val - 1
            } else {
                saved_val + 1
            };
            ac_out[k] = shrunk;
            let err_sh = (coeff - (shrunk as i64) * step).abs();
            let d_sh = ((err_sh * err_sh) >> ortho_shift) as i64;
            let bits_sh = estimate_ac_bits_q3(ac_out);
            let cost_sh = d_sh + lambda_q3 * bits_sh;
            if cost_sh <= cost_keep {
                total_bits = bits_sh;
                continue;
            }
        }

        ac_out[k] = saved_val;
    }

    // Poda de bloque AC completo: si todos los coeficientes restantes caben en ruido bajo, emitir EOB.
    if ac_out.iter().any(|&v| v != 0) && ac_out.iter().all(|&v| v.unsigned_abs() <= 1) {
        let mut d_cur_sum = 0i64;
        let mut d_eob_sum = 0i64;
        for k in 0..count {
            let qv = ac_out[k] as i64;
            if qv == 0 {
                continue;
            }
            let coeff = raw_coeffs[k] as i64;
            let step = steps_raw[k] as i64;
            let e_cur = (coeff - qv * step).abs();
            d_cur_sum += (e_cur * e_cur) >> ortho_shift;
            d_eob_sum += (coeff * coeff) >> ortho_shift;
        }
        let bits_eob = 10i64;
        if d_eob_sum + lambda_q3 * bits_eob <= d_cur_sum + lambda_q3 * total_bits {
            ac_out.fill(0);
        }
    }
}

/// Flujo de tokens AC en zigzag junto con sus contextos `0..12` y `extra_bits`.
pub struct AcV4CtxEncoded {
    pub tokens: Vec<u8>,
    pub contexts: Vec<u8>,
    pub extra_bits: Vec<u8>,
}

/// Estructura auxiliar que codifica un bloque AC (`15` coeffs para `4×4` o `63` para `8×8`)
/// dentro de un stream compartido con `rANS` multicontexto de `12` bandas/estados.
fn push_ac_block_ctx(
    ac: &[i16],
    is_4x4: bool,
    tokens: &mut Vec<u8>,
    contexts: &mut Vec<u8>,
    bw: &mut crate::entropy::bits::BitWriter,
) {
    let ac_len = ac.len();
    let mut last_nz = None;
    for idx in (0..ac_len).rev() {
        if ac[idx] != 0 {
            last_nz = Some(idx);
            break;
        }
    }
    let Some(end_idx) = last_nz else {
        tokens.push(0x00);
        contexts.push(ac_v4_ctx(0, is_4x4, 0) as u8);
        return;
    };

    let mut k = 0usize;
    let mut zero_run = 0usize;
    let mut run_start_k = 0usize;
    let mut prev_bucket = 0u8;

    for &raw_val in &ac[..=end_idx] {
        if raw_val == 0 {
            if zero_run == 0 {
                run_start_k = k;
            }
            zero_run += 1;
            k += 1;
            continue;
        }
        while zero_run >= 16 {
            tokens.push(0xF0);
            contexts.push(ac_v4_ctx(run_start_k, is_4x4, prev_bucket) as u8);
            run_start_k += 16;
            zero_run -= 16;
            prev_bucket = 1;
        }
        let ctx_pos = if zero_run > 0 { run_start_k } else { k };
        let val = raw_val.max(-32767);
        let mag = val.unsigned_abs();
        let cat = (16 - mag.leading_zeros()) as u8;
        tokens.push(((zero_run as u8) << 4) | cat);
        contexts.push(ac_v4_ctx(ctx_pos, is_4x4, prev_bucket) as u8);
        prev_bucket = if cat <= 1 { 1 } else { 2 };
        zero_run = 0;

        let sign = if val < 0 { 1u32 } else { 0u32 };
        bw.write_bit(sign);
        if cat > 1 {
            let rem = (mag as u32) - (1u32 << (cat - 1));
            bw.write_bits(rem, (cat - 1) as u32);
        }
        k += 1;
    }

    if end_idx + 1 < ac_len {
        tokens.push(0x00);
        contexts.push(ac_v4_ctx(end_idx + 1, is_4x4, prev_bucket) as u8);
    }
}

/// Decodifica exactamente un bloque AC (`15` coeffs para `4×4` o `63` para `8×8`) desde `rANS` ctx.
fn read_ac_block_ctx(
    rdec: &mut crate::entropy::rans::RansCtxDecoder<'_>,
    br: &mut crate::entropy::bits::BitReader<'_>,
    out: &mut [i16],
    is_4x4: bool,
) -> Result<(), String> {
    let ac_len = out.len();
    out.fill(0);
    let mut k = 0usize;
    let mut prev_bucket = 0u8;

    while k < ac_len {
        let ctx = ac_v4_ctx(k, is_4x4, prev_bucket);
        let tok = rdec.decode_sym(ctx)?;
        if tok == 0x00 {
            break;
        }
        if tok == 0xF0 {
            if k + 16 > ac_len {
                return Err("Token ZRL excede el tamaño del bloque AC en submodo 7".into());
            }
            k += 16;
            prev_bucket = 1;
            continue;
        }
        let run = (tok >> 4) as usize;
        let cat = (tok & 0x0F) as u32;
        if cat == 0 || cat > 15 {
            return Err(format!("Categoría AC inválida en submodo 7: 0x{tok:02X}"));
        }
        k += run;
        if k >= ac_len {
            return Err("Run de ceros AC excede el límite del bloque en submodo 7".into());
        }
        let sign = br.read_bit()?;
        let rem = if cat > 1 { br.read_bits(cat - 1)? } else { 0 };
        let mag = ((1u32 << (cat - 1)) | rem) as i16;
        out[k] = if sign != 0 { -mag } else { mag };
        prev_bucket = if cat <= 1 { 1 } else { 2 };
        k += 1;
    }

    Ok(())
}

/// Codifica todos los bloques `8×8` (y `4×4` donde `split_flags[i] == 1`) en un solo stream `rANS` ctx.
pub fn encode_ac_plane_v4_ctx(
    ac_8x8: &[[i16; 63]],
    ac_4x4: &[[i16; 15]],
    split_flags: &[u8],
) -> Result<AcV4CtxEncoded, String> {
    let mut tokens = Vec::with_capacity(split_flags.len() * 6 + 16);
    let mut contexts = Vec::with_capacity(split_flags.len() * 6 + 16);
    let mut bw = crate::entropy::bits::BitWriter::with_capacity(split_flags.len() * 4 + 16);

    let mut i8 = 0usize;
    let mut i4 = 0usize;
    for &sp in split_flags {
        if sp == 0 {
            if i8 >= ac_8x8.len() {
                return Err("Faltan bloques AC 8×8 al serializar submodo 7".into());
            }
            push_ac_block_ctx(&ac_8x8[i8], false, &mut tokens, &mut contexts, &mut bw);
            i8 += 1;
        } else {
            for _ in 0..4 {
                if i4 >= ac_4x4.len() {
                    return Err("Faltan bloques AC 4×4 al serializar submodo 7".into());
                }
                push_ac_block_ctx(&ac_4x4[i4], true, &mut tokens, &mut contexts, &mut bw);
                i4 += 1;
            }
        }
    }

    Ok(AcV4CtxEncoded {
        tokens,
        contexts,
        extra_bits: bw.finish(),
    })
}

/// Decodifica bloques `8×8` y `4×4` desde un stream `rANS` multicontexto de `12` bandas/estados.
pub fn decode_ac_plane_v4_ctx(
    rans_data: &[u8],
    extra_bits: &[u8],
    split_flags: &[u8],
) -> Result<(Vec<[i16; 63]>, Vec<[i16; 15]>), String> {
    let mut rdec = crate::entropy::rans::RansCtxDecoder::new(rans_data, AC_V4_NUM_CTX)?;
    let mut br = crate::entropy::bits::BitReader::new(extra_bits);
    let mut ac_8x8 = Vec::new();
    let mut ac_4x4 = Vec::new();

    for &sp in split_flags {
        if sp == 0 {
            let mut blk = [0i16; 63];
            read_ac_block_ctx(&mut rdec, &mut br, &mut blk, false)?;
            ac_8x8.push(blk);
        } else {
            for _ in 0..4 {
                let mut blk = [0i16; 15];
                read_ac_block_ctx(&mut rdec, &mut br, &mut blk, true)?;
                ac_4x4.push(blk);
            }
        }
    }

    Ok((ac_8x8, ac_4x4))
}

/// Codifica los tokens AC `v4` sin contexto (fallback compacto para imágenes muy pequeñas).
pub fn decode_ac_plane_v4_plain(
    tokens: &[u8],
    extra_bits: &[u8],
    split_flags: &[u8],
) -> Result<(Vec<[i16; 63]>, Vec<[i16; 15]>), String> {
    let mut br = crate::entropy::bits::BitReader::new(extra_bits);
    let mut tpos = 0usize;
    let mut ac_8x8 = Vec::new();
    let mut ac_4x4 = Vec::new();

    let mut read_plain = |out: &mut [i16]| -> Result<(), String> {
        let ac_len = out.len();
        out.fill(0);
        let mut k = 0usize;
        while k < ac_len {
            if tpos >= tokens.len() {
                return Err("Tokens AC planos truncados en submodo 7".into());
            }
            let tok = tokens[tpos];
            tpos += 1;
            if tok == 0x00 {
                break;
            }
            if tok == 0xF0 {
                if k + 16 > ac_len {
                    return Err("Token ZRL excede bloque AC en submodo 7".into());
                }
                k += 16;
                continue;
            }
            let run = (tok >> 4) as usize;
            let cat = (tok & 0x0F) as u32;
            if cat == 0 || cat > 15 {
                return Err(format!("Categoría AC inválida en submodo 7: 0x{tok:02X}"));
            }
            k += run;
            if k >= ac_len {
                return Err("Run AC excede límite del bloque en submodo 7".into());
            }
            let sign = br.read_bit()?;
            let rem = if cat > 1 { br.read_bits(cat - 1)? } else { 0 };
            let mag = ((1u32 << (cat - 1)) | rem) as i16;
            out[k] = if sign != 0 { -mag } else { mag };
            k += 1;
        }
        Ok(())
    };

    for &sp in split_flags {
        if sp == 0 {
            let mut blk = [0i16; 63];
            read_plain(&mut blk)?;
            ac_8x8.push(blk);
        } else {
            for _ in 0..4 {
                let mut blk = [0i16; 15];
                read_plain(&mut blk)?;
                ac_4x4.push(blk);
            }
        }
    }

    Ok((ac_8x8, ac_4x4))
}

/// Resultado de codificar un plano intra (`Y`, `Co` o `Cg`) en `submodo 7`.
pub struct IntraPlaneV4Encoded {
    /// Bandera de división por macrobloque `8×8` (`0 = 8×8`, `1 = cuatro sub-bloques 4×4`).
    pub split_flags: Vec<u8>,
    /// Símbolos de modo intra relativos a `MPM` (1 por bloque `8×8` o 4 por macrobloque dividido).
    pub mode_syms: Vec<u8>,
    /// Coeficientes DC cuantizados (residuo respecto a predicción intra, ya centrado en `0`).
    pub dc_vals: Vec<i16>,
    /// Bloques AC `8×8` en orden de macrobloques no divididos.
    pub ac_8x8: Vec<[i16; 63]>,
    /// Bloques AC `4×4` en grupos de 4 por macrobloque dividido.
    pub ac_4x4: Vec<[i16; 15]>,
}

/// Codifica, cuantiza (con trellis opcional) y reconstruye un bloque `8×8` usando un modo intra dado.
#[allow(clippy::too_many_arguments)]
fn eval_block_8x8(
    plane: &[i16],
    recon: &[i16],
    width: usize,
    height: usize,
    x0: usize,
    y0: usize,
    mode: IntraMode,
    quality: u8,
    is_chroma: bool,
    bias: i32,
    min_val: i32,
    max_val: i32,
    enable_trellis: bool,
) -> (i16, [i16; 63], [i16; 64], i64, i64) {
    let nb = IntraNeighbors::gather(recon, width, height, x0, y0, 8, bias);
    let mut pred = [0i32; 64];
    nb.predict(mode, 8, bias, &mut pred);

    let mut res = [0i32; 64];
    for r in 0..8 {
        let sy = (y0 + r).min(height - 1);
        for c in 0..8 {
            let sx = (x0 + c).min(width - 1);
            res[r * 8 + c] = plane[sy * width + sx] as i32 - pred[r * 8 + c];
        }
    }

    let mut raw_t = res;
    dct_2d_forward_raw(&mut raw_t);

    let mut dc = 0i16;
    let mut ac = [0i16; 63];
    let mut ac_raw = [0i32; 63];
    let mut ac_steps = [0i32; 63];
    let mut dequant = [0i32; 64];

    for (band_idx, &(fr, fc)) in ZIGZAG_8X8.iter().enumerate() {
        let step = dct_quant_step_v4(quality, is_chroma, fr, fc);
        let step_raw = step * 4096;
        let coeff = raw_t[fr * 8 + fc];
        if band_idx == 0 {
            let q = div_round_i32(coeff, step_raw).clamp(-32767, 32767);
            dc = q as i16;
            dequant[fr * 8 + fc] = q * step;
        } else {
            let dz = ac_deadzone_offset_v4(quality, step_raw);
            let q = div_deadzone_i32(coeff, step_raw, dz).clamp(-32767, 32767);
            ac[band_idx - 1] = q as i16;
            ac_raw[band_idx - 1] = coeff;
            ac_steps[band_idx - 1] = step_raw;
        }
    }

    if enable_trellis {
        // En `8×8`, `dct_2d_forward_raw` escala `orthonormal` por `32768`;
        // `(err_raw^2) >> 30` lleva el error cuadrático a unidades de píxel.
        trellis_optimize_ac(&ac_raw, &ac_steps, &mut ac, quality, is_chroma, 30);
    }

    for (band_idx, &(fr, fc)) in ZIGZAG_8X8.iter().enumerate().skip(1) {
        let step = dct_quant_step_v4(quality, is_chroma, fr, fc);
        dequant[fr * 8 + fc] = ac[band_idx - 1] as i32 * step;
    }

    dct_2d_inverse_precise(&mut dequant);

    let mut rec_block = [0i16; 64];
    let mut ssd = 0i64;
    for r in 0..8 {
        let dy = y0 + r;
        let in_y = dy < height;
        for c in 0..8 {
            let dx = x0 + c;
            let val = (dequant[r * 8 + c] + pred[r * 8 + c]).clamp(min_val, max_val);
            rec_block[r * 8 + c] = val as i16;
            if in_y && dx < width {
                let d = val - plane[dy * width + dx] as i32;
                ssd += (d as i64) * (d as i64);
            }
        }
    }

    let dc_bits = if dc == 0 {
        10
    } else {
        10 + (16 - dc.unsigned_abs().leading_zeros()) as i64 * 8
    };
    let bits_q3 = dc_bits + estimate_ac_bits_q3(&ac);
    (dc, ac, rec_block, ssd, bits_q3)
}

/// Codifica, cuantiza (con trellis opcional) y reconstruye un sub-bloque `4×4` en luminancia.
#[allow(clippy::too_many_arguments)]
fn eval_block_4x4(
    plane: &[i16],
    recon: &[i16],
    width: usize,
    height: usize,
    x0: usize,
    y0: usize,
    mode: IntraMode,
    quality: u8,
    bias: i32,
    min_val: i32,
    max_val: i32,
    enable_trellis: bool,
) -> (i16, [i16; 15], [i16; 16], i64, i64) {
    let nb = IntraNeighbors::gather(recon, width, height, x0, y0, 4, bias);
    let mut pred = [0i32; 16];
    nb.predict(mode, 4, bias, &mut pred);

    let mut res = [0i32; 16];
    for r in 0..4 {
        let sy = (y0 + r).min(height - 1);
        for c in 0..4 {
            let sx = (x0 + c).min(width - 1);
            res[r * 4 + c] = plane[sy * width + sx] as i32 - pred[r * 4 + c];
        }
    }

    let mut raw_t = res;
    dct_2d_4_forward_raw(&mut raw_t);

    let mut dc = 0i16;
    let mut ac = [0i16; 15];
    let mut ac_raw = [0i32; 15];
    let mut ac_steps = [0i32; 15];
    let mut dequant = [0i32; 16];

    for (band_idx, &(fr, fc)) in ZIGZAG_4X4.iter().enumerate() {
        let step = dct_quant_step_4x4_v4(quality, fr, fc);
        let step_raw = step * 2048;
        let coeff = raw_t[fr * 4 + fc];
        if band_idx == 0 {
            let q = div_round_i32(coeff, step_raw).clamp(-32767, 32767);
            dc = q as i16;
            dequant[fr * 4 + fc] = q * step;
        } else {
            let dz = ac_deadzone_offset_v4(quality, step_raw);
            let q = div_deadzone_i32(coeff, step_raw, dz).clamp(-32767, 32767);
            ac[band_idx - 1] = q as i16;
            ac_raw[band_idx - 1] = coeff;
            ac_steps[band_idx - 1] = step_raw;
        }
    }

    if enable_trellis {
        // En `4×4`, `dct_2d_4_forward_raw` escala `orthonormal` por `16384`;
        // `(err_raw^2) >> 28` lleva el error cuadrático a unidades de píxel.
        trellis_optimize_ac(&ac_raw, &ac_steps, &mut ac, quality, false, 28);
    }

    for (band_idx, &(fr, fc)) in ZIGZAG_4X4.iter().enumerate().skip(1) {
        let step = dct_quant_step_4x4_v4(quality, fr, fc);
        dequant[fr * 4 + fc] = ac[band_idx - 1] as i32 * step;
    }

    dct_2d_4_inverse_precise(&mut dequant);

    let mut rec_block = [0i16; 16];
    let mut ssd = 0i64;
    for r in 0..4 {
        let dy = y0 + r;
        let in_y = dy < height;
        for c in 0..4 {
            let dx = x0 + c;
            let val = (dequant[r * 4 + c] + pred[r * 4 + c]).clamp(min_val, max_val);
            rec_block[r * 4 + c] = val as i16;
            if in_y && dx < width {
                let d = val - plane[dy * width + dx] as i32;
                ssd += (d as i64) * (d as i64);
            }
        }
    }

    let dc_bits = if dc == 0 {
        10
    } else {
        10 + (16 - dc.unsigned_abs().leading_zeros()) as i64 * 8
    };
    let bits_q3 = dc_bits + estimate_ac_bits_q3(&ac);
    (dc, ac, rec_block, ssd, bits_q3)
}

/// Selecciona rápidamente los 2–3 mejores modos intra usando SAD entero sin asignar en heap.
fn pick_top_modes(
    plane: &[i16],
    recon: &[i16],
    width: usize,
    height: usize,
    x0: usize,
    y0: usize,
    n: usize,
    bias: i32,
    mpm: u8,
) -> ([IntraMode; 3], usize) {
    let nb = IntraNeighbors::gather(recon, width, height, x0, y0, n, bias);
    let mut pred = [0i32; 64];
    let mut scored = [(0i64, IntraMode::Dc); INTRA_MODE_COUNT];
    let modes = [
        IntraMode::Dc,
        IntraMode::Vertical,
        IntraMode::Horizontal,
        IntraMode::DiagDownLeft,
        IntraMode::DiagDownRight,
        IntraMode::Planar,
    ];

    for (i, &m) in modes.iter().enumerate() {
        nb.predict(m, n, bias, &mut pred[..n * n]);
        let mut sad = 0i64;
        for r in 0..n {
            let sy = (y0 + r).min(height - 1);
            for c in 0..n {
                let sx = (x0 + c).min(width - 1);
                sad += (plane[sy * width + sx] as i32 - pred[r * n + c]).abs() as i64;
            }
        }
        // Pequeña preferencia al MPM (cuesta ~1 bit menos que otro modo).
        let bias_cost = if m as u8 == mpm { 0 } else { (n * n / 4) as i64 };
        scored[i] = (sad + bias_cost, m);
    }

    scored.sort_by_key(|&(cost, _)| cost);
    let count = if scored[2].0 * 10 <= scored[0].0 * 13 {
        3
    } else {
        2
    };
    ([scored[0].1, scored[1].1, scored[2].1], count)
}

/// Copia un bloque reconstruido `N×N` dentro del lienzo `recon` recortando bordes impares.
#[inline]
fn write_recon_block(
    recon: &mut [i16],
    width: usize,
    height: usize,
    x0: usize,
    y0: usize,
    n: usize,
    block: &[i16],
) {
    for r in 0..n {
        let dy = y0 + r;
        if dy >= height {
            break;
        }
        for c in 0..n {
            let dx = x0 + c;
            if dx >= width {
                break;
            }
            recon[dy * width + dx] = block[r * n + c];
        }
    }
}

/// Codifica un plano completo en `submodo 7` con intra `8×8` (+ split `4×4` en luma) y RDO.
#[allow(clippy::too_many_arguments)]
fn encode_plane_intra_v4(
    plane: &[i16],
    width: usize,
    height: usize,
    quality: u8,
    is_chroma: bool,
    allow_split_4x4: bool,
    bias: i32,
    min_val: i32,
    max_val: i32,
) -> (IntraPlaneV4Encoded, Vec<i16>) {
    let bx_count = width.div_ceil(LOSSY_BLOCK);
    let by_count = height.div_ceil(LOSSY_BLOCK);
    let mb_count = bx_count * by_count;

    let mut recon = vec![bias as i16; width * height];
    let mut mode_grid_4 = vec![IntraMode::Dc as u8; (bx_count * 2) * (by_count * 2)];
    let mut split_flags = Vec::with_capacity(mb_count);
    let mut mode_syms = Vec::with_capacity(mb_count * 2);
    let mut dc_vals = Vec::with_capacity(mb_count * 2);
    let mut ac_8x8 = Vec::with_capacity(mb_count);
    let mut ac_4x4 = Vec::new();

    let enable_trellis = quality < 98;
    let lambda_q3 = trellis_lambda_pixel_q3(quality, is_chroma).max(1);
    let m4_w = bx_count * 2;

    for by in 0..by_count {
        for bx in 0..bx_count {
            let x0 = bx * LOSSY_BLOCK;
            let y0 = by * LOSSY_BLOCK;
            let m4_x = bx * 2;
            let m4_y = by * 2;

            let left_m = (bx > 0).then(|| mode_grid_4[m4_y * m4_w + (m4_x - 1)]);
            let up_m = (by > 0).then(|| mode_grid_4[(m4_y - 1) * m4_w + m4_x]);
            let mpm8 = mpm_mode(left_m, up_m);

            let (candidates8, c8_len) =
                pick_top_modes(plane, &recon, width, height, x0, y0, 8, bias, mpm8);
            let mut best8_cost = i64::MAX;
            let mut best8_mode = IntraMode::Dc;
            let mut best8_dc = 0i16;
            let mut best8_ac = [0i16; 63];
            let mut best8_rec = [0i16; 64];

            for &cand in &candidates8[..c8_len] {
                let (dc, ac, rec_b, ssd, bits_q3) = eval_block_8x8(
                    plane,
                    &recon,
                    width,
                    height,
                    x0,
                    y0,
                    cand,
                    quality,
                    is_chroma,
                    bias,
                    min_val,
                    max_val,
                    enable_trellis,
                );
                let mode_bits = if cand as u8 == mpm8 { 8 } else { 28 };
                let cost = ssd + lambda_q3 * (bits_q3 + mode_bits);
                if cost < best8_cost {
                    best8_cost = cost;
                    best8_mode = cand;
                    best8_dc = dc;
                    best8_ac = ac;
                    best8_rec = rec_b;
                }
            }

            // Evalúa split `4×4` solo en luminancia y cuando el bloque `8×8` tiene suficiente residual.
            let try_split = allow_split_4x4 && !is_chroma && best8_cost > lambda_q3 * 80;
            let mut chose_split = false;

            if try_split {
                // Escribe temporalmente los sub-bloques 4×4 dentro de `recon` (los bordes
                // vecinos superiores/izquierdos nunca se tocan) y evita clonar todo el plano.
                let mut sub_modes = [0u8; 4];
                let mut sub_syms = [0u8; 4];
                let mut sub_dcs = [0i16; 4];
                let mut sub_acs = [[0i16; 15]; 4];
                let mut split_ssd = 0i64;
                let mut split_bits_q3 = 16i64; // Coste de bandera `split = 1` + señalización extra.

                // Orden raster 2×2: TL(0), TR(1), BL(2), BR(3).
                let coords = [(0usize, 0usize), (1, 0), (0, 1), (1, 1)];
                for (si, &(cx, cy)) in coords.iter().enumerate() {
                    let sx = x0 + cx * 4;
                    let sy = y0 + cy * 4;
                    let gx = m4_x + cx;
                    let gy = m4_y + cy;

                    let l_m = if cx == 1 {
                        Some(sub_modes[si - 1])
                    } else if bx > 0 {
                        Some(mode_grid_4[gy * m4_w + (gx - 1)])
                    } else {
                        None
                    };
                    let u_m = if cy == 1 {
                        Some(sub_modes[si - 2])
                    } else if by > 0 {
                        Some(mode_grid_4[(gy - 1) * m4_w + gx])
                    } else {
                        None
                    };
                    let mpm4 = mpm_mode(l_m, u_m);
                    let (cands4, c4_len) =
                        pick_top_modes(plane, &recon, width, height, sx, sy, 4, bias, mpm4);

                    let mut best4_cost = i64::MAX;
                    let mut best4_mode = IntraMode::Dc;
                    let mut best4_dc = 0i16;
                    let mut best4_ac = [0i16; 15];
                    let mut best4_rec = [0i16; 16];
                    let mut best4_ssd = 0i64;
                    let mut best4_bits = 0i64;

                    for &cand in &cands4[..c4_len] {
                        let (dc, ac, rec_b, ssd, bits_q3) = eval_block_4x4(
                            plane,
                            &recon,
                            width,
                            height,
                            sx,
                            sy,
                            cand,
                            quality,
                            bias,
                            min_val,
                            max_val,
                            enable_trellis,
                        );
                        let m_bits = if cand as u8 == mpm4 { 8 } else { 28 };
                        let cost = ssd + lambda_q3 * (bits_q3 + m_bits);
                        if cost < best4_cost {
                            best4_cost = cost;
                            best4_mode = cand;
                            best4_dc = dc;
                            best4_ac = ac;
                            best4_rec = rec_b;
                            best4_ssd = ssd;
                            best4_bits = bits_q3 + m_bits;
                        }
                    }

                    write_recon_block(&mut recon, width, height, sx, sy, 4, &best4_rec);
                    sub_modes[si] = best4_mode as u8;
                    sub_syms[si] = encode_mode_sym(best4_mode as u8, mpm4);
                    sub_dcs[si] = best4_dc;
                    sub_acs[si] = best4_ac;
                    split_ssd += best4_ssd;
                    split_bits_q3 += best4_bits;
                }

                let split_cost = split_ssd + lambda_q3 * split_bits_q3;
                // Exige ventaja neta real para compensar overhead estructural del split.
                if split_cost + lambda_q3 * 12 < best8_cost {
                    chose_split = true;
                    split_flags.push(1);
                    for si in 0..4 {
                        let (cx, cy) = coords[si];
                        mode_grid_4[(m4_y + cy) * m4_w + (m4_x + cx)] = sub_modes[si];
                        mode_syms.push(sub_syms[si]);
                        dc_vals.push(sub_dcs[si]);
                        ac_4x4.push(sub_acs[si]);
                    }
                }
            }

            if !chose_split {
                split_flags.push(0);
                write_recon_block(&mut recon, width, height, x0, y0, 8, &best8_rec);
                let mv = best8_mode as u8;
                mode_grid_4[m4_y * m4_w + m4_x] = mv;
                mode_grid_4[m4_y * m4_w + (m4_x + 1)] = mv;
                mode_grid_4[(m4_y + 1) * m4_w + m4_x] = mv;
                mode_grid_4[(m4_y + 1) * m4_w + (m4_x + 1)] = mv;
                mode_syms.push(encode_mode_sym(mv, mpm8));
                dc_vals.push(best8_dc);
                ac_8x8.push(best8_ac);
            }
        }
    }

    (
        IntraPlaneV4Encoded {
            split_flags,
            mode_syms,
            dc_vals,
            ac_8x8,
            ac_4x4,
        },
        recon,
    )
}

/// Decodifica exactamente un plano intra `submodo 7` usando `split_flags`, `mode_syms`, `dc` y `AC`.
#[allow(clippy::too_many_arguments)]
fn decode_plane_intra_v4(
    split_flags: &[u8],
    mode_syms: &[u8],
    dc_vals: &[i16],
    ac_8x8: &[[i16; 63]],
    ac_4x4: &[[i16; 15]],
    width: usize,
    height: usize,
    quality: u8,
    is_chroma: bool,
    bias: i32,
    min_val: i32,
    max_val: i32,
) -> Result<Vec<i16>, String> {
    let bx_count = width.div_ceil(LOSSY_BLOCK);
    let by_count = height.div_ceil(LOSSY_BLOCK);
    let mb_count = bx_count * by_count;
    if split_flags.len() != mb_count {
        return Err(format!(
            "split_flags inválido en submodo 7: {} (esperados {mb_count})",
            split_flags.len()
        ));
    }

    let mut recon = vec![bias as i16; width * height];
    let mut mode_grid_4 = vec![IntraMode::Dc as u8; (bx_count * 2) * (by_count * 2)];
    let m4_w = bx_count * 2;

    let mut m_idx = 0usize;
    let mut d_idx = 0usize;
    let mut i8 = 0usize;
    let mut i4 = 0usize;
    let mut pred8 = [0i32; 64];
    let mut pred4 = [0i32; 16];
    let mut blk8 = [0i32; 64];
    let mut blk4 = [0i32; 16];
    let mut rec8 = [0i16; 64];
    let mut rec4 = [0i16; 16];

    for by in 0..by_count {
        for bx in 0..bx_count {
            let mb = by * bx_count + bx;
            let x0 = bx * LOSSY_BLOCK;
            let y0 = by * LOSSY_BLOCK;
            let m4_x = bx * 2;
            let m4_y = by * 2;
            let split = split_flags[mb];

            if split == 0 {
                if m_idx >= mode_syms.len() || d_idx >= dc_vals.len() || i8 >= ac_8x8.len() {
                    return Err("Flujo truncado al decodificar bloque 8×8 en submodo 7".into());
                }
                let left_m = (bx > 0).then(|| mode_grid_4[m4_y * m4_w + (m4_x - 1)]);
                let up_m = (by > 0).then(|| mode_grid_4[(m4_y - 1) * m4_w + m4_x]);
                let mpm = mpm_mode(left_m, up_m);
                let mv = decode_mode_sym(mode_syms[m_idx], mpm)?;
                let mode = IntraMode::from_u8(mv)?;
                m_idx += 1;

                let nb = IntraNeighbors::gather(&recon, width, height, x0, y0, 8, bias);
                nb.predict(mode, 8, bias, &mut pred8);

                blk8.fill(0);
                let dc = dc_vals[d_idx] as i32;
                d_idx += 1;
                let ac = &ac_8x8[i8];
                i8 += 1;
                for (band_idx, &(fr, fc)) in ZIGZAG_8X8.iter().enumerate() {
                    let step = dct_quant_step_v4(quality, is_chroma, fr, fc);
                    let q = if band_idx == 0 {
                        dc
                    } else {
                        ac[band_idx - 1] as i32
                    };
                    blk8[fr * 8 + fc] = q * step;
                }
                dct_2d_inverse_precise(&mut blk8);
                for i in 0..64 {
                    rec8[i] = (blk8[i] + pred8[i]).clamp(min_val, max_val) as i16;
                }
                write_recon_block(&mut recon, width, height, x0, y0, 8, &rec8);
                mode_grid_4[m4_y * m4_w + m4_x] = mv;
                mode_grid_4[m4_y * m4_w + (m4_x + 1)] = mv;
                mode_grid_4[(m4_y + 1) * m4_w + m4_x] = mv;
                mode_grid_4[(m4_y + 1) * m4_w + (m4_x + 1)] = mv;
            } else if split == 1 {
                let coords = [(0usize, 0usize), (1, 0), (0, 1), (1, 1)];
                for &(cx, cy) in &coords {
                    if m_idx >= mode_syms.len() || d_idx >= dc_vals.len() || i4 >= ac_4x4.len() {
                        return Err("Flujo truncado al decodificar bloque 4×4 en submodo 7".into());
                    }
                    let sx = x0 + cx * 4;
                    let sy = y0 + cy * 4;
                    let gx = m4_x + cx;
                    let gy = m4_y + cy;

                    let left_m = (gx > 0).then(|| mode_grid_4[gy * m4_w + (gx - 1)]);
                    let up_m = (gy > 0).then(|| mode_grid_4[(gy - 1) * m4_w + gx]);
                    let mpm = mpm_mode(left_m, up_m);
                    let mv = decode_mode_sym(mode_syms[m_idx], mpm)?;
                    let mode = IntraMode::from_u8(mv)?;
                    m_idx += 1;

                    let nb = IntraNeighbors::gather(&recon, width, height, sx, sy, 4, bias);
                    nb.predict(mode, 4, bias, &mut pred4);

                    blk4.fill(0);
                    let dc = dc_vals[d_idx] as i32;
                    d_idx += 1;
                    let ac = &ac_4x4[i4];
                    i4 += 1;
                    for (band_idx, &(fr, fc)) in ZIGZAG_4X4.iter().enumerate() {
                        let step = dct_quant_step_4x4_v4(quality, fr, fc);
                        let q = if band_idx == 0 {
                            dc
                        } else {
                            ac[band_idx - 1] as i32
                        };
                        blk4[fr * 4 + fc] = q * step;
                    }
                    dct_2d_4_inverse_precise(&mut blk4);
                    for i in 0..16 {
                        rec4[i] = (blk4[i] + pred4[i]).clamp(min_val, max_val) as i16;
                    }
                    write_recon_block(&mut recon, width, height, sx, sy, 4, &rec4);
                    mode_grid_4[gy * m4_w + gx] = mv;
                }
            } else {
                return Err(format!("Bandera split inválida en submodo 7: {split}"));
            }
        }
    }

    Ok(recon)
}

/// Filtro ***deblocking* entero adaptativo** aplicado únicamente en `quality <= 65`.
///
/// Suaviza saltos artificiales entre bloques `8×8` (y `4×4` en macrobloques divididos)
/// sin tocar bordes reales de alto contraste ni cruzar píxeles transparentes (`A == 0`).
pub fn deblock_plane_integer(
    plane: &mut [i16],
    alpha_mask: Option<&[i16]>,
    split_flags: Option<&[u8]>,
    width: usize,
    height: usize,
    quality: u8,
    is_chroma: bool,
    min_val: i32,
    max_val: i32,
) {
    if quality > 65 || width < 8 || height < 8 {
        return;
    }

    // Umbrales enteros escalados con la agresividad de la cuantización (más suave cerca de q=65).
    let (alpha_th, beta_th, tc) = match (quality, is_chroma) {
        (0..=20, false) => (28i32, 10i32, 6i32),
        (21..=35, false) => (20, 8, 4),
        (36..=50, false) => (14, 6, 3),
        (_, false) => (10, 4, 2),
        (0..=20, true) => (36, 12, 8),
        (21..=35, true) => (26, 9, 5),
        (36..=50, true) => (18, 7, 3),
        (_, true) => (12, 5, 2),
    };

    let bx_count = width.div_ceil(LOSSY_BLOCK);

    let filter_edge = |p1: &mut i16, p0: &mut i16, q0: &mut i16, q1: &mut i16| {
        let p1v = *p1 as i32;
        let p0v = *p0 as i32;
        let q0v = *q0 as i32;
        let q1v = *q1 as i32;

        if (p0v - q0v).abs() >= alpha_th
            || (p1v - p0v).abs() >= beta_th
            || (q1v - q0v).abs() >= beta_th
        {
            return;
        }
        let d = ((q0v - p0v) * 4 + (p1v - q1v) + 4) >> 3;
        let delta = d.clamp(-tc, tc);
        if delta == 0 {
            return;
        }
        *p0 = (p0v + delta).clamp(min_val, max_val) as i16;
        *q0 = (q0v - delta).clamp(min_val, max_val) as i16;
        if quality <= 45 {
            let d2 = (delta / 2).clamp(-(tc / 2).max(1), (tc / 2).max(1));
            *p1 = (p1v + d2).clamp(min_val, max_val) as i16;
            *q1 = (q1v - d2).clamp(min_val, max_val) as i16;
        }
    };

    let all_opaque = |a: usize, b: usize, c: usize, d: usize| -> bool {
        match alpha_mask {
            None => true,
            Some(m) => m[a] > 0 && m[b] > 0 && m[c] > 0 && m[d] > 0,
        }
    };

    // 1. Bordes verticales (`x` múltiplo de `8`, o `x = 8*bx + 4` si el bloque está dividido).
    for y in 0..height {
        let row = y * width;
        let by = y / LOSSY_BLOCK;
        for x in (4..width.saturating_sub(2)).step_by(4) {
            if x < 2 || x + 1 >= width {
                continue;
            }
            let is_8 = (x % 8) == 0;
            if !is_8 {
                let bx = x / LOSSY_BLOCK;
                let is_split = split_flags
                    .and_then(|sf| sf.get(by * bx_count + bx))
                    .is_some_and(|&s| s != 0);
                if !is_split {
                    continue;
                }
            }
            let i_p1 = row + x - 2;
            let i_p0 = row + x - 1;
            let i_q0 = row + x;
            let i_q1 = row + x + 1;
            if !all_opaque(i_p1, i_p0, i_q0, i_q1) {
                continue;
            }
            let (mut p1, mut p0, mut q0, mut q1) =
                (plane[i_p1], plane[i_p0], plane[i_q0], plane[i_q1]);
            filter_edge(&mut p1, &mut p0, &mut q0, &mut q1);
            plane[i_p1] = p1;
            plane[i_p0] = p0;
            plane[i_q0] = q0;
            plane[i_q1] = q1;
        }
    }

    // 2. Bordes horizontales (`y` múltiplo de `8`, o `y = 8*by + 4` si el bloque está dividido).
    for y in (4..height.saturating_sub(2)).step_by(4) {
        if y < 2 || y + 1 >= height {
            continue;
        }
        let is_8 = (y % 8) == 0;
        let by = y / LOSSY_BLOCK;
        for x in 0..width {
            if !is_8 {
                let bx = x / LOSSY_BLOCK;
                let is_split = split_flags
                    .and_then(|sf| sf.get(by * bx_count + bx))
                    .is_some_and(|&s| s != 0);
                if !is_split {
                    continue;
                }
            }
            let i_p1 = (y - 2) * width + x;
            let i_p0 = (y - 1) * width + x;
            let i_q0 = y * width + x;
            let i_q1 = (y + 1) * width + x;
            if !all_opaque(i_p1, i_p0, i_q0, i_q1) {
                continue;
            }
            let (mut p1, mut p0, mut q0, mut q1) =
                (plane[i_p1], plane[i_p0], plane[i_q0], plane[i_q1]);
            filter_edge(&mut p1, &mut p0, &mut q0, &mut q1);
            plane[i_p1] = p1;
            plane[i_p0] = p0;
            plane[i_q0] = q0;
            plane[i_q1] = q1;
        }
    }
}

/// Resultado completo de codificar una imagen `RGBA8` con `submodo 7`.
pub struct LossyIntraV4Encoded {
    pub y: IntraPlaneV4Encoded,
    pub co: IntraPlaneV4Encoded,
    pub cg: IntraPlaneV4Encoded,
}

/// Codifica los canales RGB de una imagen `RGBA8` usando `submodo 7` (`YCoCg-R + Intra 8×8/4×4`).
pub fn encode_lossy_intra_v4(
    rgba: &[u8],
    width: usize,
    height: usize,
    quality: u8,
    chroma: ChromaMode,
) -> LossyIntraV4Encoded {
    let pixels = width * height;
    let mut y_plane = Vec::with_capacity(pixels);
    let mut co_plane = Vec::with_capacity(pixels);
    let mut cg_plane = Vec::with_capacity(pixels);

    for px in rgba.chunks_exact(4) {
        let (y, co, cg) = rgb_to_ycocg_r(px[0], px[1], px[2]);
        y_plane.push(y);
        co_plane.push(co);
        cg_plane.push(cg);
    }

    let (y, _) = encode_plane_intra_v4(&y_plane, width, height, quality, false, true, 128, 0, 255);
    let (co, cg) = match chroma {
        ChromaMode::Sub420 => {
            let (co_sub, cw, ch) = downsample_420(&co_plane, width, height);
            let (cg_sub, _, _) = downsample_420(&cg_plane, width, height);
            let (co_e, _) =
                encode_plane_intra_v4(&co_sub, cw, ch, quality, true, false, 0, -255, 255);
            let (cg_e, _) =
                encode_plane_intra_v4(&cg_sub, cw, ch, quality, true, false, 0, -255, 255);
            (co_e, cg_e)
        }
        ChromaMode::Full444 => {
            let (co_e, _) =
                encode_plane_intra_v4(&co_plane, width, height, quality, true, false, 0, -255, 255);
            let (cg_e, _) =
                encode_plane_intra_v4(&cg_plane, width, height, quality, true, false, 0, -255, 255);
            (co_e, cg_e)
        }
    };

    LossyIntraV4Encoded { y, co, cg }
}

/// Reconstruye `RGBA8` a partir de planos `submodo 7`, aplicando *deblocking* entero si `q <= 65`.
#[allow(clippy::too_many_arguments)]
pub fn decode_lossy_intra_v4(
    y_enc: &IntraPlaneV4Encoded,
    co_enc: &IntraPlaneV4Encoded,
    cg_enc: &IntraPlaneV4Encoded,
    alpha_plane: Option<&[i16]>,
    width: usize,
    height: usize,
    quality: u8,
    chroma: ChromaMode,
) -> Result<Vec<u8>, String> {
    let mut y_plane = decode_plane_intra_v4(
        &y_enc.split_flags,
        &y_enc.mode_syms,
        &y_enc.dc_vals,
        &y_enc.ac_8x8,
        &y_enc.ac_4x4,
        width,
        height,
        quality,
        false,
        128,
        0,
        255,
    )?;

    if quality <= 65 {
        deblock_plane_integer(
            &mut y_plane,
            alpha_plane,
            Some(&y_enc.split_flags),
            width,
            height,
            quality,
            false,
            0,
            255,
        );
    }

    let (co_full, cg_full) = match chroma {
        ChromaMode::Sub420 => {
            let cw = width.div_ceil(2);
            let ch = height.div_ceil(2);
            let mut co_sub = decode_plane_intra_v4(
                &co_enc.split_flags,
                &co_enc.mode_syms,
                &co_enc.dc_vals,
                &co_enc.ac_8x8,
                &co_enc.ac_4x4,
                cw,
                ch,
                quality,
                true,
                0,
                -255,
                255,
            )?;
            let mut cg_sub = decode_plane_intra_v4(
                &cg_enc.split_flags,
                &cg_enc.mode_syms,
                &cg_enc.dc_vals,
                &cg_enc.ac_8x8,
                &cg_enc.ac_4x4,
                cw,
                ch,
                quality,
                true,
                0,
                -255,
                255,
            )?;
            if quality <= 65 {
                deblock_plane_integer(
                    &mut co_sub,
                    None,
                    None,
                    cw,
                    ch,
                    quality,
                    true,
                    -255,
                    255,
                );
                deblock_plane_integer(
                    &mut cg_sub,
                    None,
                    None,
                    cw,
                    ch,
                    quality,
                    true,
                    -255,
                    255,
                );
            }
            (
                upsample_420(&co_sub, cw, ch, width, height),
                upsample_420(&cg_sub, cw, ch, width, height),
            )
        }
        ChromaMode::Full444 => {
            let mut co_p = decode_plane_intra_v4(
                &co_enc.split_flags,
                &co_enc.mode_syms,
                &co_enc.dc_vals,
                &co_enc.ac_8x8,
                &co_enc.ac_4x4,
                width,
                height,
                quality,
                true,
                0,
                -255,
                255,
            )?;
            let mut cg_p = decode_plane_intra_v4(
                &cg_enc.split_flags,
                &cg_enc.mode_syms,
                &cg_enc.dc_vals,
                &cg_enc.ac_8x8,
                &cg_enc.ac_4x4,
                width,
                height,
                quality,
                true,
                0,
                -255,
                255,
            )?;
            if quality <= 65 {
                deblock_plane_integer(
                    &mut co_p,
                    alpha_plane,
                    None,
                    width,
                    height,
                    quality,
                    true,
                    -255,
                    255,
                );
                deblock_plane_integer(
                    &mut cg_p,
                    alpha_plane,
                    None,
                    width,
                    height,
                    quality,
                    true,
                    -255,
                    255,
                );
            }
            (co_p, cg_p)
        }
    };

    let pixels = width * height;
    let mut rgba = Vec::with_capacity(pixels * 4);
    for i in 0..pixels {
        let (r, g, b) = ycocg_r_to_rgb(y_plane[i], co_full[i], cg_full[i]);
        let a = match alpha_plane {
            Some(ap) => ap[i].clamp(0, 255) as u8,
            None => 255u8,
        };
        rgba.push(r);
        rgba.push(g);
        rgba.push(b);
        rgba.push(a);
    }

    Ok(rgba)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn dct_4x4_raw_es_precisa() {
        let orig: [i32; 16] = [
            100, 100, 100, 100, -50, -25, 25, 50, 120, 0, -120, 0, 17, -93, 61, -3,
        ];
        let mut work = orig;
        dct_2d_4_forward_raw(&mut work);
        for v in &mut work {
            *v = div_round_i32(*v, 2048);
        }
        dct_2d_4_inverse_precise(&mut work);
        for (&a, &b) in orig.iter().zip(work.iter()) {
            assert!(a.abs_diff(b) <= 1, "DCT 4×4 diff excesivo: {a} vs {b}");
        }
    }

    #[test]
    fn mpm_mode_roundtrip_completo() {
        for mpm in 0..INTRA_MODE_COUNT as u8 {
            for mode in 0..INTRA_MODE_COUNT as u8 {
                let sym = encode_mode_sym(mode, mpm);
                assert_eq!(decode_mode_sym(sym, mpm).unwrap(), mode);
            }
        }
    }

    #[test]
    fn submodo_7_roundtrip_intra_y_deblocking() {
        let w = 47usize;
        let h = 39usize;
        let mut rgba = Vec::with_capacity(w * h * 4);
        for y in 0..h {
            for x in 0..w {
                // Mezcla degradado suave (favorece 8×8/Planar) y bordes duros (favorece 4×4).
                let edge = if (x > 16 && x < 28 && y > 10 && y < 22) && ((x + y) % 3 == 0) {
                    240u8
                } else {
                    (x * 5) as u8
                };
                rgba.extend_from_slice(&[edge, (y * 6) as u8, ((x + y) * 3) as u8, 255u8]);
            }
        }

        for q in [35u8, 65, 85, 95] {
            let chroma = ChromaMode::for_quality(q);
            let enc = encode_lossy_intra_v4(&rgba, w, h, q, chroma);
            let y_ctx = encode_ac_plane_v4_ctx(&enc.y.ac_8x8, &enc.y.ac_4x4, &enc.y.split_flags).unwrap();
            let y_rans = crate::entropy::rans::encode_ctx(&y_ctx.tokens, &y_ctx.contexts, AC_V4_NUM_CTX).unwrap();
            let (y_ac8, y_ac4) = decode_ac_plane_v4_ctx(&y_rans, &y_ctx.extra_bits, &enc.y.split_flags).unwrap();
            assert_eq!(y_ac8, enc.y.ac_8x8);
            assert_eq!(y_ac4, enc.y.ac_4x4);

            let dec = decode_lossy_intra_v4(&enc.y, &enc.co, &enc.cg, None, w, h, q, chroma).unwrap();
            assert_eq!(dec.len(), rgba.len());
        }
    }

    #[test]
    fn deblocking_suaviza_escalon_pequeno_y_respeta_borde_duro() {
        let w = 16usize;
        let h = 16usize;
        let mut soft = vec![100i16; w * h];
        for y in 0..h {
            for x in 8..w {
                soft[y * w + x] = 108; // escalón de bloque de 8 (< alpha_th=14 en q=45)
            }
        }
        deblock_plane_integer(&mut soft, None, None, w, h, 45, false, 0, 255);
        assert!(soft[7] > 100 && soft[8] < 108, "Debe suavizar salto débil de bloque");

        let mut hard = vec![20i16; w * h];
        for y in 0..h {
            for x in 8..w {
                hard[y * w + x] = 220; // borde real de texto/objeto (200 >= alpha_th)
            }
        }
        deblock_plane_integer(&mut hard, None, None, w, h, 45, false, 0, 255);
        assert_eq!(hard[7], 20);
        assert_eq!(hard[8], 220);
    }
}
