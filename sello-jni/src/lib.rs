//! Puente JNI (v0.22.5) entre la app Android Kotlin y el núcleo puro Rust `sello`.
//!
//! Expone:
//! - Reproducción streaming real con `IDX1` seek y audio `PCM16` sincronizado.
//! - Codificación streaming desde frames `RGBA8` (`MediaCodec`/`ImageReader` sin GPL).
//! - Inspección detallada de cabecera, chunks y tabla de índice CRC32.
//! - Sesiones de benchmark justas (mismos frames `RGBA8`) para Sello, APNG y GIF.

mod competitors;
mod json;

use std::fs::File;
use std::io::BufWriter;
use std::path::Path;
use std::time::Instant;

use jni::EnvUnowned;
use jni::errors::{Result as JniResult, ThrowRuntimeExAndDefault};
use jni::objects::{JByteArray, JDoubleArray, JIntArray, JObject, JShortArray, JString};
use jni::sys::{jboolean, jint, jlong, jstring};

use sello::codec::{
    AudioTrack, EncodeOptions, StickerInput, StreamEncoder, StreamEvent, StreamingDecoder,
    compare_frames_rgba, decode_sticker, encode_sticker, inspect_sticker,
};
use sello::container::{FLAG_CLEAN_ALPHA, FLAG_HAS_AUDIO, FLAG_LOOP, FLAG_NEAR_LOSSLESS};
use sello::synthetic::{SyntheticScene, generate_synthetic_sticker};

use crate::competitors::{bench_apng, bench_gif, format_bench_json};
use crate::json::escape;

/// Estado persistente de un codificador streaming abierto desde Kotlin.
struct EncoderSession {
    encoder: StreamEncoder<BufWriter<File>>,
}

/// Estado persistente de un reproductor streaming con soporte `IDX1` y audio.
struct PlayerSession {
    decoder: StreamingDecoder,
}

/// Convierte un `JString` a `String` en JNI 0.22.
fn read_jstring(env: &mut jni::Env<'_>, s: &JString<'_>) -> JniResult<String> {
    Ok(s.mutf8_chars(env)?.to_string())
}

/// Copia un slice `&[u8]` hacia un `JByteArray` usando cast seguro `u8 -> i8`.
fn write_bytes_to_java(
    env: &jni::Env<'_>,
    dst: &JByteArray<'_>,
    src: &[u8],
) -> JniResult<()> {
    // SAFETY: `u8` e `i8` comparten exactamente tamaño (1 byte) y alineación (1).
    let signed = unsafe { std::slice::from_raw_parts(src.as_ptr() as *const i8, src.len()) };
    dst.set_region(env, 0, signed)
}

/// Lee completamente un `JByteArray` hacia un `Vec<u8>`.
fn read_bytes_from_java(env: &jni::Env<'_>, src: &JByteArray<'_>) -> JniResult<Vec<u8>> {
    let len = src.len(env)?;
    let mut signed = vec![0i8; len];
    src.get_region(env, 0, &mut signed)?;
    let mut out = Vec::with_capacity(len);
    for b in signed {
        out.push(b as u8);
    }
    Ok(out)
}

/// Devuelve un `jstring` de error JSON uniforme en lugar de abortar la app.
fn make_json_string(env: &mut jni::Env<'_>, text: &str) -> JniResult<jstring> {
    Ok(env.new_string(text)?.into_raw())
}

fn json_error(msg: &str) -> String {
    format!("{{\"ok\":false,\"error\":\"{}\"}}", escape(msg))
}

#[unsafe(no_mangle)]
pub extern "system" fn Java_com_sello_app_nativebridge_SelloNative_nativeVersion<'caller>(
    mut unowned: EnvUnowned<'caller>,
    _this: JObject<'caller>,
) -> jstring {
    unowned
        .with_env(|env| -> JniResult<jstring> {
            make_json_string(env, "Sello Core 0.2.0 (Rust 1.101, 32/64 bits entero)")
        })
        .resolve::<ThrowRuntimeExAndDefault>()
}

