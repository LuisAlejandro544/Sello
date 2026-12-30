# AI Context — Proyecto **Sello** (`.sllo`)

Resumen técnico denso para que cualquier asistente de IA entienda el estado exacto del repositorio sin leer archivos innecesarios.

---

## 1. Propósito del proyecto
- **Qué es:** formato binario propio de stickers animados con audio (**Sello**, extensión **`.sllo`**, magic `SELLO\0\x01\0`), escrito en **Rust 1.101.0** (edición `2024`).
- **Objetivo:** superar a GIF, APNG, WebP lossless y contenedores de video tradicionales manteniendo toda la matemática propia en enteros exactos (compatible con **32 y 64 bits**).
- **Límites v1:** hasta `1024×1024` (presets `pequeno = 256×256`, `tipico = 512×512`, `grande = 1024×1024`), hasta `60 FPS`, duración máxima `60 s` (`3600` frames), `RGBA8` + audio `PCM16` mono/estéreo.
- **Prioridad actual (ver `ROADMAP.md`):** construir una **app Android `.APK`** (Kotlin + librería nativa Rust `.so` para `arm64-v8a` y `armeabi-v7a`, distribución directa/Uptodown) para probar `.sllo` con imagen real, transparencia, audio y controles gráficos.

## 2. Perfil y restricciones del usuario
- **No tiene PC**, trabaja únicamente desde un **teléfono Android** (con Termux y GitHub en navegador/app).
- **No quiere instalar Rust en Termux:** por eso `.github/workflows/rust.yml` compila y publica binarios ligeros (~1–2 MB con `strip = true`) en **https://github.com/LuisAlejandro544/Sello/releases**.
- **GitHub Actions debe dispararse solo manualmente (`workflow_dispatch`)**.
- **Web intacta:** la app web (`src/App.tsx`) es únicamente un **Hello World**. No modificarla salvo petición explícita.
- **Sin dependencias restrictivas/copyleft:** evitar GPL/AGPL (no incrustar `ffmpeg` con `x264`/`x265` dentro del formato ni del APK).
- **Sin WebP ni códecs externos dentro del núcleo `.sllo`:** `ffmpeg` solo se llama externamente en el CLI para leer videos de prueba, exportar vistas previas y ejecutar comparativas en `bench`.
- **Nombres libres de marcas registradas** en archivos y código.
- **Comentarios en español** explicando la lógica en los archivos de código.

## 3. Estado verificado actual
- **Compilación y tests:** `cargo check --all-targets` limpio (**0 errores, 0 advertencias**) y **18/18 pruebas unitarias** pasando en Rust `1.101.0`.
- **Módulos implementados en `sello/src/`:**
  - `math/`: `YCoCg-R` reversible, `clean_alpha`, predictores adaptativos (`None`/`Left`/`Up`/`Avg`/`Paeth`/`MED`), cuantización de lazo cerrado (`ε ∈ 0..=8`), bloques temporales `8×8` (`SKIP` + Diamond Search `±8 px`), audio `Mid/Side` exacto + predictor lineal entero `0..=3`.
  - `entropy/`: `BitWriter`/`BitReader`, `RLE0 + Golomb-Rice` con escape, `LZ-Sello` (64 KiB), `rANS` 32-bit (`M = 4096`) y selector automático por plano.
  - `container/`: cabecera fija `48 bytes` + CRC32, chunks (`Keyframe=1`, `Delta=2`, `Audio=3`) + CRC32, índice `IDX1` + CRC32.
  - `codec/`: `StreamEncoder<W: Write + Seek>` (1 frame en RAM), `encode_sticker`, `decode_sticker`, `decode_sticker_streaming` (1 frame en RAM), `inspect_sticker`, métricas `MAE`/`MaxError`/`PSNR`.
  - CLI (`cli.rs`, `menu.rs`, `doctor.rs`, `progress.rs`, `viewer.rs`): `encode`, `decode`, `info`, `view`, `bench`, `doctor`, `menu` (por defecto al correr `sello`).
- **Release CI (`.github/workflows/rust.yml`):** usa `dtolnay/rust-toolchain@1.101.0`, `nttld/setup-ndk@v1` (`ndk-version: r27c`, `local-cache: true`) y `gh release create/upload` para `sello-android-arm64`, `sello-android-armv7`, `sello-linux-x86_64`, `setup_termux.sh`, `GUIA_TERMUX.md` y `SHA256SUMS.txt`.
- **Confirmado en teléfono real (Termux):** el binario descargado desde GitHub Releases corrió **sin instalar Rust** y convirtió un video real (`512×512`, `30 fps`, `210 frames`, audio `24000 Hz`).

## 4. Benchmarks ya medidos (v0.1, escenas sintéticas)
- **Gráfico `256×256`, 30 frames @ 60 fps (+ audio estéreo en Sello):**
  - Sello Lossless (`ε=0`): **72.1 KB** (107.12x) · decode **31.5 ms** · MaxErr=0
  - Sello Near-Lossless (`ε=1`): **60.7 KB** (127.35x) · PSNR 58.48 dB
  - WebP Lossless (lvl 6 máx): **15.3 KB** (encode 10.7 s, sin audio)
  - WebM VP9 Lossless: **132.7 KB** · APNG: **24.6 KB** · GIF: **28.5 KB** · H.264 RGB qp=0: **16.7 KB**
- **Tipo video `512×512`, 20 frames @ 60 fps (+ audio estéreo en Sello):**
  - Sello Lossless (`ε=0`): **1585.2 KB** (12.94x) · encode **4.6 s** · decode **180.3 ms** · MaxErr=0
  - Sello Near-Lossless (`ε=1`): **1253.2 KB** (16.37x) · PSNR 51.16 dB
  - WebP Lossless (lvl 6 máx): **567.9 KB** (encode **206.1 s**, 44× más lento, sin audio)
  - APNG: **11888.0 KB** · GIF: **2460.0 KB** · H.264 RGB qp=0: **3085.2 KB** · WebM VP9 Lossless: **398.5 KB**

## 5. Problema conocido actual (confirmado con captura de Termux)
- **`sello/src/viewer.rs`:** en pantalla vertical de Termux, si `COLUMNS`/`LINES` no están exportados en el entorno, cae al fallback `56×28`. Cuando la pantalla real es más estrecha, las filas ANSI `▀` y la barra de estado sufren *line wrap*, la imagen se parte/duplica y quedan restos de texto (`"lo"`, `"Hz"`) al volver a `\x1b[H`. Solución pendiente: `ioctl(TIOCGWINSZ)` + pantalla alternativa (`\x1b[?1049h`) + truncado de HUD al ancho real (o priorizar la **app `.APK`** según `ROADMAP.md`).
- **Compresión v0.1 en gráficos:** los P-frames usan 4 planos RGBA `i16` incluso cuando el I-frame usó paleta; falta delta sobre paleta + empaquetado 1–4 bits + contexto orden 1 en `rANS`.
