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

- **Implementado y verificado para stickers de imagen fija + audio (`43/43` tests en Rust `1.101.0`):**
  - `math/lossy_intra.rs` + `math/lossy.rs`: **`DCT 8×8/4×4 v4` (`submodo 7`, nuevo defecto)** manteniendo compatibilidad de lectura con `submodos 0..=6` (`encode_image_sticker_v3` conservado para comparativas A/B):
    - **Predicción intra espacial `8×8`/`4×4`** con 6 modos (`DC`, `Vertical`, `Horizontal`, `DiagDownLeft`, `DiagDownRight`, `Planar`) y codificación relativa **MPM**.
    - **Bloques adaptativos `8×8` / `4×4`** en luminancia (`Y`) decididos por RDO entero (`SSD + λ · bits`), manteniendo `8×8` en crominancia (`Co`, `Cg`), con `DCT 4×4` entera de la misma escala ortonormal que `DCT 8×8`.
    - **Matrices de cuantización recalibradas para `YCoCg-R`** (`LUMA_QUANT_YCOCGR_8X8`, `CHROMA_QUANT_YCOCGR_8X8` con escala `2×`, `LUMA_QUANT_YCOCGR_4X4`).
    - **Cuantización tipo trellis / RDO simple entera** (`trellis_optimize_ac`, evalúa caída a 0, reducción en 1 y poda de bloque `EOB` cuando `q < 98`).
    - **Modelado de contexto `rANS` mejorado en `AC`:** `12` contextos (`4` bandas de frecuencia × `3` estados del coeficiente previo) con fallback plano en streams diminutos.
    - **Filtro *deblocking* entero adaptativo (`q <= 65`)** respetando bordes fuertes y `alpha == 0` (aplicado en uniones `8×8` y splits `4×4` de luminancia).
    - Cero punto flotante en todo el códec (determinista en 32 bits, 64 bits y WASM).
  - `entropy/rans.rs` + `entropy/mod.rs`: `encode_ctx` / `RansCtxDecoder` sin divisiones y `compress_extra_bits` ligero.
  - `codec/encoder.rs` / `decoder.rs`: keyframe **`submodo 7`** por defecto (`FLAG_LOSSY`), `compress_bytes_fast`, `pack_split_flags_1bit` y decodificación retrocompatible de `submodos 0..=6`.
