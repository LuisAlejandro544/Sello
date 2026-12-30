# Roadmap de **Sello** (`.sllo`)

Hoja de ruta priorizada del formato propio de stickers animados con audio.

---

## Prioridad #1 (Implementado en código — listo para compilar en GitHub Actions): App Android **`.APK`**

Se creó **Sello Studio** (`android/`), aplicación Android instalable (`.APK`, distribución directa / Uptodown, `arm64-v8a` + `armeabi-v7a`, `minSdk = 24`) con **Kotlin 2.5.0**, **AGP 9.5.3**, **Gradle 9.6.0** y **Jetpack Compose BOM 2026.11.01**.

### Entregables creados
1. **Núcleo Rust expuesto como librería (`sello/src/lib.rs`) + `StreamingDecoder`:**
   - Añadido `StreamingDecoder` con soporte real de salto temporal **`IDX1`** y decodificación sincronizada de chunks de audio **`PCM16`**.
   - Sin `ffmpeg` ni códecs externos dentro del crate `sello`.
2. **Puente nativo Rust JNI (`sello-jni/`, `libsello_jni.so`) y `libwebp v1.6.0` (`libsello_webp.so`):**
   - `sello-jni` usa **`jni 0.22.5`** (`MIT OR Apache-2.0`) y aísla los competidores **APNG lossless (`png 0.18.1`)** y **GIF animado (`gif 0.14.2`)** fuera del formato `.sllo`.
   - `android/app/src/main/cpp/` compila **`webmproject/libwebp v1.6.0` (`BSD-3-Clause`)** real vía CMake para comparar contra WebP animado lossless.
3. **App Android modular en Kotlin con 5 pantallas:**
   - **Galería:** resumen, filtros, miniaturas Rust, generación de demos, importación `.sllo`, compartir y eliminar.
   - **Reproductor:** reproducción streaming real, fondo seleccionable (tablero/oscuro/claro/azul), bucle, velocidad, paso cuadro a cuadro, salto `IDX1`, audio `AudioTrack` en corrutina y telemetría de decode.
   - **Convertidor:** selección de video de galería sin GPL (`MediaMetadataRetriever` + `MediaCodec` -> `StreamEncoder` Rust), presets `256`/`512`/`1024`, `epsilon 0..=8`, GOP, `clean-alpha` y audio PCM16.
   - **Bench (Arena de Benchmarks):** compara Sello (`lossless`, `clean-alpha`, `near-lossless ε=1`) contra **WebP Lossless (`libwebp v1.6.0`)**, **APNG Lossless**, **GIF Animado**, **MP4 H.264 (`MediaCodec OS`)** y **WebM VP9 (`MediaCodec OS`)**, con gráficas interactivas (Tamaño / Encode / Decode / PSNR) y botón para compartir reporte.
   - **Sistema:** inspector binario CRC32/IDX1 y diagnóstico de hardware (`32/64 bits`, RAM, librerías `.so` y encoders `MediaCodec`).
4. **Workflow manual `.github/workflows/android-apk.yml`:**
   - Activación exclusivamente por **`workflow_dispatch`**: verifica/prueba Rust, compila `libsello_jni.so` para `arm64-v8a` y `armeabi-v7a` (`nttld/setup-ndk@v1`), clona `libwebp v1.6.0`, compila el `.APK` con Gradle `9.6.0` y lo deja **únicamente como artefacto descargable en la pestaña Actions** (sin publicarlo en Releases).

---

## Prioridad #2: Arreglos rápidos de la herramienta CLI en Termux

- Corregir el visor ANSI (`sello/src/viewer.rs`):
  - Leer dimensiones reales de terminal mediante `ioctl(TIOCGWINSZ)` (evitar `56×28` fijo en vertical).
  - Usar pantalla alternativa (`\x1b[?1049h` / `\x1b[?1049l`) y truncar la barra inferior al ancho real para eliminar *line wrap*, duplicación de imagen y restos como `"lo Hz"`.
  - Añadir acción opcional para exportar vista previa y abrirla con `termux-open` en la galería Android.
- Mejorar estética del menú de consola en Termux (marcos, colores, navegación más clara).

---

## Prioridad #3: Mejoras matemáticas y de CPU del núcleo Rust (Fase 2 del códec)

Basadas en las mediciones reales ya obtenidas (CLI y prueba real `ssstik_io` en teléfono):
- **Probado en teléfono real (`TECNO KL5`, video `ssstik_io` 14.3 s):**
  - **Tope automático de FPS y GOP:** verificado (`857f` -> `429f` a 30 fps reales, `423 I / 434 P` -> `15 I / 414 P`).
  - **Pendiente de corregir (regresión detectada en `ε=0`):** el archivo subió de `71.41 MB` a `74.63 MB` y la codificación tardó **`415.9 s`** (~1 s/frame) porque `submodo 2` aplica predicción espacial 2D sobre residuos temporales con ruido y `LZ-Sello` usa `CHAIN_DEPTH = 4` en planos incompresibles.
