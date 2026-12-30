//! Puente WebAssembly (ABI C minimalista) entre navegadores/PWA y el núcleo puro Rust `sello`.
//!
//! No usa `wasm-bindgen` ni librerías con licencias copyleft: se instancia directamente
//! con `WebAssembly.instantiateStreaming` o `WebAssembly.instantiate` desde cualquier
//! Web Worker, app web o sitio externo que quiera renderizar stickers `.sllo`.
//!
//! Toda la aritmética de compresión y descompresión ocurre dentro de `sello`
//! usando enteros deterministas (`submodo 7`, `Intra 8×8/4×4`, `DCT v4`, `rANS` 12 ctx).

use std::cell::RefCell;

use sello::codec::{
    ImageEncodeOptions, decode_sticker, encode_image_sticker, inspect_sticker,
};
use sello::container::{
    FLAG_CLEAN_ALPHA, FLAG_HAS_AUDIO, FLAG_LOOP, FLAG_LOSSY, FLAG_NEAR_LOSSLESS,
};

const VERSION: &str = "Sello Core 0.3.0 (WASM · Intra 8×8/4×4 / submodo 7)";

/// Estado interno reutilizable en el hilo único de ejecución WebAssembly.
#[derive(Default)]
struct WasmState {
    result: Vec<u8>,
    error: Vec<u8>,
    last_width: u32,
    last_height: u32,
    last_is_lossy: u32,
}

thread_local! {
    static STATE: RefCell<WasmState> = RefCell::new(WasmState::default());
}

/// Guarda un resultado exitoso y limpia el último error.
fn set_result(bytes: Vec<u8>, width: u32, height: u32, is_lossy: bool) {
    STATE.with(|cell| {
        let mut st = cell.borrow_mut();
        st.result = bytes;
        st.error.clear();
        st.last_width = width;
        st.last_height = height;
        st.last_is_lossy = u32::from(is_lossy);
    });
}

/// Guarda un mensaje de error UTF-8 legible para la interfaz JS/TS.
fn set_error(msg: impl Into<String>) {
    let text = msg.into();
    STATE.with(|cell| {
        let mut st = cell.borrow_mut();
        st.result.clear();
        st.error = text.into_bytes();
    });
}

/// Escapa caracteres especiales para emitir JSON válido sin dependencias externas.
fn escape_json(input: &str) -> String {
    let mut out = String::with_capacity(input.len());
    for ch in input.chars() {
        match ch {
            '"' => out.push_str("\\\""),
            '\\' => out.push_str("\\\\"),
            '\n' => out.push_str("\\n"),
            '\r' => out.push_str("\\r"),
            '\t' => out.push_str("\\t"),
            c if c.is_control() => out.push(' '),
            c => out.push(c),
        }
    }
    out
}

/// Reserva `len` bytes en memoria lineal de WebAssembly para que JS escriba entradas.
#[unsafe(no_mangle)]
pub extern "C" fn sello_alloc(len: usize) -> *mut u8 {
    if len == 0 {
        return std::ptr::null_mut();
    }
    let mut buf = Vec::<u8>::with_capacity(len);
    let ptr = buf.as_mut_ptr();
    std::mem::forget(buf);
    ptr
}

/// Libera un bloque previamente reservado con `sello_alloc`.
///
/// # Safety
/// El llamador debe pasar exactamente el puntero y longitud devueltos por `sello_alloc`.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn sello_free(ptr: *mut u8, len: usize) {
    if ptr.is_null() || len == 0 {
        return;
    }
    unsafe {
        drop(Vec::from_raw_parts(ptr, 0, len));
    }
}

/// Puntero al buffer de salida de la última operación exitosa.
#[unsafe(no_mangle)]
pub extern "C" fn sello_result_ptr() -> *const u8 {
    STATE.with(|cell| cell.borrow().result.as_ptr())
}

/// Longitud en bytes del buffer de salida de la última operación exitosa.
#[unsafe(no_mangle)]
pub extern "C" fn sello_result_len() -> usize {
    STATE.with(|cell| cell.borrow().result.len())
}