- **Benchmarks reales `512×512` (`Sello --release` en memoria vs `ffmpeg 4.4.2`, *nota: los tiempos de `ffmpeg` incluyen arranque de proceso/I/O ~85–100 ms por decode, no comparables directamente con decode en memoria puro*):**
  - **`cat_512` (foto real con pelaje):**
    - *Lossless (`MaxE=0`):* `WebP l6` `231.63 KB` (`6293.7 ms` enc) · **Sello `280.78 KB` (`153.06 ms` enc / `27.02 ms` dec)** · `PNG l9` `488.38 KB` (`263.4 ms`).
    - *Salto `v3` (`submodo 6`) → **`v4` (`submodo 7`)**:* `q=95` `77.28 KB / 45.63 dB` → **`58.31 KB / 44.12 dB`** · `q=85` `30.57 KB / 39.71 dB` → **`35.54 KB / 41.80 dB`** (`87.13 ms` enc / `11.41 ms` dec; empata a `VP9 crf=32`: `34.34 KB / 41.65 dB`) · `q=65` **`19.09 KB / 38.01 dB`** (`MaxE 43`; `+1.16 dB` vs `JPEG q=8` `19.44 KB / 36.85 dB`) · `q=45` `13.00 KB / 35.28 dB` → **`11.76 KB / 35.57 dB`** (`MaxE 53`, `-20.8%` vs `JPEG q=12`, cerca de `WebP q=45` `10.83 KB / 35.46 dB`) · `q=30` `9.74 KB` → **`7.11 KB / 33.44 dB`** (`-27.0%`) · `q=10` **`2.65 KB / 29.76 dB`**.
    - *Competencia:* `AV1 crf=34` `8.26 KB / 35.73 dB` · `GIF 256` `161.35 KB / 41.55 dB` (`4.5×` más pesado que `v4 q=85`).
  - **`coffee_512` (foto real suave):**
    - *Lossless:* `WebP l6` `198.76 KB` (`6316.8 ms`) · **Sello `234.89 KB` (`140.79 ms` / `21.63 ms`)** · `PNG l9` `434.47 KB`.
    - *Salto `v3` → **`v4`**:* `q=95` `57.26 KB` → **`32.61 KB / 45.94 dB`** (`-43.0%`) · `q=85` `21.68 KB / 42.94 dB` → **`18.24 KB / 43.70 dB`** (`-15.9%`, `+0.76 dB`, `70.10 ms` / `10.48 ms`) · `q=65` `11.71 KB / 40.28 dB` → **`9.97 KB / 41.05 dB`** (`+2.04 dB` vs `JPEG q=12` `10.89 KB / 39.01 dB`) · `q=45` **`7.12 KB / 39.11 dB`** (empata `WebP q=65` `7.02 KB / 39.37 dB`, `-34.6%` vs `JPEG q=12`) · `q=30` **`5.20 KB / 37.20 dB`** (`-44.4%` vs `JPEG q=18` `9.36 KB / 37.42 dB`).
  - **`graphic_512` (formas planas, gradientes y bordes nítidos):**
    - *Lossless:* **`WebP l6` `7.48 KB`** (`2048.1 ms`) · `Sello` `30.27 KB` (`104.31 ms` / `12.25 ms`) · `PNG l9` `51.37 KB`.
    - *Salto `v3` → **`v4`**:* `q=85` `19.02 KB / 36.42 dB` → **`14.45 KB / 37.30 dB`** (`-24.0%`, `+0.88 dB`, `47.94 ms` / `10.54 ms`) · `q=65` **`9.47 KB / 35.98 dB`** (`-41.2%` vs `JPEG q=12` `16.10 KB / 35.96 dB`) · `q=45` `8.76 KB / 32.77 dB` → **`7.75 KB / 34.93 dB`** (`+2.16 dB` vs `v3`, `-41.7%` y `+0.71 dB` vs `JPEG q=18`, `+0.89 dB` vs `WebP q=45` `6.99 KB / 34.04 dB`) · `q=30` **`6.22 KB / 33.61 dB`**.
    - *Competencia:* **`AV1 crf=24` `3.67 KB / 37.20 dB`** (`676.0 ms`) · `GIF 256` `75.63 KB / 39.23 dB`.
  - **`cat_alpha_512` (recorte circular transparente):**
    - *Lossless:* `WebP l6` `181.52 KB` (`4018.7 ms`) · `Sello` `227.98 KB` (`135.17 ms` / `20.13 ms`) · `PNG l9` `494.83 KB`.
    - *Lossy:* `Sello v4 q=85` **`39.57 KB / 40.88 dB`** (`119.54 ms` / `12.11 ms`) · `q=65` **`22.67 KB / 36.91 dB`** · `q=45` **`14.81 KB / 34.41 dB`** (`MaxE 54`, **`8.8×` más ligero que `GIF 256` `129.84 KB`**; `WebP q=45`: `11.93 KB / 34.41 dB`, penalización de `~3 KB` en Sello por alpha binario 1-bit sin transformada espacial).
  - **Ranking `lossy 512×512` (primera batería):** **1º AV1** (máxima compresión, encode más lento `300–676 ms`) · **2º WebP / VP9** (según imagen) · **3º–4º Sello `submodo 7`** (supera claramente a **JPEG** en `-20%` a `-44%` a PSNR similar; decode **`10.5–13.6 ms`**, encode `40–120 ms` para `q<=85`) · **Último lugar claro: GIF 256** (`4.5×–8.8×` más pesado en fotos/alpha) y **PNG l9** para fotos.
