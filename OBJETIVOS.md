# Objetivos y Especificación del Formato **Sello** (`.sllo`)

Documento vivo con las metas técnicas, la arquitectura matemática y los criterios de validación del formato propio de stickers animados **Sello**, desarrollado en **Rust 1.101.0** (edición `2024`).

---

## 1. Visión General

Crear un contenedor y códec binario propio para **stickers animados y clips cortos con audio** que supere a GIF, APNG, WebP animado lossless y contenedores tradicionales de stickers de video en:

- **Fidelidad visual:** compresión **sin pérdida real** (`lossless`, bit a bit) y modo opcional **casi sin pérdida** (`near-lossless`) con error máximo estrictamente acotado por píxel y canal (`|x - x̂| ≤ ε`, sin deriva temporal).
- **Fluidez y duración:** hasta **60 FPS** y hasta **60 segundos** por archivo en esta primera etapa (`3600` fotogramas máx.).
- **Audio integrado:** pista estéreo o mono de 16 bits sincronizada con el video usando nuestra propia compresión entera (lifting Mid/Side + predictor lineal adaptativo + Golomb-Rice).
- **Reproducción instantánea en gama baja:** cabecera fija, keyframes periódicos, índice de salto (*seek table*) y aritmética 100 % entera para compatibilidad determinista entre **32 bits** y **64 bits** (ARM, x86, futuro WASM).
- **Independencia total:** sin WebP, sin VP9/H.264/HEVC dentro del formato ni dependencias con licencias copyleft (solo `clap` y `crc32fast`, ambas `MIT OR Apache-2.0`).

> Además del CLI en Rust (`sello/`), el proyecto incluye la **PWA WebAssembly `Sello Studio`** (`src/` + `sello-wasm/`, `public/wasm/sello_wasm.wasm` de `204.2 KB`, 100 % local en el navegador con `Imports: []`) y la app Android `Sello Studio` (`android/` + `sello-jni/`).

---

## 2. Resoluciones Estándar y Límites v1

| Perfil | Resolución | Uso típico |
| --- | --- | --- |
| `pequeno` | `256 × 256` | Stickers compactos, reacciones rápidas, redes lentas |
| `tipico` | `512 × 512` | Stickers estándar de mensajería |
| `grande` | `1024 × 1024` | Stickers HD / clips de alta nitidez |
| `libre` | `1..=1024 × 1..=1024` | Cualquier proporción dentro del límite v1 |

- **FPS máximo v1:** `60` fps (racional `fps_num / fps_den` para soportar 23.976, 24, 30, 50, 60 fps exactos).
- **Duración máxima v1:** `60` segundos (`3600` fotogramas).
- **Canales:** `RGBA8` (8 bits por canal con transparencia real completa).
- **Audio:** PCM entero de 16 bits con signo (`mono` o `estéreo`), frecuencia típica `16000`, `24000`, `44100` o `48000` Hz.

---

## 3. Arquitectura Matemática (100 % propia en Rust)

Todas las operaciones del núcleo usan **enteros exactos** (cero punto flotante en codificación/decodificación) para evitar diferencias entre CPUs de 32 y 64 bits.

### 3.1. Transformada reversible de color (`YCoCg-R`)
Desacopla luminancia y crominancia con error cero:

- Directa:
  - `Co = R - B` (`-255..=255`)
  - `t  = B + (Co >> 1)`
  - `Cg = G - t` (`-255..=255`)
  - `Y  = t + (Cg >> 1)` (`0..=255`)
- Inversa exacta:
  - `t = Y - (Cg >> 1)`
  - `G = Cg + t`
  - `B = t - (Co >> 1)`
  - `R = B + Co`

El canal **Alpha (`A`)** se codifica como plano independiente. En modo `near-lossless` (o con bandera explícita `--clean-alpha`), los píxeles completamente transparentes (`A == 0`) ponen su RGB en cero para eliminar entropía invisible sin cambiar la apariencia visual.