#[unsafe(no_mangle)]
pub extern "system" fn Java_com_sello_app_nativebridge_SelloNative_nativeGenerateDemo<'caller>(
    mut unowned: EnvUnowned<'caller>,
    _this: JObject<'caller>,
    output_path: JString<'caller>,
    scene: jint,
    width: jint,
    height: jint,
    frames: jint,
    fps: jint,
    with_audio: jboolean,
    epsilon: jint,
    clean_alpha: jboolean,
) -> jstring {
    unowned
        .with_env(|env| -> JniResult<jstring> {
            let path_str = read_jstring(env, &output_path)?;
            let syn_scene = if scene == 0 {
                SyntheticScene::Grafico
            } else {
                SyntheticScene::Video
            };
            let w = width.clamp(16, 1024) as u16;
            let h = height.clamp(16, 1024) as u16;
            let fc = frames.clamp(1, 3600) as u32;
            let fps_u = fps.clamp(1, 60) as u32;
            let eps = epsilon.clamp(0, 8) as u8;
            let input = generate_synthetic_sticker(syn_scene, w, h, fc, fps_u, with_audio != 0);

            let opts = EncodeOptions {
                epsilon: eps,
                gop_size: fps_u.min(60) as u16,
                clean_alpha: clean_alpha != 0,
                loop_playback: true,
            };

            let t0 = Instant::now();
            let res = (|| -> Result<String, String> {
                let encoded = encode_sticker(&input, &opts)?;
                std::fs::write(&path_str, &encoded)
                    .map_err(|e| format!("No se pudo guardar {path_str}: {e}"))?;
                let enc_ms = t0.elapsed().as_secs_f64() * 1000.0;
                Ok(format!(
                    "{{\"ok\":true,\"path\":\"{}\",\"bytes\":{},\"frames\":{},\"encodeMs\":{:.2}}}",
                    escape(&path_str),
                    encoded.len(),
                    fc,
                    enc_ms
                ))
            })();

            match res {
                Ok(ok_json) => make_json_string(env, &ok_json),
                Err(e) => make_json_string(env, &json_error(&e)),
            }
        })
        .resolve::<ThrowRuntimeExAndDefault>()
}

#[unsafe(no_mangle)]
pub extern "system" fn Java_com_sello_app_nativebridge_SelloNative_nativeInspectFile<'caller>(
    mut unowned: EnvUnowned<'caller>,
    _this: JObject<'caller>,
    file_path: JString<'caller>,
) -> jstring {
    unowned
        .with_env(|env| -> JniResult<jstring> {
            let path_str = read_jstring(env, &file_path)?;
            let res = (|| -> Result<String, String> {
                let data = std::fs::read(&path_str)
                    .map_err(|e| format!("No se pudo leer {path_str}: {e}"))?;
                let info = inspect_sticker(&data)?;
                let h = &info.header;
                let ratio = if info.total_bytes > 0 {
                    info.raw_video_bytes as f64 / info.total_bytes as f64
                } else {
                    0.0
                };
                let dec = StreamingDecoder::open(Path::new(&path_str))?;
                let kf_indices: Vec<String> = dec
                    .index()
                    .iter()
                    .filter(|e| e.is_keyframe)
                    .take(24)
                    .map(|e| e.frame_index.to_string())
                    .collect();

                Ok(format!(
                    "{{\"ok\":true,\"width\":{},\"height\":{},\"fpsNum\":{},\"fpsDen\":{},\"fps\":{:.3},\"frameCount\":{},\"durationMs\":{},\"gopSize\":{},\"epsilon\":{},\"audioChannels\":{},\"audioSampleRate\":{},\"hasAudio\":{},\"isNearLossless\":{},\"cleanAlpha\":{},\"loop\":{},\"totalBytes\":{},\"rawVideoBytes\":{},\"ratio\":{:.3},\"keyframeCount\":{},\"deltaFrameCount\":{},\"audioChunkCount\":{},\"videoPayloadBytes\":{},\"audioPayloadBytes\":{},\"indexEntries\":{},\"crcOk\":true,\"keyframes\":[{}]}}",
                    h.width,
                    h.height,
                    h.fps_num,
                    h.fps_den,
                    h.fps_display(),
                    h.frame_count,
                    h.duration_ms(),
                    h.gop_size,
                    h.epsilon,
                    h.audio_channels,
                    h.audio_sample_rate,
                    (h.flags & FLAG_HAS_AUDIO) != 0,
                    (h.flags & FLAG_NEAR_LOSSLESS) != 0,
                    (h.flags & FLAG_CLEAN_ALPHA) != 0,
                    (h.flags & FLAG_LOOP) != 0,
                    info.total_bytes,
                    info.raw_video_bytes,
                    ratio,
                    info.keyframe_count,
                    info.delta_frame_count,
                    info.audio_chunk_count,
                    info.video_payload_bytes,
                    info.audio_payload_bytes,
                    dec.index().len(),
                    kf_indices.join(","),
                ))
            })();

            match res {
                Ok(ok_json) => make_json_string(env, &ok_json),
                Err(e) => make_json_string(env, &json_error(&e)),
            }
        })
        .resolve::<ThrowRuntimeExAndDefault>()
}

