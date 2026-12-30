# AI Context — Proyecto **Sello** (`.sllo`)

Resumen técnico denso para que cualquier asistente de IA entienda el estado exacto del repositorio sin leer archivos innecesarios.

---

## 1. Propósito del proyecto
- **Qué es:** formato binario propio de stickers animados con audio (**Sello**, extensión **`.sllo`**, magic `SELLO\0\x01\0`), escrito en **Rust 1.101.0** (edición `2024`).
- **Objetivo:** superar a GIF, APNG, WebP lossless y contenedores de video tradicionales manteniendo toda la matemática propia en enteros exactos (compatible con **32 y 64 bits**).
- **Límites v1:** hasta `1024×1024` (presets `pequeno = 256×256`, `tipico = 512×512`, `grande = 1024×1024`), hasta `60 FPS`, duración máxima `60 s` (`3600` frames), `RGBA8` + audio `PCM16` mono/estéreo.
- **Prioridad actual (ver `ROADMAP.md`):** mantener la **PWA WebAssembly `Sello Studio`** (`sello-wasm/` + `src/`, 100% local en navegador para stickers de imagen con texto + SDK web descargable) junto con la app Android **Sello Studio** (`android/` + `sello-jni/`, `arm64-v8a` y `armeabi-v7a`, distribución directa/Uptodown).

## 2. Perfil y restricciones del usuario
- **No tiene PC**, trabaja únicamente desde un **teléfono Android** (con Termux y GitHub en navegador/app).
- **No quiere instalar Rust en Termux:** por eso `.github/workflows/rust.yml` compila y publica binarios ligeros (~1–2 MB con `strip = true`) en **https://github.com/LuisAlejandro544/Sello/releases**.
- **GitHub Actions debe dispararse solo manualmente (`workflow_dispatch`)**.
- **PWA web local-first:** la app web (`src/`) ahora es **Sello Studio PWA** (100% cliente con `sello-wasm`, cero Cloudflare Workers ni servidores). No añadir llamadas a backend ni reemplazar WASM por fallbacks falsos en JS.
- **Sin dependencias restrictivas/copyleft:** evitar GPL/AGPL (no incrustar `ffmpeg` con `x264`/`x265` dentro del formato ni del APK).
- **Sin WebP ni códecs externos dentro del núcleo `.sllo`:** `ffmpeg` solo se llama externamente en el CLI para leer videos de prueba, exportar vistas previas y ejecutar comparativas en `bench`.
- **Nombres libres de marcas registradas** en archivos y código.
- **Comentarios en español** explicando la lógica en los archivos de código.