### 3.2. Modo Paleta Exacta (`≤ 256` colores únicos)
Si un fotograma tiene `256` o menos colores RGBA únicos (típico en stickers ilustrados, UI o texto), el codificador lo indexa sin pérdida a 1 byte por píxel (`palette` + `indices`), aplicando predicción espacial/temporal sobre los índices antes de la entropía.

### 3.3. Predicción temporal (P-frames inteligentes) y estimación de movimiento
- **Detección de FPS nativos:** `clamp_target_fps` impide duplicar un video de menor tasa (p. ej. `30 fps` → `60 fps`), evitando inflar el tamaño con pares repetidos.
- División en bloques de **`8 × 8`** píxeles con **salida temprana** en SAD y semilla de movimiento del bloque vecino.
- **SKIP:** si un bloque es idéntico al anterior (`|Δ| ≤ ε`), se codifica con una sola bandera `SKIP`.
- **CopyMv / DeltaMv (Diamond Search entero `±8 px`):** busca el bloque más similar en el fotograma previo. Los submodos inteligentes **`2` (`YCoCg-R`, `ε = 0`)** y **`3` (`RGBA` directo, `ε > 0`)** empaquetan las etiquetas en **2 bits** + deltas MV y aplican **predicción espacial adaptativa 2D por fila** sobre los residuos temporales (manteniendo compatibilidad de lectura con submodo `1` disperso v1).
- **Omisión de planos vacíos:** si todos los bloques son `Skip`/`CopyMv`, el P-frame no emite planos residuales.
- **Intra fallback:** solo sustituye un P-frame por un keyframe si supera `width * height` bytes y el I-frame ahorra al menos `1 KiB`.

### 3.4. Predicción espacial (`MED` / `Paeth` / `Left` / `Up` / `Avg` / `None`)
Cada fila o plano selecciona el predictor de menor suma de absolutos (SAD), priorizando **MED (Median Edge Detector)** por su precisión en bordes duros y texturas de video.

### 3.5. Cuantización de lazo cerrado (`near-lossless`)
- Con `ε = 0`: modo **lossless estricto** bit a bit.
- Con `ε ∈ [1..=8]`:
  - `q = sign(r) * ((|r| + ε) / (2ε + 1))`
  - `x̂ = clamp(pred + q * (2ε + 1))`
  - Garantía matemática: ningún píxel se desvía más de `ε` respecto al original y **no hay deriva** porque el predictor siempre lee `x̂` reconstruido.

### 3.6. Codificación entrópica híbrida (selección automática por plano)
Cada plano o bloque elige el método más pequeño entre:
1. **`Raw`:** sin comprimir (evita expansión ante ruido puro).
2. **`RLE0 + Golomb-Rice adaptativo`:** ultra veloz en decodificación en gama baja; excelente en residuos temporales escasos.
3. **`LZ-Sello` (cadena hash corta de 4 intentos):** comprime repeticiones 2D, planos y texturas antes de la etapa de entropía; usa `extend_from_within` en copias sin solapamiento.
4. **`rANS` de 32 bits (Range Asymmetric Numeral Systems, normalización a `2^12`):** se acerca a la entropía de Shannon usando **multiplicación entera recíproca precalculada** (sin divisiones ni módulo en el bucle de codificación) y tabla de búsqueda L1 de `4 KiB` al decodificar.

### 3.7. Códec de audio entero propio (lossless y lossy)
1. Lifting **Mid/Side** reversible bit a bit (`S = L - R`, `M = R + (S >> 1)`).
2. Selección por bloque del mejor **predictor lineal entero** (orden `0` raw, `1` delta, `2` pendiente lineal, `3` extrapolación cúbica entera).
3. **Modo lossy opcional** (`FLAG_LOSSY_AUDIO`, etiqueta `0x80 | order` + `q_step`): cuantización entera de lazo cerrado en el dominio del residuo LPC (`audio_quality: 1..=99`, con doble paso en el canal `Side` y sin deriva).
4. Mapeo **ZigZag** + **RLE0 + Golomb-Rice adaptativo** (o bytes separados + LZ/rANS).
5. Chunks independientes para seek y arranque inmediato del sonido junto al fotograma 0.