#[unsafe(no_mangle)]
pub extern "system" fn Java_com_sello_app_nativebridge_SelloNative_nativeRenderThumbnail<'caller>(
    mut unowned: EnvUnowned<'caller>,
    _this: JObject<'caller>,
    file_path: JString<'caller>,
    out_rgba: JByteArray<'caller>,
    max_dim: jint,
) -> jni::sys::jintArray {
    unowned
        .with_env(|env| -> JniResult<jni::sys::jintArray> {
            let path_str = read_jstring(env, &file_path)?;
            let mut dec = match StreamingDecoder::open(Path::new(&path_str)) {
                Ok(d) => d,
                Err(_) => return Ok(std::ptr::null_mut()),
            };
            let w = dec.header().width as usize;
            let h = dec.header().height as usize;

            let mut first_frame = None;
            while let Ok(Some(ev)) = dec.next_event() {
                if let StreamEvent::Frame { rgba, .. } = ev {
                    first_frame = Some(rgba);
                    break;
                }
            }
            let Some(rgba) = first_frame else {
                return Ok(std::ptr::null_mut());
            };

            let limit = max_dim.clamp(16, 256) as usize;
            let (tw, th) = if w >= h {
                let nw = limit.min(w);
                let nh = ((nw * h) / w.max(1)).max(1);
                (nw, nh)
            } else {
                let nh = limit.min(h);
                let nw = ((nh * w) / h.max(1)).max(1);
                (nw, nh)
            };

            let out_cap = out_rgba.len(env)?;
            if out_cap < tw * th * 4 {
                return Ok(std::ptr::null_mut());
            }

            let mut thumb = vec![0u8; tw * th * 4];
            for y in 0..th {
                let sy = (y * h) / th;
                for x in 0..tw {
                    let sx = (x * w) / tw;
                    let si = (sy * w + sx) * 4;
                    let di = (y * tw + x) * 4;
                    thumb[di..di + 4].copy_from_slice(&rgba[si..si + 4]);
                }
            }

            write_bytes_to_java(env, &out_rgba, &thumb)?;
            let dims = JIntArray::new(env, 2)?;
            dims.set_region(env, 0, &[tw as i32, th as i32])?;
            Ok(dims.into_raw())
        })
        .resolve::<ThrowRuntimeExAndDefault>()
}

#[unsafe(no_mangle)]
pub extern "system" fn Java_com_sello_app_nativebridge_SelloNative_nativeOpenPlayer<'caller>(
    mut unowned: EnvUnowned<'caller>,
    _this: JObject<'caller>,
    file_path: JString<'caller>,
) -> jlong {
    unowned
        .with_env(|env| -> JniResult<jlong> {
            let path_str = read_jstring(env, &file_path)?;
            match StreamingDecoder::open(Path::new(&path_str)) {
                Ok(decoder) => {
                    let boxed = Box::new(PlayerSession { decoder });
                    Ok(Box::into_raw(boxed) as jlong)
                }
                Err(_) => Ok(0),
            }
        })
        .resolve::<ThrowRuntimeExAndDefault>()
}

