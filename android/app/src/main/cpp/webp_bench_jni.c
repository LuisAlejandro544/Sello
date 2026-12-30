// Puente JNI en C para ejecutar benchmarks reales de WebP animado lossless
// usando `libwebp v1.6.0` (BSD-3-Clause). Totalmente aislado del códec `.sllo`.

#include <jni.h>
#include <math.h>
#include <stdint.h>
#include <stdio.h>
#include <stdlib.h>
#include <string.h>
#include <time.h>

#include "webp/demux.h"
#include "webp/encode.h"
#include "webp/mux.h"

static double now_ms(void) {
    struct timespec ts;
    clock_gettime(CLOCK_MONOTONIC, &ts);
    return (double)ts.tv_sec * 1000.0 + (double)ts.tv_nsec / 1000000.0;
}

static jstring make_err(JNIEnv* env, const char* msg) {
    char buf[512];
    snprintf(buf, sizeof(buf), "{\"ok\":false,\"error\":\"%s\"}", msg);
    return (*env)->NewStringUTF(env, buf);
}

JNIEXPORT jstring JNICALL
Java_com_sello_app_nativebridge_WebpBenchNative_nativeWebpVersion(JNIEnv* env, jobject thiz) {
    (void)thiz;
    int v = WebPGetEncoderVersion();
    char buf[128];
    snprintf(buf, sizeof(buf), "libwebp %d.%d.%d (BSD-3-Clause)",
             (v >> 16) & 0xFF, (v >> 8) & 0xFF, v & 0xFF);
    return (*env)->NewStringUTF(env, buf);
}