### 3.8. Modo **`lossy` propio** para imágenes (`submodo 7` actual, `submodos 3..=6` retrocompatibles, 100 % entero)
1. Conversión con `YCoCg-R` existente y modo cromático adaptativo: **`4:4:4`** completo para `quality >= 90` (evita sangrado en bordes y texto) y submuestreo **`4:2:0`** entero para `quality < 90`.
2. **Predicción intra espacial `8×8` / `4×4` (`lossy_intra.rs`):** 6 modos direccionales/planos (`DC`, `Vertical`, `Horizontal`, `DiagDownLeft`, `DiagDownRight`, `Planar`) con codificación relativa **MPM** (*Most Probable Mode*).
3. **Partición adaptativa `8×8` / `4×4` en luminancia (`Y`):** decide por bloque entre `8×8` y cuatro subbloques `4×4` mediante costo RDO entero (`SSD + λ · bits`), manteniendo `8×8` en crominancia (`Co`, `Cg`). Las transformadas `DCT 8×8` y **`DCT 4×4` enteras** comparten la misma escala ortonormal (`step_raw = step × 2048` en `4×4`), sin punto flotante y deterministas en 32/64 bits.
4. **Matrices `YCoCg-R` recalibradas y cuantización trellis / RDO simple:** `LUMA_QUANT_YCOCGR_8X8`, `CHROMA_QUANT_YCOCGR_8X8` (`2×` para compensar el doble rango de `Co`/`Cg`) y `LUMA_QUANT_YCOCGR_4X4`, combinadas con `trellis_optimize_ac` (evalúa caída a 0, reducción en 1 y poda `EOB` de bloque completo cuando `q < 98`).
5. **Modelado de contexto `rANS` en `AC` (`12` contextos):** `4` bandas de frecuencia × `3` estados del coeficiente previo (`AC_V4_NUM_CTX = 12`) con fallback plano en streams diminutos + `extra_bits` comprimido de forma ligera (`compress_extra_bits`).
6. **Filtro *deblocking* entero adaptativo (`q <= 65`):** suaviza escalones pequeños en bordes `8×8` y splits `4×4` de luminancia respetando bordes fuertes reales y fronteras transparentes (`alpha == 0`).
7. **Alpha inteligente** (`0 = opaco`, `1 = 8-bit lossless`, `2 = binario 1-bit` empaquetado + comprimido) y ***edge padding* automático** en `A=0`. Se mantiene decodificación retrocompatible de `submodo 3` (`WHT 8×8`), `submodo 4` (`DCT v1`), `submodo 5` (`DCT v2`) y `submodo 6` (`DCT v3`).

---

## 4. Estructura Binaria del Contenedor `.sllo`

Todos los enteros están en **little-endian**.

1. **Cabecera fija (`48` bytes):**
   - Magic: `b"SELLO\0\x01\0"` (8 bytes)
   - `width` (`u16`), `height` (`u16`), `fps_num` (`u32`), `fps_den` (`u32`)
   - `frame_count` (`u32`), `gop_size` (`u16`), `flags` (`u16`: lossless / near-lossless / lossy / audio / audio-lossy / clean-alpha / bucle)
   - `epsilon` (`u8`), `preset_id` (`u8`), `audio_channels` (`u8`), `audio_reserved` (`u8`)
   - `audio_sample_rate` (`u32`), `audio_total_samples` (`u32`)
   - `index_offset` (`u64`) — puntero directo a la tabla de índice al final
   - `header_crc32` (`u32`) — integridad verificada en microsegundos (se almacena en el bloque extendido o justo tras la cabecera; el bloque fijo validado ocupa 48 bytes exactos)