- **Implementado en código:**
  - **P-frames (`submodos 2 y 3`):** residuo temporal en `YCoCg-R` (lossless) o `RGBA` directo (near-lossless) con modos compactos de 2 bits + deltas MV y semilla de movimiento vecino (requiere ajustar cuándo usar predicción espacial).
  - **`rANS` sin divisiones:** multiplicación entera recíproca precalculada (idéntica en 32 y 64 bits).
  - **Doble buffer y reutilización de memoria:** `StreamEncoder` (incluido audio bajo demanda) y `StreamingDecoder` (`next_event_ref()` sin clonar frames por iteración) + `extend_from_within` en `LZ-Sello` + salida temprana en `motion.rs`.
  - **Tope automático de FPS del origen:** `clamp_target_fps` en Rust, `ffprobe` en CLI y `MediaExtractor` en Android para impedir duplicar videos de 30 fps a 60 fps.
  - **Audio desacoplado en `PlayerScreen.kt`:** `AudioTrack` (`minBuf * 4`) en corrutina independiente con `Channel<ShortArray>`.
- **Pendiente para siguientes iteraciones:**
  - **Corregir velocidad y tamaño en `lossless`:** no forzar predicción espacial 2D sobre residuos temporales ruidosos, limitar/desactivar `CHAIN_DEPTH = 4` en planos de alta entropía y ajustar el umbral de fallback a I-frame.
  - **Deltas sobre paleta e indexado de 1–4 bits** (cuando un fotograma tiene `<= 16` o `<= 4` colores únicos) para superar a WebP lossless en stickers gráficos.
  - **Modelado de contexto de orden 1** en `rANS` y tablas adaptativas por bloque.
  - **Partición adaptativa de bloques** (`16×16` / `8×8` / `4×4`) y búsqueda de movimiento refinada (más allá de `±8 px`).
  - **Benchmarks completos** con videos reales en `256×256`, `512×512` y `1024×1024` (con y sin audio) dentro del `.APK` y en GitHub Actions.

---

## Prioridad #4 (Meta principal del códec): Modo **`lossy` propio** (100% entero y determinista)

Objetivo: lograr tamaños competitivos en imágenes y video real manteniendo el motor `.sllo` **100% propio en Rust, solo CPU, sin H.264/VP9/WebP ni punto flotante**, con resultados idénticos en 32 y 64 bits.

- **Implementado y verificado para stickers de imagen fija + audio (`39/39` tests en Rust `1.101.0`):**
  - `math/lossy.rs`: **`DCT 8×8 v3` (`submodo 6`)** sin doble redondeo intermedio, **escala de crominancia `Co`/`Cg` corregida al doble rango real de `YCoCg-R`** (`16×` vs `8×` en `Y`), *dead-zone* suavizada (`q>=98`, `88..97`, `70..87`, `<70`), predicción DC 2D (`MED`), **`4:4:4`** (`q>=90`) / **`4:2:0`** (`q<90`), **AC en zigzag `EOB`/`ZRL`/`(run, cat)` con `rANS` multicontexto (4 bandas de frecuencia)**, **alpha binario `1 bit`** cuando no hay semitransparencias y ***edge padding* automático** en `A=0` para evitar halos DCT. Mantiene decodificación de `submodo 3` (`WHT 8×8`), `submodo 4` (`DCT v1`) y `submodo 5` (`DCT v2`).
  - `entropy/rans.rs` + `entropy/mod.rs`: `encode_ctx` / `RansCtxDecoder` sin divisiones (determinista en 32/64 bits) y `compress_extra_bits` ligero (sin `LZ-Sello` en bits aleatorios de signo/magnitud).
  - `codec/encoder.rs` / `decoder.rs`: keyframe **`submodo 6`** (`FLAG_LOSSY`), **fallback condicional a lossless** solo si `q>=88` o `lossy >= width*height/2` (evita doble encode en fotos `q<=85`) y soporte de `alpha_mode = 0/1/2`.