## 3. Estado verificado actual
- **Compilación y tests:** verificado en Rust **`1.101.0`** (`sello`: `cargo check --all-targets` OK, `cargo test` **`39/39` aprobados**; **`sello-wasm`**: `cargo test` **`2/2` aprobados**, compilado en `--release --target wasm32-unknown-unknown` a **`public/wasm/sello_wasm.wasm` de `166 KB`** con **`Imports: []`** y `sello_compare_rgba` consciente de transparencia alfa; `cargo clean` ejecutado en ambos crates sin dejar `target/`). Frontend web verificado con `tsx --test src/lib/stickerMath.test.ts` (**`8/8`**), `tsc --noEmit`, `vite build` y Playwright headless en escritorio (`1440×900`) y móvil (`390×844`, `0` errores de consola, `0` overflow horizontal). Solo queda un warning menor preexistente de imports sin usar (`entropy`, `math`) en `sello/src/main.rs`.
- **Módulos implementados en `sello/src/`:**
  - `math/`: `YCoCg-R` reversible, `clean_alpha`, predictores adaptativos (`None`/`Left`/`Up`/`Avg`/`Paeth`/`MED`), cuantización de lazo cerrado (`ε ∈ 0..=8`), **lossy propio `lossy.rs`** (**`DCT 8×8 v3`, `submodo 6`**: sin doble redondeo + **escala `Co`/`Cg` corregida al doble rango real de `YCoCg-R`** + *dead-zone* suavizada + `4:4:4` si `q>=90` / `4:2:0` si `q<90` + DC 2D MED + AC zigzag `EOB`/`ZRL`/`(run, cat)` con **contexto de 4 bandas** + **alpha binario `1 bit`** + ***edge padding* en bordes transparentes**; conserva lectura de `submodo 3` `WHT`, `submodo 4` `DCT v1` y `submodo 5` `DCT v2`), bloques temporales `8×8` (`SKIP` + Diamond Search `±8 px` con salida temprana, semilla de movimiento vecino y empaquetado compacto 2 bits + delta MV), audio `Mid/Side` exacto + predictor lineal entero `0..=3` + **modo lossy cuantizado en lazo cerrado**.
  - `entropy/`: `BitWriter`/`BitReader`, `RLE0 + Golomb-Rice` con escape, `LZ-Sello` (64 KiB, cadena hash de 4 intentos y `extend_from_within` sin solapamiento), `rANS` 32-bit (`M = 4096`, **multiplicación recíproca entera sin divisiones**, **modo multicontexto `encode_ctx`/`RansCtxDecoder`**), **`compress_extra_bits`** ligero (sin `LZ-Sello` en bits aleatorios) y selector automático por plano.
  - `container/`: cabecera fija `48 bytes` + CRC32 (flags `LOOP`, `HAS_AUDIO`, `NEAR_LOSSLESS`, `CLEAN_ALPHA`, **`FLAG_LOSSY`**, **`FLAG_LOSSY_AUDIO`**), chunks (`Keyframe=1` submodos `0..=6`, `Delta=2`, `Audio=3` lossless/lossy) + CRC32, índice `IDX1` + CRC32.
  - `codec/`: `StreamEncoder<W: Write + Seek>` (doble buffer `prev_recon`/`recon_buf`, `pred_buf`, `chunk_buf`, audio codificado bajo demanda), `encode_sticker`, **`encode_image_sticker`** (`ImageEncodeOptions`, emite `submodo 6` con fallback condicional a lossless solo si `q>=88` o `lossy >= width*height/2`), `decode_sticker`, `decode_sticker_streaming`, `StreamingDecoder` (doble buffer sin `clone` + `next_event_ref()`), P-frames submodos `0..=3` (`YCoCg-R` y `RGBA`), `clamp_target_fps`, `inspect_sticker`, métricas `MAE`/`MaxError`/`PSNR`.
  - `image_edit.rs`: recorte rectangular validado, redimensionado proporcional bilineal entero y fuente bitmap `5×7` propia con contorno para texto de stickers.
  - CLI (`cli.rs`, `menu.rs`, `doctor.rs`, `progress.rs`, `viewer.rs`): `encode`, **`image`** (lossy propio DCT 8×8 v3 + `--crop` + `--text` + `--audio`), `decode` (soporta exportar 1 frame a `.png`/`.jpg`/`.webp`), `info`, `view`, `bench`, `doctor`, `menu` (por defecto al correr `sello`), detección real de FPS vía `ffprobe` (`probe_video_fps`).
- **Release CI (`.github/workflows/rust.yml`):** usa `dtolnay/rust-toolchain@1.101.0`, `nttld/setup-ndk@v1` (`ndk-version: r27c`, `local-cache: true`) y `gh release create/upload` para `sello-android-arm64`, `sello-android-armv7`, `sello-linux-x86_64`, `setup_termux.sh`, `GUIA_TERMUX.md` y `SHA256SUMS.txt`.
- **Confirmado en teléfono real (Termux):** el binario descargado desde GitHub Releases corrió **sin instalar Rust** y convirtió un video real (`512×512`, `30 fps`, `210 frames`, audio `24000 Hz`).