/// Puntero al último mensaje de error en UTF-8.
#[unsafe(no_mangle)]
pub extern "C" fn sello_error_ptr() -> *const u8 {
    STATE.with(|cell| cell.borrow().error.as_ptr())
}

/// Longitud en bytes del último mensaje de error en UTF-8.
#[unsafe(no_mangle)]
pub extern "C" fn sello_error_len() -> usize {
    STATE.with(|cell| cell.borrow().error.len())
}

/// Ancho de la última imagen decodificada.
#[unsafe(no_mangle)]
pub extern "C" fn sello_decode_width() -> u32 {
    STATE.with(|cell| cell.borrow().last_width)
}

/// Alto de la última imagen decodificada.
#[unsafe(no_mangle)]
pub extern "C" fn sello_decode_height() -> u32 {
    STATE.with(|cell| cell.borrow().last_height)
}

/// `1` si el último archivo decodificado/codificado usó modo lossy (`FLAG_LOSSY`), `0` si fue lossless.
#[unsafe(no_mangle)]
pub extern "C" fn sello_decode_is_lossy() -> u32 {
    STATE.with(|cell| cell.borrow().last_is_lossy)
}

/// Puntero al texto de versión del motor.
#[unsafe(no_mangle)]
pub extern "C" fn sello_version_ptr() -> *const u8 {
    VERSION.as_ptr()
}

/// Longitud en bytes del texto de versión del motor.
#[unsafe(no_mangle)]
pub extern "C" fn sello_version_len() -> usize {
    VERSION.len()
}

/// Codifica un buffer `RGBA8` (`width × height × 4`) en un archivo binario `.sllo`.
///
/// - `quality`: `1..=100` (ignorado si `lossless != 0`).
/// - `lossless`: `1` fuerza modo exacto bit a bit (`ε=0`); `0` usa `Intra 8×8/4×4` (`submodo 7`).
/// - `clean_alpha`: `1` limpia RGB oculto donde `alpha == 0`.
///
/// Devuelve `0` en éxito (bytes `.sllo` en `sello_result_ptr/len`) o `1` en error.
///
/// # Safety
/// `rgba_ptr` debe apuntar a al menos `width * height * 4` bytes legibles en memoria WASM.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn sello_encode_image(
    rgba_ptr: *const u8,
    width: u32,
    height: u32,
    quality: u32,
    lossless: u32,
    clean_alpha: u32,
) -> i32 {
    if rgba_ptr.is_null() {
        set_error("El buffer RGBA de entrada está vacío.");
        return 1;
    }
    let Some(w) = u16::try_from(width).ok().filter(|&v| v > 0 && v <= 1024) else {
        set_error(format!("Ancho inválido ({width}): debe estar entre 1 y 1024."));
        return 1;
    };
    let Some(h) = u16::try_from(height).ok().filter(|&v| v > 0 && v <= 1024) else {
        set_error(format!("Alto inválido ({height}): debe estar entre 1 y 1024."));
        return 1;
    };
    let byte_len = (w as usize) * (h as usize) * 4;
    let rgba = unsafe { std::slice::from_raw_parts(rgba_ptr, byte_len) };

    let opts = ImageEncodeOptions {
        lossy_quality: if lossless != 0 {
            None
        } else {
            Some(quality.clamp(1, 100) as u8)
        },
        audio_quality: None,
        clean_alpha: clean_alpha != 0,
        loop_playback: true,
    };

    match encode_image_sticker(rgba, w, h, None, &opts) {
        Ok(encoded) => {
            let is_lossy = inspect_sticker(&encoded)
                .map(|info| (info.header.flags & FLAG_LOSSY) != 0)
                .unwrap_or(lossless == 0);
            set_result(encoded, w as u32, h as u32, is_lossy);
            0
        }
        Err(err) => {
            set_error(err);
            1
        }
    }
}