// Recibe los frames concatenados en un único array RGBA8 (count * width * height * 4),
// codifica WebP animado lossless real y decodifica de vuelta para medir peso, ms y error exacto.
JNIEXPORT jstring JNICALL
Java_com_sello_app_nativebridge_WebpBenchNative_nativeBenchWebpLossless(
    JNIEnv* env,
    jobject thiz,
    jbyteArray all_frames_rgba,
    jint width,
    jint height,
    jint frame_count,
    jint fps_num,
    jint fps_den,
    jint method
) {
    (void)thiz;
    if (width <= 0 || height <= 0 || frame_count <= 0) {
        return make_err(env, "Dimensiones o frames inválidos para WebP");
    }

    size_t frame_bytes = (size_t)width * (size_t)height * 4u;
    size_t total_raw = frame_bytes * (size_t)frame_count;
    jsize arr_len = (*env)->GetArrayLength(env, all_frames_rgba);
    if ((size_t)arr_len < total_raw) {
        return make_err(env, "Buffer RGBA insuficiente para WebP");
    }

    jbyte* raw_signed = (*env)->GetByteArrayElements(env, all_frames_rgba, NULL);
    if (!raw_signed) {
        return make_err(env, "No se pudo leer el buffer RGBA en WebP JNI");
    }
    const uint8_t* raw_frames = (const uint8_t*)raw_signed;

    int clamped_method = method < 0 ? 0 : (method > 6 ? 6 : method);
    int frame_dur_ms = (int)((1000LL * (long long)(fps_den > 0 ? fps_den : 1)) /
                             (long long)(fps_num > 0 ? fps_num : 30));
    if (frame_dur_ms < 1) frame_dur_ms = 1;

    WebPAnimEncoderOptions enc_opts;
    WebPAnimEncoderOptionsInit(&enc_opts);
    enc_opts.minimize_size = (clamped_method >= 5) ? 1 : 0;
    enc_opts.anim_params.loop_count = 0;

    WebPConfig config;
    WebPConfigInit(&config);
    config.lossless = 1;
    config.quality = 100.0f;
    config.method = clamped_method;
    config.exact = 1; // Mantiene exactitud bit a bit incluso bajo alpha == 0.
    config.thread_level = 1;

    if (!WebPValidateConfig(&config)) {
        (*env)->ReleaseByteArrayElements(env, all_frames_rgba, raw_signed, JNI_ABORT);
        return make_err(env, "Configuración libwebp inválida");
    }

    double t_enc = now_ms();
    WebPAnimEncoder* enc = WebPAnimEncoderNew(width, height, &enc_opts);
    if (!enc) {
        (*env)->ReleaseByteArrayElements(env, all_frames_rgba, raw_signed, JNI_ABORT);
        return make_err(env, "No se pudo crear WebPAnimEncoder");
    }

    for (int i = 0; i < frame_count; i++) {
        WebPPicture pic;
        if (!WebPPictureInit(&pic)) {
            WebPAnimEncoderDelete(enc);
            (*env)->ReleaseByteArrayElements(env, all_frames_rgba, raw_signed, JNI_ABORT);
            return make_err(env, "WebPPictureInit falló");
        }
        pic.use_argb = 1;
        pic.width = width;
        pic.height = height;
        if (!WebPPictureImportRGBA(&pic, raw_frames + (size_t)i * frame_bytes, width * 4)) {
            WebPPictureFree(&pic);
            WebPAnimEncoderDelete(enc);
            (*env)->ReleaseByteArrayElements(env, all_frames_rgba, raw_signed, JNI_ABORT);
            return make_err(env, "WebPPictureImportRGBA falló");
        }
        if (!WebPAnimEncoderAdd(enc, &pic, i * frame_dur_ms, &config)) {
            WebPPictureFree(&pic);
            WebPAnimEncoderDelete(enc);
            (*env)->ReleaseByteArrayElements(env, all_frames_rgba, raw_signed, JNI_ABORT);
            return make_err(env, WebPAnimEncoderGetError(enc));
        }
        WebPPictureFree(&pic);
    }

    WebPAnimEncoderAdd(enc, NULL, frame_count * frame_dur_ms, NULL);

    WebPData webp_data;
    WebPDataInit(&webp_data);
    if (!WebPAnimEncoderAssemble(enc, &webp_data)) {
        WebPDataClear(&webp_data);
        WebPAnimEncoderDelete(enc);
        (*env)->ReleaseByteArrayElements(env, all_frames_rgba, raw_signed, JNI_ABORT);
        return make_err(env, "WebPAnimEncoderAssemble falló");
    }
    double encode_ms = now_ms() - t_enc;
    WebPAnimEncoderDelete(enc);

    // Decodificación real con WebPAnimDecoder y comparación píxel a píxel.
    double t_dec = now_ms();
    WebPAnimDecoderOptions dec_opts;
    WebPAnimDecoderOptionsInit(&dec_opts);
    dec_opts.color_mode = MODE_RGBA;
    WebPAnimDecoder* dec = WebPAnimDecoderNew(&webp_data, &dec_opts);
    if (!dec) {
        WebPDataClear(&webp_data);
        (*env)->ReleaseByteArrayElements(env, all_frames_rgba, raw_signed, JNI_ABORT);
        return make_err(env, "No se pudo crear WebPAnimDecoder");
    }

    uint64_t sum_abs = 0;
    double sum_sq = 0.0;
    uint8_t max_err = 0;
    int decoded_count = 0;
    uint8_t* buf = NULL;
    int timestamp = 0;

    while (WebPAnimDecoderHasMoreFrames(dec) && decoded_count < frame_count) {
        if (!WebPAnimDecoderGetNext(dec, &buf, &timestamp)) {
            break;
        }
        const uint8_t* orig = raw_frames + (size_t)decoded_count * frame_bytes;
        for (size_t p = 0; p < frame_bytes; p++) {
            int d = (int)orig[p] - (int)buf[p];
            uint8_t ad = (uint8_t)(d < 0 ? -d : d);
            if (ad > max_err) max_err = ad;
            sum_abs += ad;
            sum_sq += (double)ad * (double)ad;
        }
        decoded_count++;
    }
    double decode_ms = now_ms() - t_dec;
    WebPAnimDecoderDelete(dec);

    size_t encoded_bytes = webp_data.size;
    WebPDataClear(&webp_data);
    (*env)->ReleaseByteArrayElements(env, all_frames_rgba, raw_signed, JNI_ABORT);

    if (decoded_count != frame_count) {
        return make_err(env, "Cantidad de frames decodificados en WebP no coincide");
    }

    double total_samples = (double)total_raw;
    double mae = (double)sum_abs / total_samples;
    double mse = sum_sq / total_samples;
    double psnr = (mse == 0.0) ? -1.0 : (10.0 * log10((255.0 * 255.0) / mse));
    double ratio = (encoded_bytes > 0) ? ((double)total_raw / (double)encoded_bytes) : 0.0;

    char json_out[1024];
    snprintf(
        json_out, sizeof(json_out),
        "{\"ok\":true,\"id\":\"webp_lossless_m%d\",\"label\":\"WebP Lossless (m=%d)\","
        "\"category\":\"competitor\",\"available\":true,"
        "\"bytes\":%zu,\"rawBytes\":%zu,\"ratio\":%.4f,"
        "\"encodeMs\":%.3f,\"decodeMs\":%.3f,"
        "\"bitExact\":%s,\"maxError\":%u,\"mae\":%.6f,\"psnrDb\":%.4f,"
        "\"hasAudio\":false,\"license\":\"BSD-3-Clause\","
        "\"note\":\"libwebp animado lossless (sin audio)\"}",
        clamped_method, clamped_method,
        encoded_bytes, total_raw, ratio,
        encode_ms, decode_ms,
        (max_err == 0) ? "true" : "false",
        (unsigned)max_err, mae, psnr
    );
    return (*env)->NewStringUTF(env, json_out);
}