#[unsafe(no_mangle)]
pub extern "system" fn Java_com_sello_app_nativebridge_SelloNative_nativeGetPlayerHeader<'caller>(
    mut unowned: EnvUnowned<'caller>,
    _this: JObject<'caller>,
    handle: jlong,
) -> jstring {
    unowned
        .with_env(|env| -> JniResult<jstring> {
            if handle == 0 {
                return make_json_string(env, &json_error("Handle de reproductor nulo"));
            }
            let session = unsafe { &*(handle as *const PlayerSession) };
            let h = session.decoder.header();
            let text = format!(
                "{{\"ok\":true,\"width\":{},\"height\":{},\"fpsNum\":{},\"fpsDen\":{},\"fps\":{:.3},\"frameCount\":{},\"durationMs\":{},\"gopSize\":{},\"epsilon\":{},\"audioChannels\":{},\"audioSampleRate\":{},\"hasAudio\":{},\"cleanAlpha\":{},\"loop\":{},\"indexEntries\":{}}}",
                h.width,
                h.height,
                h.fps_num,
                h.fps_den,
                h.fps_display(),
                h.frame_count,
                h.duration_ms(),
                h.gop_size,
                h.epsilon,
                h.audio_channels,
                h.audio_sample_rate,
                (h.flags & FLAG_HAS_AUDIO) != 0,
                (h.flags & FLAG_CLEAN_ALPHA) != 0,
                (h.flags & FLAG_LOOP) != 0,
                session.decoder.index().len(),
            );
            make_json_string(env, &text)
        })
        .resolve::<ThrowRuntimeExAndDefault>()
}

/// Lee el siguiente evento del reproductor streaming:
/// - `1`: fotograma escrito en `rgba_out` (`meta = [frameIdx, timestampMs, isKey, len]`)
/// - `2`: audio PCM16 escrito en `audio_out` (`meta = [timestampMs, samplesCount, 0, 0]`)
/// - `0`: fin de archivo
/// - `-1`: error
#[unsafe(no_mangle)]
pub extern "system" fn Java_com_sello_app_nativebridge_SelloNative_nativeNextEvent<'caller>(
    mut unowned: EnvUnowned<'caller>,
    _this: JObject<'caller>,
    handle: jlong,
    rgba_out: JByteArray<'caller>,
    audio_out: JShortArray<'caller>,
    meta_out: JIntArray<'caller>,
) -> jint {
    unowned
        .with_env(|env| -> JniResult<jint> {
            if handle == 0 {
                return Ok(-1);
            }
            let session = unsafe { &mut *(handle as *mut PlayerSession) };
            match session.decoder.next_event() {
                Ok(Some(StreamEvent::Frame {
                    frame_index,
                    timestamp_ms,
                    is_keyframe,
                    rgba,
                })) => {
                    let cap = rgba_out.len(env)?;
                    if rgba.len() > cap {
                        return Ok(-1);
                    }
                    write_bytes_to_java(env, &rgba_out, &rgba)?;
                    meta_out.set_region(
                        env,
                        0,
                        &[
                            frame_index as i32,
                            timestamp_ms as i32,
                            if is_keyframe { 1 } else { 0 },
                            rgba.len() as i32,
                        ],
                    )?;
                    Ok(1)
                }
                Ok(Some(StreamEvent::Audio {
                    timestamp_ms,
                    samples,
                })) => {
                    let cap = audio_out.len(env)?;
                    let count = samples.len().min(cap);
                    audio_out.set_region(env, 0, &samples[..count])?;
                    meta_out.set_region(env, 0, &[timestamp_ms as i32, count as i32, 0, 0])?;
                    Ok(2)
                }
                Ok(None) => Ok(0),
                Err(_) => Ok(-1),
            }
        })
        .resolve::<ThrowRuntimeExAndDefault>()
}

#[unsafe(no_mangle)]
pub extern "system" fn Java_com_sello_app_nativebridge_SelloNative_nativeSeekFrame<'caller>(
    mut unowned: EnvUnowned<'caller>,
    _this: JObject<'caller>,
    handle: jlong,
    frame_index: jint,
) -> jboolean {
    unowned
        .with_env(|env| -> JniResult<jboolean> {
            let _ = env;
            if handle == 0 {
                return Ok(0);
            }
            let session = unsafe { &mut *(handle as *mut PlayerSession) };
            let target = frame_index.max(0) as u32;
            Ok(if session.decoder.seek_to_frame(target).is_ok() { 1 } else { 0 })
        })
        .resolve::<ThrowRuntimeExAndDefault>()
}

