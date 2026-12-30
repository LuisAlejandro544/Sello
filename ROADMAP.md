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

## Prioridad #3: Mejoras matemáticas de compresión (Fase 2 del códec)

Basadas en las mediciones reales ya obtenidas (donde v0.1 ya superó a APNG, GIF y H.264 RGB lossless en video, y a VP9 lossless en gráficos):
- **Deltas sobre paleta e indexado de 1–4 bits** (cuando un fotograma tiene `<= 16` o `<= 4` colores únicos) para superar a WebP lossless también en stickers gráficos.
- **Modelado de contexto de orden 1** en `rANS` y tablas adaptativas por bloque.
- **Predicción espacial sobre residuos temporales** en P-frames (`cur - pred`).
- **Partición adaptativa de bloques** (`16×16` / `8×8` / `4×4`) y búsqueda de movimiento refinada.
- **Transformada wavelet entera opcional** (Haar / 5-3 reversible) para evaluar mejora en video fotográfico.
- **Benchmarks completos** con videos reales en `256×256`, `512×512` y `1024×1024` a 30 y 60 FPS (con y sin audio) dentro del `.APK` y en GitHub Actions.

---

## Prioridad #4: Empaquetado multiplataforma / Web

- Compilar el núcleo Rust a **WebAssembly (`.wasm`)** para previsualizar `.sllo` en navegador / PWA manteniendo diseño estilo app nativa.
- Entrada/salida PNG y WAV en Rust permisivo para usar el CLI sin requerir FFmpeg en ningún sistema.
- Especificación congelada **Sello v1.0** una vez validado el rendimiento en teléfonos reales de 32 y 64 bits.