## 4. Benchmarks ya medidos
- **Imagen real meme `"OSTIAS"` (`228×221`, `IMG_ee5eef68...jpg`, medido contra `master.png` generado con `ffmpeg 4.4.2`):**
  - *Lossless (`MaxErr=0`):* WebP Lossless l6 **`33.80 KB`** (`2.15 s` encode) · **Sello Lossless `43.66 KB`** (RGBA, `279 ms` CLI, `5.0 ms` decode interno) · PNG l9 `53.04 KB` (`-17.7%` a favor de Sello).
  - *Sello DCT v3 (`submodo 6`, Rust puro `--release` sin FFmpeg) vs DCT v2 (`submodo 5`):*
    - `q=95` (`4:4:4`): **`12.87 KB` · `50.30 dB` · `MAE 0.42` · `MaxE 7`** (`1.57 ms` dec) *(antes `16.21 KB`, `50.07 dB` → **`-20.6%`, `+0.23 dB`**)*.
    - `q=85` (`4:2:0`): **`6.50 KB` · `46.50 dB` · `MAE 0.70` · `MaxE 13`** (`2.11 ms` enc / `1.45 ms` dec) *(antes `6.75 KB`, `45.74 dB` → **`-3.7%`, `+0.76 dB`**)*.
    - `q=75` (`4:2:0`): **`5.58 KB` · `44.86 dB` · `MAE 0.87` · `MaxE 15`** (`2.15 ms` enc / `1.47 ms` dec) *(antes `5.91 KB`, `44.24 dB` → **`-5.6%`, `+0.62 dB`**)*.
    - `q=65` (`4:2:0`): **`4.79 KB` · `41.13 dB`** *(antes `5.16 KB` → **`-7.2%`**)* · `q=45`: **`3.84 KB` · `38.87 dB`** *(`-8.6%`)* · `q=30`: **`2.91 KB` · `36.17 dB`** *(`-9.3%`)* · `q=10`: **`1.32 KB` · `30.81 dB`** *(`-10.2%`, `+0.17 dB`)*.
  - *Competencia lossy (`228×221`, `ffmpeg 4.4.2`):* AV1 `crf=18` `6.88 KB` (`45.35 dB`) · AV1 `crf=24` `5.84 KB` (`43.87 dB`) · AV1 `crf=32` `4.22 KB` (`40.05 dB`) · JPEG `q=2` `8.84 KB` (`46.30 dB`) · JPEG `q=4` `6.65 KB` (`43.50 dB`) · JPEG `q=6` `5.79 KB` (`42.41 dB`) · JPEG `q=10` `4.18 KB` (`36.76 dB`) · VP9 `crf=32` `14.65 KB` (`49.21 dB`) · VP9 `crf=40` `11.29 KB` (`45.35 dB`) · WebP `q=99` `12.55 KB` (`42.34 dB`) · WebP `q=95` `9.32 KB` (`41.27 dB`) · WebP `q=90` `6.89 KB` (`39.82 dB`) · WebP `q=85` `5.25 KB` (`38.45 dB`) · WebP `q=60` `3.11 KB` (`35.58 dB`) · GIF 256 `31.61 KB` (`36.97 dB`, `MaxErr 67`). *(Nota: la fuente es JPEG `yuvj420p` de `5.0 KB`, lo que favorece naturalmente a transformadas `8×8`.)*
