# Sello (`.sllo`)

Formato binario propio de **stickers animados con audio**, diseñado desde cero en **Rust 1.101.0** (edición `2024`) con aritmética 100 % entera, compresión sin pérdida (`lossless`) y casi sin pérdida acotada (`near-lossless`), hasta **60 FPS** y **60 segundos**, pensado para reproducción instantánea en dispositivos de gama baja de **32 y 64 bits**.

> **Estado actual:** El núcleo CLI funciona en Linux y Termux, y ya está añadida la app Android **Sello Studio** (`android/`, Kotlin `2.5.0`, AGP `9.5.3`, Gradle `9.6.0`, Compose BOM `2026.11.01`, `arm64-v8a` y `armeabi-v7a`) con **Arena de Benchmarks real** (WebP lossless `libwebp v1.6.0`, APNG, GIF, H.264 y VP9). Se compila manualmente desde GitHub Actions (**`Sello Android APK (Manual)`**) como **artefacto de prueba** (sin publicarla en Releases).

---

## Características principales

- **Matemática propia en Rust (sin WebP ni códecs externos en el formato):**
  - Transformada reversible `YCoCg-R` + modo paleta exacta (`<= 256` colores RGBA).
  - Predictores espaciales adaptativos (`MED`, `Paeth`, `Left`, `Up`, `Average`, `None`).
  - Bloques temporales `8×8` (`SKIP`, `CopyMv`, `DeltaMv` con Diamond Search `±8 px`, salida temprana, semilla vecina y etiquetas compactas de 2 bits + deltas MV) con **P-frames inteligentes** (`YCoCg-R`/`RGBA` + predicción espacial 2D) y atajo de fotograma idéntico.
  - Detección automática de FPS de origen (`clamp_target_fps` + `ffprobe` / `MediaExtractor`) para no duplicar videos de `30 fps` a `60 fps`.
  - Cuantización de lazo cerrado para `near-lossless` (`|x - x̂| <= ε`, sin deriva).
  - Entropía híbrida automática: `Raw`, `RLE0 + Golomb-Rice`, `LZ-Sello` (64 KiB, cadena hash corta + copia en bloque) y `rANS` de 32 bits (`M = 4096`, sin divisiones mediante recíproco entero).
  - Códec de audio estéreo/mono PCM16 propio: lifting `Mid/Side` exacto + predictor lineal entero (`0..=3`), codificado bajo demanda en streaming.
- **Streaming con doble buffer y RAM mínima:** reutiliza buffers internos (`prev_recon`, `recon_buf`, `pred_buf`, `payload_buf`) sin clonar fotogramas por iteración (`next_event_ref()`).
- **Contenedor verificable:** cabecera fija de 48 bytes (`SELLO\0\x01\0`), chunks independientes e índice temporal `IDX1`, todo protegido con **IEEE CRC32**.
- **Dependencias permisivas:** únicamente `clap` y `crc32fast` (`MIT OR Apache-2.0`). `ffmpeg` solo se usa como proceso externo opcional para leer/exportar videos y ejecutar comparativas.

---

## Inicio rápido en Termux (sin instalar Rust)

1. Publica o descarga los binarios precompilados desde:
   **https://github.com/LuisAlejandro544/Sello/releases**
2. Ejecuta en Termux:
   ```bash
   curl -fSLO https://github.com/LuisAlejandro544/Sello/releases/latest/download/setup_termux.sh && chmod +x setup_termux.sh && ./setup_termux.sh
   ```
3. Abre el menú interactivo:
   ```bash
   sello
   ```

Más detalles en [`GUIA_TERMUX.md`](GUIA_TERMUX.md).

---

## Comandos principales del CLI

```bash
# Menú interactivo (galería Termux, conversión, visor, info, bench, doctor)
sello

# Diagnóstico de arquitectura (32/64 bits), RAM, Termux y FFmpeg
sello doctor

# Codificar video real en streaming (RAM mínima + progreso en vivo)
sello encode -i video.mp4 -o Stickers/salida.sllo --preset tipico --fps 30 --duration 5 --gop 30

# Inspeccionar cabecera, keyframes, audio y CRC32
sello info Stickers/salida.sllo

# Decodificar y exportar vista previa MP4 reproducible con audio
sello decode -i Stickers/salida.sllo -o Stickers/vista.mp4

# Comparar contra WebP lossless, APNG, GIF, WebM VP9 lossless y MP4 H.264 RGB
sello bench -i video.mp4 --preset pequeno --fps 30 --frames 30
```

---

## Compilación y pruebas locales (Rust 1.101.0)

```bash
cargo check --manifest-path sello/Cargo.toml --all-targets
cargo test --manifest-path sello/Cargo.toml
cargo clean --manifest-path sello/Cargo.toml
```

*(El workflow `.github/workflows/rust.yml` se ejecuta **únicamente de forma manual** vía `workflow_dispatch` y publica binarios `arm64`, `armv7` y `x86_64` en GitHub Releases.)*

---

## Documentación relacionada

- [`OBJETIVOS.md`](OBJETIVOS.md) — Especificación técnica y metas matemáticas del formato `.sllo`.
- [`ROADMAP.md`](ROADMAP.md) — Hoja de ruta (prioridad actual: **app `.APK`**).
- [`STRUCTURE.md`](STRUCTURE.md) — Árbol de archivos y función de cada módulo.
- [`GUIA_TERMUX.md`](GUIA_TERMUX.md) — Guía completa de uso y benchmarks en Termux.
- [`README_AI.md`](README_AI.md) — Punto de entrada rápido para asistentes de IA.
- [`AI_CONTEXT.md`](AI_CONTEXT.md) — Contexto técnico y estado real del proyecto.
- [`AGENTS.md`](AGENTS.md) — Reglas obligatorias para agentes que modifiquen el repositorio.

---

## Licencias

Código del crate `sello`: **`MIT OR Apache-2.0`**.
Dependencias: `clap` (`4.6`, `MIT OR Apache-2.0`) y `crc32fast` (`1.5`, `MIT OR Apache-2.0`).

> La plantilla web raíz (`src/`, `index.html`, `package.json`) permanece intencionalmente como un **Hello World**.