#[unsafe(no_mangle)]
pub extern "system" fn Java_com_sello_app_nativebridge_SelloNative_nativeClosePlayer<'caller>(
    mut unowned: EnvUnowned<'caller>,
    _this: JObject<'caller>,
    handle: jlong,
) {
    let _ = unowned.with_env(|_env| -> JniResult<()> {
        if handle != 0 {
            unsafe {
                drop(Box::from_raw(handle as *mut PlayerSession));
            }
        }
        Ok(())
    });
}

#[unsafe(no_mangle)]
pub extern "system" fn Java_com_sello_app_nativebridge_SelloNative_nativeEncodeStart<'caller>(
    mut unowned: EnvUnowned<'caller>,
    _this: JObject<'caller>,
    output_path: JString<'caller>,
    width: jint,
    height: jint,
    fps_num: jint,
    fps_den: jint,
    epsilon: jint,
    gop_size: jint,
    clean_alpha: jboolean,
    loop_playback: jboolean,
    audio_channels: jint,
    audio_sample_rate: jint,
    audio_samples: JShortArray<'caller>,
) -> jlong {
    unowned
        .with_env(|env| -> JniResult<jlong> {
            let path_str = read_jstring(env, &output_path)?;
            let audio = if audio_channels > 0 && audio_sample_rate > 0 && !audio_samples.is_null() {
                let len = audio_samples.len(env)?;
                if len > 0 {
                    let mut buf = vec![0i16; len];
                    audio_samples.get_region(env, 0, &mut buf)?;
                    Some(AudioTrack {
                        sample_rate: audio_sample_rate as u32,
                        channels: audio_channels.clamp(1, 2) as u8,
                        samples: buf,
                    })
                } else {
                    None
                }
            } else {
                None
            };

            let file = match File::create(&path_str) {
                Ok(f) => f,
                Err(_) => return Ok(0),
            };
            let opts = EncodeOptions {
                epsilon: epsilon.clamp(0, 8) as u8,
                gop_size: gop_size.clamp(1, 300) as u16,
                clean_alpha: clean_alpha != 0,
                loop_playback: loop_playback != 0,
            };
            match StreamEncoder::new(
                BufWriter::new(file),
                width as u16,
                height as u16,
                fps_num.max(1) as u32,
                fps_den.max(1) as u32,
                audio,
                &opts,
            ) {
                Ok(encoder) => Ok(Box::into_raw(Box::new(EncoderSession { encoder })) as jlong),
                Err(_) => Ok(0),
            }
        })
        .resolve::<ThrowRuntimeExAndDefault>()
}

#[unsafe(no_mangle)]
pub extern "system" fn Java_com_sello_app_nativebridge_SelloNative_nativeEncodePushFrame<'caller>(
    mut unowned: EnvUnowned<'caller>,
    _this: JObject<'caller>,
    handle: jlong,
    rgba: JByteArray<'caller>,
) -> jboolean {
    unowned
        .with_env(|env| -> JniResult<jboolean> {
            if handle == 0 {
                return Ok(0);
            }
            let session = unsafe { &mut *(handle as *mut EncoderSession) };
            let bytes = read_bytes_from_java(env, &rgba)?;
            Ok(if session.encoder.push_frame(&bytes).is_ok() { 1 } else { 0 })
        })
        .resolve::<ThrowRuntimeExAndDefault>()
}

#[unsafe(no_mangle)]
pub extern "system" fn Java_com_sello_app_nativebridge_SelloNative_nativeEncodeFinish<'caller>(
    mut unowned: EnvUnowned<'caller>,
    _this: JObject<'caller>,
    handle: jlong,
) -> jstring {
    unowned
        .with_env(|env| -> JniResult<jstring> {
            if handle == 0 {
                return make_json_string(env, &json_error("Handle de codificador nulo"));
            }
            let session = unsafe { Box::from_raw(handle as *mut EncoderSession) };
            match session.encoder.finish() {
                Ok(stats) => {
                    let text = format!(
                        "{{\"ok\":true,\"totalBytes\":{},\"frameCount\":{},\"keyframeCount\":{},\"deltaFrameCount\":{},\"audioChunkCount\":{}}}",
                        stats.total_bytes,
                        stats.frame_count,
                        stats.keyframe_count,
                        stats.delta_frame_count,
                        stats.audio_chunk_count,
                    );
                    make_json_string(env, &text)
                }
                Err(e) => make_json_string(env, &json_error(&e)),
            }
        })
        .resolve::<ThrowRuntimeExAndDefault>()
}