- **Segunda batería: 4 fotos reales ultra detalladas (`512×512` PNG Lanczos desde originales Wikimedia `2.4K–5.4K`, `Sello v4` vs `v3` en Rust `--release` vs `ffmpeg 4.4.2`):**
  - **`portrait_512` (retrato cercano con pecas y cabello, `670.7 KB` PNG, CC BY 2.0):**
    - *Lossless:* `WebP l6` `261.04 KB` (`347 ms`) · **Sello `286.02 KB`** (`151 ms` enc / `20.5 ms` dec) · `PNG l9` `670.75 KB`.
    - *Lossy:* **`Sello v4 q=45` `9.95 KB / 34.76 dB`** (`MaxE 52`, `72 ms` / `12.4 ms`) **vence a `WebP q=45` (`12.06 KB / 34.87 dB`, `-17.5%`) y a `JPEG q=12` (`11.04 KB / 34.26 dB`)** · **`q=65` `18.06 KB / 36.80 dB`** (`MaxE 35`, **`+0.84 dB` sobre `WebP q=65` `17.11 KB / 35.96 dB`**, `+1.22 dB` sobre `JPEG q=8`) · **`q=75` `29.26 KB / 38.73 dB`** (**`-14.7%` vs `WebP q=85` `34.30 KB / 38.63 dB`**, `+0.54 dB` vs `JPEG q=4`) · `AV1 crf=34`: `7.49 KB / 34.88 dB` · `GIF 256`: `185.52 KB / 39.44 dB` (`4.5×` más pesado que `v4 q=85` `40.88 KB / 40.24 dB`).
  - **`moss_512` (macro de gotas de agua en musgo, `588.0 KB` PNG, Dominio público):**
    - *Lossless:* `WebP l6` `241.95 KB` (`411 ms`) · **Sello `294.20 KB`** (`149 ms` / `20.6 ms`) · `PNG l9` `587.97 KB`.
    - *Lossy:* **`Sello v4 q=45` `17.02 KB / 33.45 dB`** (`MaxE 80`, `70 ms` / `12.9 ms`; `+1.10 dB` vs `JPEG q=12` `15.42 KB / 32.35 dB`, cerca de `WebP q=45` `15.55 KB / 33.75 dB`) · `q=65` `24.91 KB / 35.42 dB` (`+1.41 dB` vs `v3 q=65`) · `q=75` `33.68 KB / 36.95 dB` (empata `JPEG q=4` `34.10 KB / 36.93 dB`, cerca de `WebP q=85` `34.19 KB / 37.79 dB`) · `AV1 crf=34`: `12.56 KB / 33.92 dB` · `GIF 256`: `172.93 KB / 37.13 dB` (`5.1×` más pesado que `v4 q=75`).
  - **`macaw_512` (guacamaya escarlata — plumas ultra saturadas, `784.6 KB` PNG, CC BY-SA 4.0):**
    - *Lossless:* `WebP l6` `368.64 KB` (`431 ms`) · **Sello `429.41 KB`** (`159 ms` / `27.2 ms`) · `PNG l9` `784.62 KB`.
    - *Lossy:* **`Sello v4 q=45` `41.89 KB / 29.65 dB`** (`MaxE 93`, `112 ms` / `14.6 ms`; `+1.77 dB` vs `v3 q=45`, menor tamaño que `JPEG q=8` `48.40 KB / 30.05 dB` y detrás de `WebP q=45` `43.60 KB / 30.24 dB` y `AV1 crf=34` `36.15 KB / 30.59 dB`) · `q=75` `78.94 KB / 33.53 dB` (`MaxE 84`, empata `JPEG q=4` `77.73 KB / 33.36 dB`) · `q=95` (`4:4:4`): `177.61 KB / 40.96 dB` (`391.5 ms` enc) · `GIF 256`: `239.75 KB / 35.18 dB` (`2.4×` más pesado que `v4 q=85` `99.73 KB / 35.01 dB`).
  - **`city_512` (*Times Square* — neón, carteles y texto diminuto, `662.5 KB` PNG, CC BY-SA 4.0):**
    - *Lossless:* `WebP l6` `336.64 KB` (`420 ms`) · **Sello `412.49 KB`** (`138 ms` / `26.2 ms`) · `PNG l9` `662.50 KB`.
    - *Lossy (punto más débil actual):* **`Sello v4 q=45` `39.74 KB / 28.86 dB`** (`103 ms` / `14.1 ms`; `+2.17 dB` vs `v3 q=45`, `+1.11 dB` vs `JPEG q=12`, pero `-0.96 dB` bajo `WebP q=45` `39.47 KB / 29.82 dB`) · `q=65` `56.07 KB / 30.66 dB` (`+2.48 dB` vs `v3 q=65`, atrás de `WebP q=65` `48.34 KB / 31.19 dB` y `AV1 crf=34` `35.31 KB / 30.64 dB`) · `q=75` `70.15 KB / 31.95 dB` (`2.7×` más ligero que `GIF 256` `187.66 KB / 31.95 dB`).
  - **Balance global de las 4 fotos reales:** **1º AV1** (encode `312–605 ms`) · **2º WebP** (y VP9 en calidad media-alta) · **3º Sello `v4`** (**vence a `WebP` en `portrait_512`**, vence a `JPEG` en casi todo, aplasta a `GIF` `2.4×–5.1×`, decode puro Rust `11.5–16.6 ms`).