- **Prueba justa HD *El Grito* (`512×512`, Edvard Munch 1893, Dominio Público, Wikimedia `1280px` → `lanczos` PNG; Sello medido en Rust puro `--release` sin FFmpeg, competidores con `ffmpeg 4.4.2`, `-cpu-used 6` en AV1; PSNR sobre RGBA completo salvo `scream_alpha` medido en RGB visible + alpha exacto):**
  - *Sin texto (`master_sin_texto.png` `592 KB` RGB24):*
    - *Lossless (`MaxE=0`):* WebP l6 **`304.25 KB`** (`452.7 ms` enc CLI) · **Sello `329.52 KB`** (`+8.3%`, **`138.55 ms` enc / `18.18 ms` dec puro Rust**) · PNG l9 `591.80 KB`.
    - *Sello `submodo 6` (vs `submodo 5`):* `q=95` **`124.44 KB` (`42.27 dB`, `159.7 ms` enc / `11.6 ms` dec)** *(antes `166.70 KB / 41.98 dB` → **`-25.3%`, `+0.29 dB`**)* · `q=85` **`44.98 KB` (`36.03 dB`, `MaxE 44`, `12.78 ms` enc / `8.13 ms` dec)** *(antes `51.80 KB / 35.41 dB` → **`-13.2%`, `+0.62 dB`**)* · `q=75` **`31.32 KB` (`34.82 dB`, `11.83 ms` enc / `7.39 ms` dec)** · `q=65` **`23.37 KB` (`33.95 dB`)** · `q=45` **`15.93 KB` (`32.97 dB`, `MaxE 59`, `10.51 ms` enc / `7.70 ms` dec)** · `q=30` **`10.93 KB` (`31.98 dB`)** · `q=10` **`3.24 KB` (`29.13 dB`)**.
    - *Competencia:* **AV1** `crf=24` **`20.27 KB` (`35.11 dB`, `755.7 ms` enc)** / `crf=32` **`9.63 KB` (`33.27 dB`, `599.6 ms` enc)** · **JPEG** `q=2` `98.30 KB` (`40.68 dB`, `MaxE 17`) / `q=4` `51.36 KB` (`37.15 dB`) / `q=6` `35.60 KB` (`35.58 dB`) / `q=10` `22.61 KB` (`33.86 dB`) / `q=15` `16.42 KB` (`32.64 dB`, `MaxE 69`) · **WebP** `q=95` `100.53 KB` (`39.75 dB`) / `q=85` `47.64 KB` (`36.51 dB`) / `q=75` `27.51 KB` (`34.48 dB`) / `q=60` `20.71 KB` (`33.69 dB`) / `q=45` `15.94 KB` (`33.03 dB`, `MaxE 67`) · **VP9** `crf=24` `97.44 KB` (`39.87 dB`, `889.1 ms`) / `crf=40` `34.03 KB` (`35.98 dB`, `934.7 ms`) · **GIF 256** **`221.73 KB` (`38.67 dB`, `MaxE 44`)**.
  - *Con `"OSTIAS"` (`master_con_texto.png` `619 KB` RGBA):*
    - *Lossless (`MaxE=0`):* WebP l6 **`296.75 KB`** · **Sello `337.82 KB`** (`132.74 ms` enc / `17.54 ms` dec puro Rust) · PNG l9 `619.03 KB`.
    - *Sello `submodo 6`:* `q=95` **`129.42 KB` (`42.35 dB`, `10.36 ms` dec)** *(antes `169.14 KB / 42.00 dB` → **`-23.5%`, `+0.35 dB`**)* · `q=85` **`50.50 KB` (`35.99 dB`, `MaxE 44`, `13.15 ms` enc / `8.24 ms` dec)** · `q=75` **`36.32 KB` (`34.66 dB`)** · `q=65` **`28.04 KB` (`33.65 dB`)** · `q=45` **`19.66 KB` (`32.51 dB`, `MaxE 70`)** · `q=30` **`14.07 KB` (`31.37 dB`)** · `q=10` **`5.12 KB` (`28.27 dB`)**.
    - *Competencia:* AV1 `crf=24` `22.25 KB` (`35.23 dB`) / `crf=32` `11.46 KB` (`33.34 dB`) · JPEG `q=4` `55.92 KB` (`37.15 dB`) / `q=6` `39.89 KB` (`35.52 dB`) / `q=15` `19.36 KB` (`32.24 dB`, `MaxE 76`) · WebP `q=95` `103.69 KB` (`39.88 dB`) / `q=85` `51.88 KB` (`36.71 dB`, `MaxE 50`) / `q=45` `18.00 KB` (`33.02 dB`) · VP9 `crf=40` `36.59 KB` (`36.08 dB`) · **GIF 256** **`210.85 KB` (`38.60 dB`, `MaxE 51`)**.
  - *Recorte circular transparente con ruido oculto en `A=0` (`master_alpha.png` `512×512`):*
    - *Lossless (`MaxE=0`, sin `clean_alpha`):* WebP l6 **`185.47 KB`** · Sello `369.10 KB` (`121.98 ms` enc) · PNG l9 `677.58 KB`.
    - *Lossy (alpha binario `1 bit` + edge padding automático):* **Sello `q=85` `37.58 KB` (`36.70 dB`, `MaxE 44`, `41.01 ms` enc / `8.45 ms` dec)** vs WebP `q=85` **`36.10 KB` (`36.91 dB`, `MaxE 53`)** · **Sello `q=45` `16.59 KB` (`33.33 dB`, `MaxE 70`)** vs WebP `q=45` **`15.21 KB` (`33.36 dB`, `MaxE 74`)** · **GIF 256 `97.02 KB` (`30.78 dB`, `MaxE 193`)**.