#[unsafe(no_mangle)]
pub extern "system" fn Java_com_sello_app_nativebridge_SelloNative_nativeEncodeCancel<'caller>(
    mut unowned: EnvUnowned<'caller>,
    _this: JObject<'caller>,
    handle: jlong,
) {
    let _ = unowned.with_env(|_env| -> JniResult<()> {
        if handle != 0 {
            unsafe {
                drop(Box::from_raw(handle as *mut EncoderSession));
            }
        }
        Ok(())
    });
}

// =========================================================================
// SESIONES DE BENCHMARK (mismos frames RGBA8 para todos los competidores)
// =========================================================================

#[unsafe(no_mangle)]
pub extern "system" fn Java_com_sello_app_nativebridge_SelloNative_nativeCreateSyntheticBenchSession<
    'caller,
>(
    mut unowned: EnvUnowned<'caller>,
    _this: JObject<'caller>,
    scene: jint,
    width: jint,
    height: jint,
    frames: jint,
    fps: jint,
    with_audio: jboolean,
) -> jlong {
    unowned
        .with_env(|_env| -> JniResult<jlong> {
            let syn_scene = if scene == 0 {
                SyntheticScene::Grafico
            } else {
                SyntheticScene::Video
            };
            let input = generate_synthetic_sticker(
                syn_scene,
                width.clamp(16, 1024) as u16,
                height.clamp(16, 1024) as u16,
                frames.clamp(1, 300) as u32,
                fps.clamp(1, 60) as u32,
                with_audio != 0,
            );
            Ok(Box::into_raw(Box::new(input)) as jlong)
        })
        .resolve::<ThrowRuntimeExAndDefault>()
}

#[unsafe(no_mangle)]
pub extern "system" fn Java_com_sello_app_nativebridge_SelloNative_nativeCreateEmptyBenchSession<
    'caller,
>(
    mut unowned: EnvUnowned<'caller>,
    _this: JObject<'caller>,
    width: jint,
    height: jint,
    fps_num: jint,
    fps_den: jint,
    audio_channels: jint,
    audio_sample_rate: jint,
    audio_samples: JShortArray<'caller>,
) -> jlong {
    unowned
        .with_env(|env| -> JniResult<jlong> {
            let audio = if audio_channels > 0 && audio_sample_rate > 0 && !audio_samples.is_null() {
                let len = audio_samples.len(env)?;
                if len > 0 {
                    let mut buf = vec![0i16; len];
                    audio_samples.get_region(env, 0, &mut buf)?;
                    Some(AudioTrack {
                        sample_rate: audio_sample_rate as u32,
                        channels: audio_channels.clamp(1, 2) as u8,
                        samples: buf,
                    })
                } else {
                    None
                }
            } else {
                None
            };
            let input = StickerInput {
                width: width.clamp(16, 1024) as u16,
                height: height.clamp(16, 1024) as u16,
                fps_num: fps_num.max(1) as u32,
                fps_den: fps_den.max(1) as u32,
                frames: Vec::new(),
                audio,
            };
            Ok(Box::into_raw(Box::new(input)) as jlong)
        })
        .resolve::<ThrowRuntimeExAndDefault>()
}

#[unsafe(no_mangle)]
pub extern "system" fn Java_com_sello_app_nativebridge_SelloNative_nativeAddBenchFrame<'caller>(
    mut unowned: EnvUnowned<'caller>,
    _this: JObject<'caller>,
    handle: jlong,
    rgba: JByteArray<'caller>,
) -> jboolean {
    unowned
        .with_env(|env| -> JniResult<jboolean> {
            if handle == 0 {
                return Ok(0);
            }
            let session = unsafe { &mut *(handle as *mut StickerInput) };
            let bytes = read_bytes_from_java(env, &rgba)?;
            let expected = session.width as usize * session.height as usize * 4;
            if bytes.len() != expected {
                return Ok(0);
            }
            session.frames.push(bytes);
            Ok(1)
        })
        .resolve::<ThrowRuntimeExAndDefault>()
}