- **Qué debemos mejorar ahora (priorizado según las mediciones reales):**
  1. **Partición y predicción intra en crominancia (`Co`/`Cg`) + cuantización `4:2:0` adaptativa:** hoy solo `Y` divide en `4×4`; `macaw_512` (plumas saturadas) y `city_512` (neón) sufren en `Co`/`Cg` fijo de `8×8`.
  2. **Bloques grandes `16×16` + predicción intra `16×16`:** mejoraría zonas suaves (`portrait_512`, `coffee_512`) y acercaría el RD a `VP9`/`AV1`.
  3. **Modelado `AC` más fino para alta frecuencia (`city_512`, `macaw_512`):** contextos `rANS` dependientes de vecinos/banda y agrupación de coeficientes / `sign-coding` para recortar los `0.5–1.5 dB` que hoy saca `WebP` en escenas muy densas.
  4. **Filtro *deblocking* / *deringing* entero extendido (`q <= 75` y crominancia):** hoy solo actúa en `q <= 65` y sobre todo en luma; ayudaría en letreros y bordes neón (`city_512`).
  5. **Compresión espacial del alfa binario `1-bit`:** bajar el coste de `~3 KB` a `~1 KB` en recortes (`cat_alpha_512`).
  6. **Paleta `1–4 bits` con deltas para gráficos planos lossless:** cerrar la brecha en `graphic_512` (`30.27 KB` vs `7.48 KB` en `WebP l6`).
  7. **Ajustar salto de `q=95` (`4:4:4` vs `4:2:0`):** evitar que el tamaño se dispare al doble entre `q=85` y `q=95` en fotos densas (`macaw_512`: `99.7 → 177.6 KB`, `city_512`: `87.3 → 161.9 KB`); activar `4:4:4` solo en `q>=97` o de forma explícita.
  8. **Velocidad de encode `v4`:** usar descarte rápido por `SAD` (top-2 modos) y evitar el doble encode lossless en `q>=88` para bajar el encode de `70–160 ms` (y `325–392 ms` en `q=95`).
  9. **Integración Android y video:** exponer `encode_image_sticker` (`submodo 7`) en `sello-jni` / `Sello Studio`, corregir la regresión de lossless temporal (`submodo 2` / `CHAIN_DEPTH=4`) y llevar intra `8×8/4×4` + deblocking a video con P-frames.

---

## Prioridad #5: Empaquetado multiplataforma / Web

- **Implementado y verificado:** **Sello Studio PWA WebAssembly** (`sello-wasm/` + `public/wasm/sello_wasm.wasm` de **`204.2 KB` / `209097` bytes**, C-ABI puro con `Imports: []`, **`submodo 7` activo**, `VERSION = "Sello Core 0.3.0 (WASM · Intra 8×8/4×4 / submodo 7)"` y workflow manual `.github/workflows/wasm.yml`).
  - **100% local-first:** corre dentro de un Web Worker en el teléfono o PC del usuario (sin Cloudflare Workers ni subida de fotos).
  - **4 pantallas:** Bienvenida, Estudio de **imagen fija con texto** (HTML5 Canvas + recorte circular + `DCT 8×8/4×4 v4` / lossless + comparación directa original vs decodificado + PSNR consciente de alpha), Biblioteca local (`IndexedDB` + inspector CRC32) y **SDK web** (snippets listos para JS puro / React / inspección + descarga directa de `sello_wasm.wasm`).
  - **PWA offline:** `vite-plugin-pwa`, manifiesto standalone, iconos `any` + `maskable` + `apple-touch-icon.png` y caché offline de `**/*.wasm`.
- **Pendiente en web:** métricas de uso reales opcionales, soporte de video animado con audio en WASM cuando esté pulido el modo lossy temporal, y paquete npm ligero opcional del SDK renderizador (`@sello/player` o equivalente sin marcas protegidas).
- Entrada/salida PNG y WAV en Rust permisivo para usar el CLI sin requerir FFmpeg en ningún sistema.
- Especificación congelada **Sello v1.0** una vez validado el rendimiento en teléfonos reales de 32 y 64 bits.