/// Decodifica un archivo `.sllo` y deja el primer fotograma `RGBA8` en `sello_result_ptr/len`.
///
/// Devuelve `0` en éxito (con `sello_decode_width`, `sello_decode_height` y `sello_decode_is_lossy`
/// actualizados) o `1` en error.
///
/// # Safety
/// `sllo_ptr` debe apuntar a al menos `sllo_len` bytes legibles en memoria WASM.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn sello_decode(sllo_ptr: *const u8, sllo_len: usize) -> i32 {
    if sllo_ptr.is_null() || sllo_len == 0 {
        set_error("El archivo .sllo está vacío.");
        return 1;
    }
    let bytes = unsafe { std::slice::from_raw_parts(sllo_ptr, sllo_len) };
    match decode_sticker(bytes) {
        Ok(decoded) => {
            let Some(first_frame) = decoded.frames.into_iter().next() else {
                set_error("El archivo .sllo no contiene ningún fotograma.");
                return 1;
            };
            let w = decoded.header.width as u32;
            let h = decoded.header.height as u32;
            let is_lossy = (decoded.header.flags & FLAG_LOSSY) != 0;
            set_result(first_frame, w, h, is_lossy);
            0
        }
        Err(err) => {
            set_error(err);
            1
        }
    }
}

/// Inspecciona la cabecera y chunks de un `.sllo` sin descomprimir todos los píxeles.
/// Deja un objeto JSON UTF-8 en `sello_result_ptr/len`.
///
/// # Safety
/// `sllo_ptr` debe apuntar a al menos `sllo_len` bytes legibles en memoria WASM.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn sello_inspect(sllo_ptr: *const u8, sllo_len: usize) -> i32 {
    if sllo_ptr.is_null() || sllo_len == 0 {
        set_error("El archivo .sllo está vacío.");
        return 1;
    }
    let bytes = unsafe { std::slice::from_raw_parts(sllo_ptr, sllo_len) };
    match inspect_sticker(bytes) {
        Ok(info) => {
            let h = &info.header;
            let is_lossy = (h.flags & FLAG_LOSSY) != 0;
            let json = format!(
                "{{\"ok\":true,\"width\":{},\"height\":{},\"frameCount\":{},\"totalBytes\":{},\"rawVideoBytes\":{},\"videoPayloadBytes\":{},\"keyframeCount\":{},\"epsilon\":{},\"isLossy\":{},\"isNearLossless\":{},\"cleanAlpha\":{},\"loop\":{},\"hasAudio\":{},\"crcOk\":true,\"version\":\"{}\"}}",
                h.width,
                h.height,
                h.frame_count,
                info.total_bytes,
                info.raw_video_bytes,
                info.video_payload_bytes,
                info.keyframe_count,
                h.epsilon,
                is_lossy,
                (h.flags & FLAG_NEAR_LOSSLESS) != 0,
                (h.flags & FLAG_CLEAN_ALPHA) != 0,
                (h.flags & FLAG_LOOP) != 0,
                (h.flags & FLAG_HAS_AUDIO) != 0,
                escape_json(VERSION),
            );
            set_result(json.into_bytes(), h.width as u32, h.height as u32, is_lossy);
            0
        }
        Err(err) => {
            set_error(err);
            1
        }
    }
}