- **Gráfico sintético `256×256`, 30 frames @ 60 fps (+ audio estéreo en Sello):**
  - Sello Lossless (`ε=0`): **72.1 KB** (107.12x) · decode **31.5 ms** · MaxErr=0
  - Sello Near-Lossless (`ε=1`): **60.7 KB** (127.35x) · PSNR 58.48 dB
  - WebP Lossless (lvl 6 máx): **15.3 KB** (encode 10.7 s, sin audio)
  - WebM VP9 Lossless: **132.7 KB** · APNG: **24.6 KB** · GIF: **28.5 KB** · H.264 RGB qp=0: **16.7 KB**
- **Tipo video sintético `512×512`, 20 frames @ 60 fps (+ audio estéreo en Sello):**
  - Sello Lossless (`ε=0`): **1585.2 KB** (12.94x) · encode **4.6 s** · decode **180.3 ms** · MaxErr=0
  - Sello Near-Lossless (`ε=1`): **1253.2 KB** (16.37x) · PSNR 51.16 dB
  - WebP Lossless (lvl 6 máx): **567.9 KB** (encode **206.1 s**, 44× más lento, sin audio)
  - APNG: **11888.0 KB** · GIF: **2460.0 KB** · H.264 RGB qp=0: **3085.2 KB** · WebM VP9 Lossless: **398.5 KB**

## 5. Problemas conocidos y hallazgos recientes
- **Validado en teléfono real (`TECNO KL5`, `ssstik_io` 14.3 s, `ε=0`):**
  - El tope de FPS (`857f` → `429f` a 30 fps) y GOP (`423 I / 434 P` → `15 I / 414 P`) **funcionaron correctamente**.
  - **Regresión en lossless video:** el archivo subió de `71.41 MB` a **`74.63 MB`** y tardó **`415.9 s`** (~1 s/frame) porque `submodo 2` aplica predicción espacial 2D sobre residuos temporales con ruido y `LZ-Sello` usa `CHAIN_DEPTH = 4` en planos incompresibles. Pendiente de corregir en la rama de video.
- **Audio entrecortado en `PlayerScreen.kt`:** `AudioTrack` (`minBuf * 4`) desacoplado en su propia corrutina con `Channel<ShortArray>`; pendiente confirmación del usuario tras prueba real.
- **`sello/src/viewer.rs`:** en pantalla vertical de Termux, si `COLUMNS`/`LINES` no están exportados en el entorno, cae al fallback `56×28`. Solución pendiente: `ioctl(TIOCGWINSZ)` + pantalla alternativa (`\x1b[?1049h`) + truncado de HUD al ancho real.
- **Compresión pendiente en gráficos, lossy y video:** falta delta sobre paleta e indexado de `1–4 bits`, *deblocking* entero en `q<=65`, optimizar el umbral de `fallback lossless` en `q>=88` (hoy añade ~140 ms al encode en `512×512`), exponer `encode_image_sticker` en `sello-jni` / Android y extender el modo lossy propio a video con P-frames. *(En imágenes `submodo 6` ya integra escala `Co`/`Cg` corregida al doble rango de `YCoCg-R`, `rANS` multicontexto de 4 bandas en AC, alpha binario `1 bit` + *edge padding* automático en `A=0`, `compress_extra_bits` ligero y DCT sin doble redondeo.)*