#[unsafe(no_mangle)]
pub extern "system" fn Java_com_sello_app_nativebridge_SelloNative_nativeGetBenchFrame<'caller>(
    mut unowned: EnvUnowned<'caller>,
    _this: JObject<'caller>,
    handle: jlong,
    index: jint,
    out_rgba: JByteArray<'caller>,
) -> jboolean {
    unowned
        .with_env(|env| -> JniResult<jboolean> {
            if handle == 0 || index < 0 {
                return Ok(0);
            }
            let session = unsafe { &*(handle as *const StickerInput) };
            let Some(frame) = session.frames.get(index as usize) else {
                return Ok(0);
            };
            let cap = out_rgba.len(env)?;
            if cap < frame.len() {
                return Ok(0);
            }
            write_bytes_to_java(env, &out_rgba, frame)?;
            Ok(1)
        })
        .resolve::<ThrowRuntimeExAndDefault>()
}

#[unsafe(no_mangle)]
pub extern "system" fn Java_com_sello_app_nativebridge_SelloNative_nativeGetBenchFrameCount<
    'caller,
>(
    mut unowned: EnvUnowned<'caller>,
    _this: JObject<'caller>,
    handle: jlong,
) -> jint {
    unowned
        .with_env(|_env| -> JniResult<jint> {
            if handle == 0 {
                return Ok(0);
            }
            let session = unsafe { &*(handle as *const StickerInput) };
            Ok(session.frames.len() as jint)
        })
        .resolve::<ThrowRuntimeExAndDefault>()
}

#[unsafe(no_mangle)]
pub extern "system" fn Java_com_sello_app_nativebridge_SelloNative_nativeFreeBenchSession<'caller>(
    mut unowned: EnvUnowned<'caller>,
    _this: JObject<'caller>,
    handle: jlong,
) {
    let _ = unowned.with_env(|_env| -> JniResult<()> {
        if handle != 0 {
            unsafe {
                drop(Box::from_raw(handle as *mut StickerInput));
            }
        }
        Ok(())
    });
}

#[unsafe(no_mangle)]
pub extern "system" fn Java_com_sello_app_nativebridge_SelloNative_nativeBenchSello<'caller>(
    mut unowned: EnvUnowned<'caller>,
    _this: JObject<'caller>,
    handle: jlong,
    epsilon: jint,
    clean_alpha: jboolean,
    gop_size: jint,
    include_audio: jboolean,
) -> jstring {
    unowned
        .with_env(|env| -> JniResult<jstring> {
            if handle == 0 {
                return make_json_string(env, &json_error("Sesión de benchmark nula"));
            }
            let base = unsafe { &*(handle as *const StickerInput) };
            let input = StickerInput {
                width: base.width,
                height: base.height,
                fps_num: base.fps_num,
                fps_den: base.fps_den,
                frames: base.frames.clone(),
                audio: if include_audio != 0 {
                    base.audio.clone()
                } else {
                    None
                },
            };
            let raw_bytes = input.frames.iter().map(|f| f.len()).sum::<usize>();
            let eps = epsilon.clamp(0, 8) as u8;
            let use_clean_alpha = clean_alpha != 0;
            let opts = EncodeOptions {
                epsilon: eps,
                gop_size: gop_size.clamp(1, 300) as u16,
                clean_alpha: use_clean_alpha,
                loop_playback: true,
            };
            let (id, label, note) = if eps == 0 && !use_clean_alpha {
                (
                    "sello_lossless",
                    "Sello Lossless (ε=0)",
                    "Matemática entera exacta bit a bit",
                )
            } else if eps == 0 && clean_alpha {
                (
                    "sello_clean_alpha",
                    "Sello Clean-Alpha",
                    "Lossless visual (RGB=0 donde A=0)",
                )
            } else {
                (
                    "sello_near",
                    "Sello Near-Lossless",
                    "Error máximo acotado |x-x̂| <= ε",
                )
            };

            let res = (|| -> Result<String, String> {
                let t_enc = Instant::now();
                let encoded = encode_sticker(&input, &opts)?;
                let encode_ms = t_enc.elapsed().as_secs_f64() * 1000.0;

                let t_dec = Instant::now();
                let decoded = decode_sticker(&encoded)?;
                let decode_ms = t_dec.elapsed().as_secs_f64() * 1000.0;

                let q = compare_frames_rgba(&input.frames, &decoded.frames)?;
                let full_label = if eps > 0 {
                    format!("{label} (ε={eps})")
                } else {
                    label.to_string()
                };
                let full_id = if eps > 0 {
                    format!("{id}_{eps}")
                } else {
                    id.to_string()
                };
                Ok(format_bench_json(
                    &full_id,
                    &full_label,
                    "sello",
                    encoded.len(),
                    raw_bytes,
                    encode_ms,
                    decode_ms,
                    q.bit_exact,
                    q.max_error,
                    q.mae,
                    q.psnr_db,
                    input.audio.is_some(),
                    "MIT / Apache-2.0",
                    note,
                ))
            })();

            match res {
                Ok(ok_json) => make_json_string(env, &ok_json),
                Err(e) => make_json_string(env, &json_error(&e)),
            }
        })
        .resolve::<ThrowRuntimeExAndDefault>()
}