2. **Flujo de chunks en streaming (`video` I/P y `audio`):**
   - `chunk_type` (`u8`: `1 = Keyframe`, `2 = Delta`, `3 = Audio`)
   - `flags` (`u8`)
   - `timestamp_ms` (`u32`)
   - `payload_len` (`u32`)
   - `payload_crc32` (`u32`)
   - `payload` (`payload_len` bytes)
3. **Tabla de índice (Seek Table):**
   - Lista de entradas `(frame_index, chunk_offset, timestamp_ms, is_keyframe)` para reproducción instantánea, bucle perfecto y saltos sin escanear el archivo.

---

## 5. Comandos CLI Disponibles

- `sello encode` — Codifica un video (vía `ffmpeg` externo solo como lector de entrada), o una escena sintética de prueba, a `.sllo` (lossless o near-lossless con `ε`, GOP configurable, presets `pequeno`/`tipico`/`grande`).
- `sello image` — Crea un sticker de imagen fija (`.sllo`) con el modo **`lossy` propio** (`--quality 1..=100` o `--lossless`), recorte (`--crop X,Y,W,H`), redimensionado proporcional entero, texto estilo sticker con fuente bitmap `5×7` propia (`--text`) y audio comprimido opcional (`--audio`, `--audio-quality`, `--mono`).
- `sello decode` — Decodifica `.sllo` y verifica integridad CRC32; opcionalmente exporta video o imagen única (`.png`/`.jpg`/`.webp`) mediante `ffmpeg` externo y valida fidelidad.
- `sello info` — Inspecciona cabecera, perfil, FPS, audio, índice de keyframes, ratio de compresión y CRC32.
- `sello bench` — Mide tiempo de codificación, tiempo de decodificación, FPS alcanzable, peso final, **PSNR / MAE / MaxError** y compara contra:
  - **WebP animado lossless máxima compresión** (`libwebp -lossless 1 -compression_level 6`)
  - **APNG** (sin pérdida)
  - **GIF** (paleta optimizada)
  - **WebM VP9 lossless** (contenedor de stickers de video)
  - **MP4 H.264 lossless (`-qp 0`)** (si está disponible)

---

## 6. Criterios de Éxito

- **Exactitud:** en modo `lossless`, `MaxError == 0` y coincidencia byte a byte (`SHA/CRC`) entre entrada y salida tanto en video RGBA como en audio PCM16.
- **Near-lossless acotado:** para cualquier `ε > 0`, `MaxError <= ε` en todos los píxeles y canales.
- **Velocidad:** decodificación por fotograma muy por debajo de `16.6 ms` (`60 FPS`) en CPU de escritorio y arquitectura simple entera apta para gama baja de 32 y 64 bits.
- **Comparativa honesta:** resultados reproducibles con tablas de tamaño (bytes y KB), ratio respecto a RAW, velocidad de decode y error real frente a WebP lossless y contenedores de video.

---

## 7. Hoja de Ruta

- **Fase 1 (actual):** Arquitectura modular en Rust 1.101.0, contenedor `.sllo`, matemática entera (YCoCg-R, paleta exacta, MED, Diamond Search, audio LPC Mid/Side), entropía híbrida (Raw / RLE+Rice / LZ-Sello / rANS), CLI (`encode`, `decode`, `info`, `bench`), pruebas unitarias y workflow de GitHub Actions.
- **Fase 2 (cuando llegue el video de prueba):** Benchmark real con el video del usuario en `256×256`, `512×512` y `1024×1024` a 60 FPS; ajuste fino del códec (modelado de contexto rANS, partición adaptativa `16×16`/`8×8`/`4×4`, transformada wavelet entera Haar/5-3 opcional).
- **Fase 3:** Compilación cruzada 32/64 bits (ARMv7, ARM64, x86_64) y módulo WASM/biblioteca embebible para reproducir `.sllo` en móvil y web.