/// Calcula métricas reales de fidelidad entre el buffer `RGBA8` original y el decodificado.
///
/// Escribe 3 valores `f64` en `out_metrics_ptr`: `[mae, max_error, psnr_db]`.
/// Cuando la imagen es idéntica bit a bit (`mse == 0`), `psnr_db` vale `-1.0`.
///
/// # Safety
/// `orig_ptr` y `dec_ptr` deben tener `len` bytes legibles; `out_metrics_ptr` espacio para 3 `f64`.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn sello_compare_rgba(
    orig_ptr: *const u8,
    dec_ptr: *const u8,
    len: usize,
    out_metrics_ptr: *mut f64,
) -> i32 {
    if orig_ptr.is_null() || dec_ptr.is_null() || out_metrics_ptr.is_null() || len == 0 {
        set_error("Parámetros inválidos al comparar imágenes RGBA.");
        return 1;
    }
    let a = unsafe { std::slice::from_raw_parts(orig_ptr, len) };
    let b = unsafe { std::slice::from_raw_parts(dec_ptr, len) };
    let mut sum_abs = 0u64;
    let mut sum_sq = 0u128;
    let mut max_err = 0u8;
    let mut compared_samples = 0u64;

    // Recorre píxeles RGBA ignorando RGB invisible cuando ambos píxeles son totalmente transparentes
    let pixel_bytes = len - (len % 4);
    for i in (0..pixel_bytes).step_by(4) {
        let a_alpha = a[i + 3];
        let b_alpha = b[i + 3];
        let da = a_alpha.abs_diff(b_alpha);
        if da > max_err {
            max_err = da;
        }
        sum_abs += da as u64;
        sum_sq += (da as u128) * (da as u128);
        compared_samples += 1;

        if a_alpha > 0 || b_alpha > 0 {
            for c in 0..3 {
                let d = a[i + c].abs_diff(b[i + c]);
                if d > max_err {
                    max_err = d;
                }
                sum_abs += d as u64;
                sum_sq += (d as u128) * (d as u128);
                compared_samples += 1;
            }
        }
    }

    let denom = compared_samples.max(1) as f64;
    let mae = sum_abs as f64 / denom;
    let mse = sum_sq as f64 / denom;
    let psnr = if mse == 0.0 {
        -1.0
    } else {
        10.0 * ((255.0 * 255.0) / mse).log10()
    };

    unsafe {
        *out_metrics_ptr.add(0) = mae;
        *out_metrics_ptr.add(1) = max_err as f64;
        *out_metrics_ptr.add(2) = psnr;
    }
    0
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn puente_wasm_codifica_inspecciona_y_decodifica_imagen() {
        let (w, h) = (32u32, 32u32);
        let mut rgba = vec![0u8; (w * h * 4) as usize];
        for y in 0..h {
            for x in 0..w {
                let i = ((y * w + x) * 4) as usize;
                rgba[i] = (x * 8) as u8;
                rgba[i + 1] = (y * 8) as u8;
                rgba[i + 2] = 180;
                rgba[i + 3] = 255;
            }
        }

        let enc_rc = unsafe { sello_encode_image(rgba.as_ptr(), w, h, 85, 0, 1) };
        assert_eq!(enc_rc, 0);
        let sllo = STATE.with(|cell| cell.borrow().result.clone());
        assert!(sllo.len() > 48);

        let ins_rc = unsafe { sello_inspect(sllo.as_ptr(), sllo.len()) };
        assert_eq!(ins_rc, 0);
        let json = STATE.with(|cell| String::from_utf8(cell.borrow().result.clone()).unwrap());
        assert!(json.contains("\"width\":32"));
        assert!(json.contains("\"crcOk\":true"));

        let dec_rc = unsafe { sello_decode(sllo.as_ptr(), sllo.len()) };
        assert_eq!(dec_rc, 0);
        assert_eq!(sello_decode_width(), w);
        assert_eq!(sello_decode_height(), h);

        let decoded = STATE.with(|cell| cell.borrow().result.clone());
        assert_eq!(decoded.len(), rgba.len());

        let mut metrics = [0f64; 3];
        let cmp_rc = unsafe {
            sello_compare_rgba(rgba.as_ptr(), decoded.as_ptr(), rgba.len(), metrics.as_mut_ptr())
        };
        assert_eq!(cmp_rc, 0);
        assert!(metrics[1] <= 40.0);
    }

    #[test]
    fn puente_wasm_lossless_es_exacto() {
        let (w, h) = (16u32, 16u32);
        let mut rgba = vec![0u8; (w * h * 4) as usize];
        for i in (0..rgba.len()).step_by(4) {
            rgba[i] = 40;
            rgba[i + 1] = 160;
            rgba[i + 2] = 220;
            rgba[i + 3] = 255;
        }

        let enc_rc = unsafe { sello_encode_image(rgba.as_ptr(), w, h, 100, 1, 0) };
        assert_eq!(enc_rc, 0);
        let sllo = STATE.with(|cell| cell.borrow().result.clone());

        let dec_rc = unsafe { sello_decode(sllo.as_ptr(), sllo.len()) };
        assert_eq!(dec_rc, 0);
        assert_eq!(sello_decode_is_lossy(), 0);
        let decoded = STATE.with(|cell| cell.borrow().result.clone());
        assert_eq!(decoded, rgba);
    }
}