#[unsafe(no_mangle)]
pub extern "system" fn Java_com_sello_app_nativebridge_SelloNative_nativeBenchApng<'caller>(
    mut unowned: EnvUnowned<'caller>,
    _this: JObject<'caller>,
    handle: jlong,
) -> jstring {
    unowned
        .with_env(|env| -> JniResult<jstring> {
            if handle == 0 {
                return make_json_string(env, &json_error("Sesión de benchmark nula"));
            }
            let input = unsafe { &*(handle as *const StickerInput) };
            match bench_apng(input) {
                Ok(ok_json) => make_json_string(env, &ok_json),
                Err(e) => make_json_string(env, &json_error(&e)),
            }
        })
        .resolve::<ThrowRuntimeExAndDefault>()
}

#[unsafe(no_mangle)]
pub extern "system" fn Java_com_sello_app_nativebridge_SelloNative_nativeBenchGif<'caller>(
    mut unowned: EnvUnowned<'caller>,
    _this: JObject<'caller>,
    handle: jlong,
) -> jstring {
    unowned
        .with_env(|env| -> JniResult<jstring> {
            if handle == 0 {
                return make_json_string(env, &json_error("Sesión de benchmark nula"));
            }
            let input = unsafe { &*(handle as *const StickerInput) };
            match bench_gif(input) {
                Ok(ok_json) => make_json_string(env, &ok_json),
                Err(e) => make_json_string(env, &json_error(&e)),
            }
        })
        .resolve::<ThrowRuntimeExAndDefault>()
}

/// Calcula `[MAE, MaxError, PSNR (-1 si infinito)]` entre dos buffers `RGBA8` exactos.
#[unsafe(no_mangle)]
pub extern "system" fn Java_com_sello_app_nativebridge_SelloNative_nativeCompareRgba<'caller>(
    mut unowned: EnvUnowned<'caller>,
    _this: JObject<'caller>,
    orig: JByteArray<'caller>,
    decoded: JByteArray<'caller>,
) -> jni::sys::jdoubleArray {
    unowned
        .with_env(|env| -> JniResult<jni::sys::jdoubleArray> {
            let a = read_bytes_from_java(env, &orig)?;
            let b = read_bytes_from_java(env, &decoded)?;
            let len = a.len().min(b.len());
            let mut sum_abs = 0u64;
            let mut sum_sq = 0u128;
            let mut max_err = 0u8;
            for i in 0..len {
                let d = a[i].abs_diff(b[i]);
                if d > max_err {
                    max_err = d;
                }
                sum_abs += d as u64;
                sum_sq += (d as u128) * (d as u128);
            }
            let (mae, psnr) = if len == 0 {
                (0.0, 0.0)
            } else {
                let m = sum_abs as f64 / len as f64;
                let mse = sum_sq as f64 / len as f64;
                let p = if mse == 0.0 {
                    -1.0
                } else {
                    10.0 * ((255.0 * 255.0) / mse).log10()
                };
                (m, p)
            };
            let arr = JDoubleArray::new(env, 3)?;
            arr.set_region(env, 0, &[mae, max_err as f64, psnr])?;
            Ok(arr.into_raw())
        })
        .resolve::<ThrowRuntimeExAndDefault>()
}