- **Prueba justa HD *El Grito* (`512×512`, Edvard Munch 1893, Dominio Público, `master_sin_texto.png` `592 KB`, `master_con_texto.png` `619 KB`, `master_alpha.png` recorte circular con ruido oculto en `A=0`; Sello medido en Rust puro `--release` sin FFmpeg, competidores con `ffmpeg 4.4.2` y `libaom-av1 -cpu-used 6`):**
  - **Lossless (`MaxE=0`):** sin texto WebP l6 `304.25 KB` (`452.7 ms`) · **Sello `329.52 KB` (`+8.3%`, `138.55 ms` enc / `18.18 ms` dec puro Rust)** · PNG l9 `591.80 KB`.
  - **Salto `submodo 5` → `submodo 6` (`sin texto`):**
    - `q=95`: `166.70 KB` (`41.98 dB`) → **`124.44 KB` (`42.27 dB`, `-25.3%`, `+0.29 dB`, `11.62 ms` dec)**.
    - `q=85`: `51.80 KB` (`35.41 dB`) → **`44.98 KB` (`36.03 dB`, `-13.2%`, `+0.62 dB`, `12.78 ms` enc / `8.13 ms` dec)**.
    - `q=75`: `35.84 KB` (`34.17 dB`) → **`31.32 KB` (`34.82 dB`, `-12.6%`, `+0.65 dB`, `7.39 ms` dec)**.
    - `q=65`: `26.68 KB` (`33.26 dB`) → **`23.37 KB` (`33.95 dB`, `-12.4%`, `+0.69 dB`)**.
    - `q=45`: `18.13 KB` (`32.25 dB`) → **`15.93 KB` (`32.97 dB`, `-12.1%`, `+0.72 dB`, `10.51 ms` enc / `7.70 ms` dec)**.
    - `q=30`: `12.44 KB` (`31.35 dB`) → **`10.93 KB` (`31.98 dB`, `-12.1%`, `+0.63 dB`)**.
    - `q=10`: `3.80 KB` (`28.56 dB`) → **`3.24 KB` (`29.13 dB`, `-14.7%`, `+0.57 dB`)**.
  - **Comparativa en `512×512` (peso, calidad y velocidad):**
    - **1º AV1** (máxima compresión: `crf=24` `20.27 KB / 35.11 dB`, `crf=32` `9.63 KB / 33.27 dB`), pero es el más lento (`600–756 ms` enc incluso en `-cpu-used 6`).
    - **2º WebP / JPEG** (muy parejos con **Sello** en ~16–50 KB: en `~16 KB` Sello `q=45` `15.93 KB / 32.97 dB / MaxE 59` empata a WebP `q=45` `15.94 KB / 33.03 dB / MaxE 67` y supera a JPEG `q=15` `16.42 KB / 32.64 dB / MaxE 69`; en `scream_alpha` `q=85` Sello `37.58 KB / 36.70 dB / MaxE 44` queda a `1.48 KB` de WebP `36.10 KB / 36.91 dB / MaxE 53`).
    - **En velocidad pura (sin FFmpeg):** **Sello `submodo 6`** codifica en **`10.5–13.2 ms`** (`q<=85`) y decodifica en **`7.2–8.5 ms`** (`> 115 fps`), ~10×–60× más rápido que AV1/VP9.
    - **Último lugar claro: GIF 256** (`221.73 KB` sin texto; `97.02 KB / 30.78 dB / MaxE 193` en recorte alpha — ~6× más pesado y mucho peor calidad que Sello `q=45`).
- **Siguiente paso tras validar en imágenes:**
  - Añadir *deblocking* entero en `q <= 65`, paleta `1–4 bits`, exponer `encode_image_sticker` en `sello-jni` / Sello Studio, evitar el doble encode lossless en `q=95` cuando no sea necesario y extender el modo lossy propio a secuencias de video con P-frames.

---

## Prioridad #5: Empaquetado multiplataforma / Web

- **Implementado y verificado:** **Sello Studio PWA WebAssembly** (`sello-wasm/` + `public/wasm/sello_wasm.wasm` de **`166 KB`**, C-ABI puro con `Imports: []` y workflow manual `.github/workflows/wasm.yml`).
  - **100% local-first:** corre dentro de un Web Worker en el teléfono o PC del usuario (sin Cloudflare Workers ni subida de fotos).
  - **4 pantallas:** Bienvenida (explicación + resultados reales *El Grito* `512×512`), Estudio de **imagen fija con texto** (HTML5 Canvas + recorte circular + `DCT 8×8 v3` / lossless + comparación directa original vs decodificado + PSNR consciente de alpha), Biblioteca local (`IndexedDB` + inspector CRC32) y **SDK web** (snippets listos para JS puro / React / inspección + descarga directa de `sello_wasm.wasm`).
  - **PWA offline:** `vite-plugin-pwa`, manifiesto standalone, iconos `any` + `maskable` + `apple-touch-icon.png` y caché offline de `**/*.wasm`.
- **Pendiente en web:** métricas de uso reales opcionales, soporte de video animado con audio en WASM cuando esté pulido el modo lossy temporal, y paquete npm ligero opcional del SDK renderizador (`@sello/player` o equivalente sin marcas protegidas).
- Entrada/salida PNG y WAV en Rust permisivo para usar el CLI sin requerir FFmpeg en ningún sistema.
- Especificación congelada **Sello v1.0** una vez validado el rendimiento en teléfonos reales de 32 y 64 bits.
