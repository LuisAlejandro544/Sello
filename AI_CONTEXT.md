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
- **Compilación y tests:** verificado en Rust **`1.101.0`** (`sello`: `cargo check --all-targets` OK, `cargo test` **`43/43` aprobados** — `37` lib + `6` bin; **`sello-wasm`**: `cargo test` **`2/2` aprobados**, compilado en `--release --target wasm32-unknown-unknown` a **`public/wasm/sello_wasm.wasm` de `204.2 KB` (`209097` bytes)** con **`Imports: []`** y `VERSION = "Sello Core 0.3.0 (WASM · Intra 8×8/4×4 / submodo 7)"`; `cargo clean` ejecutado en ambos crates sin dejar `target/`). Frontend web (`src/`, `index.html`, `package.json`) no se modificó en esta actualización. Solo queda un warning menor preexistente de imports sin usar (`entropy`, `math`) en `sello/src/main.rs:15`.
- **Módulos implementados en `sello/src/`:**
  - `math/`: `YCoCg-R` reversible, `clean_alpha`, predictores adaptativos (`None`/`Left`/`Up`/`Avg`/`Paeth`/`MED`), cuantización de lazo cerrado (`ε ∈ 0..=8`), **lossy propio `lossy.rs` + `lossy_intra.rs`** (**`DCT 8×8/4×4 v4`, `submodo 7` por defecto**: predicción intra espacial `8×8`/`4×4` con 6 modos + MPM, partición adaptativa `8×8`/`4×4` en `Y` por RDO entero, matrices `YCoCg-R` recalibradas, cuantización **trellis / RDO simple**, **`rANS` AC de `12` contextos** — 4 bandas × 3 estados previos — y **filtro *deblocking* entero `q <= 65`**; conserva `submodos 0..=6` para retrocompatibilidad y benchmarks A/B), bloques temporales `8×8` (`SKIP` + Diamond Search `±8 px` con salida temprana, semilla de movimiento vecino y empaquetado compacto 2 bits + delta MV), audio `Mid/Side` exacto + predictor lineal entero `0..=3` + **modo lossy cuantizado en lazo cerrado**.
  - `entropy/`: `BitWriter`/`BitReader`, `RLE0 + Golomb-Rice` con escape, `LZ-Sello` (64 KiB, cadena hash de 4 intentos y `extend_from_within` sin solapamiento), `rANS` 32-bit (`M = 4096`, **multiplicación recíproca entera sin divisiones**, **modo multicontexto `encode_ctx`/`RansCtxDecoder`**), **`compress_extra_bits`** ligero (sin `LZ-Sello` en bits aleatorios) y selector automático por plano.
  - `container/`: cabecera fija `48 bytes` + CRC32 (flags `LOOP`, `HAS_AUDIO`, `NEAR_LOSSLESS`, `CLEAN_ALPHA`, **`FLAG_LOSSY`**, **`FLAG_LOSSY_AUDIO`**), chunks (`Keyframe=1` submodos `0..=7`, `Delta=2`, `Audio=3` lossless/lossy) + CRC32, índice `IDX1` + CRC32.
  - `codec/`: `StreamEncoder<W: Write + Seek>` (doble buffer `prev_recon`/`recon_buf`, `pred_buf`, `chunk_buf`, audio codificado bajo demanda), `encode_sticker`, **`encode_image_sticker`** (emite `submodo 7` por defecto; `encode_image_sticker_v3` conservado para A/B de `submodo 6`; omite `clean_alpha` redundante en modo lossy), `decode_sticker`, `decode_sticker_streaming`, `StreamingDecoder` (doble buffer sin `clone` + `next_event_ref()`), P-frames submodos `0..=3` (`YCoCg-R` y `RGBA`), `clamp_target_fps`, `inspect_sticker`, métricas `MAE`/`MaxError`/`PSNR`.
  - `image_edit.rs`: recorte rectangular validado, redimensionado proporcional bilineal entero y fuente bitmap `5×7` propia con contorno para texto de stickers.
  - CLI (`cli.rs`, `menu.rs`, `doctor.rs`, `progress.rs`, `viewer.rs`): `encode`, **`image`** (lossy propio `DCT 8×8/4×4 v4` + `--crop` + `--text` + `--audio`), `decode` (soporta exportar 1 frame a `.png`/`.jpg`/`.webp`), `info`, `view`, `bench`, `doctor`, `menu` (por defecto al correr `sello`), detección real de FPS vía `ffprobe` (`probe_video_fps`).
- **Release CI (`.github/workflows/rust.yml`):** usa `dtolnay/rust-toolchain@1.101.0`, `nttld/setup-ndk@v1` (`ndk-version: r27c`, `local-cache: true`) y `gh release create/upload` para `sello-android-arm64`, `sello-android-armv7`, `sello-linux-x86_64`, `setup_termux.sh`, `GUIA_TERMUX.md` y `SHA256SUMS.txt`.
- **Confirmado en teléfono real (Termux):** el binario descargado desde GitHub Releases corrió **sin instalar Rust** y convirtió un video real (`512×512`, `30 fps`, `210 frames`, audio `24000 Hz`).

## 4. Benchmarks ya medidos
- **Nueva batería `512×512` (`Sello v3 submodo 6` vs `Sello v4 submodo 7` en Rust `--release` en memoria vs `ffmpeg 4.4.2`):**
  - *Advertencia metodológica:* los tiempos `Enc/Dec` de Sello son Rust puro en memoria; los de competidores vía `ffmpeg` incluyen sobrecarga de proceso CLI y E/O (~`85–100 ms` por decode), por lo que no debe compararse velocidad de decode nativa contra `ffmpeg` como si fuera librería en memoria.
  - **`cat_512` (foto real con pelaje):**
    - *Lossless:* `WebP l6` `231.63 KB` (`6293.7 ms` enc) · **Sello `280.78 KB`** (`153.06 ms` / `27.02 ms`) · `PNG l9` `488.38 KB` (`263.4 ms`).
    - *`v3` → `v4`:* `q=95` `77.28 KB / 45.63 dB` → **`58.31 KB / 44.12 dB`** (`291.52 ms` / `12.87 ms`) · `q=85` `30.57 KB / 39.71 dB` → **`35.54 KB / 41.80 dB`** (`87.13 ms` / `11.41 ms`; `VP9 crf=32`: `34.34 KB / 41.65 dB`) · `q=75` **`27.49 KB / 40.14 dB`** (`77.99 ms` / `11.05 ms`) · `q=65` **`19.09 KB / 38.01 dB`** (`MaxE 43`, `66.83 ms` / `12.28 ms`; `+1.16 dB` vs `JPEG q=8` `19.44 KB / 36.85 dB`) · `q=45` `13.00 KB / 35.28 dB` → **`11.76 KB / 35.57 dB`** (`MaxE 53`, `59.49 ms` / `12.09 ms`; `-20.8%` vs `JPEG q=12`, cerca de `WebP q=45` `10.83 KB / 35.46 dB`) · `q=30` `9.74 KB` → **`7.11 KB / 33.44 dB`** (`-27.0%`) · `q=10` **`2.65 KB / 29.76 dB`**.
    - *Otros:* `AV1 crf=24` `16.12 KB / 38.69 dB` (`478.5 ms`) · `AV1 crf=34` `8.26 KB / 35.73 dB` · `AV1 crf=42` `4.49 KB / 33.47 dB` (`360.4 ms`) · `WebP q=85` `25.27 KB / 39.45 dB` · `WebP q=65` `14.12 KB / 36.68 dB` · `WebP q=30` `7.78 KB / 34.09 dB` · `JPEG q=4` `31.90 KB / 40.18 dB` · `JPEG q=18` `11.87 KB / 33.66 dB` · **`GIF 256` `161.35 KB / 41.55 dB`** (`4.5×` más pesado que `v4 q=85`).
  - **`coffee_512` (foto real suave):**
    - *Lossless:* `WebP l6` `198.76 KB` (`6316.8 ms`) · **Sello `234.89 KB`** (`140.79 ms` / `21.63 ms`) · `PNG l9` `434.47 KB`.
    - *`v3` → `v4`:* `q=95` `57.26 KB` → **`32.61 KB / 45.94 dB`** (`-43.0%`, `266.09 ms` / `12.33 ms`) · `q=85` `21.68 KB / 42.94 dB` → **`18.24 KB / 43.70 dB`** (`-15.9%`, `+0.76 dB`, `70.10 ms` / `10.48 ms`; vence a `JPEG q=4` `19.09 KB / 43.24 dB`) · `q=75` **`13.56 KB / 42.46 dB`** (`-10.8%`, `+1.06 dB`) · `q=65` **`9.97 KB / 41.05 dB`** (`-14.9%`, `+0.77 dB`, `+2.04 dB` vs `JPEG q=12` `10.89 KB / 39.01 dB`) · `q=45` **`7.12 KB / 39.11 dB`** (empata `WebP q=65` `7.02 KB / 39.37 dB`, `-34.6%` vs `JPEG q=12`) · `q=30` **`5.20 KB / 37.20 dB`** (`-44.4%` vs `JPEG q=18` `9.36 KB / 37.42 dB`) · `q=10` **`2.56 KB / 32.39 dB`**.
    - *Otros:* `AV1 crf=24` `6.88 KB / 40.96 dB` (`333.7 ms`) · `AV1 crf=34` `4.17 KB / 38.75 dB` (`300.0 ms`) · `AV1 crf=42` `2.84 KB / 36.65 dB` (`269.2 ms`) · `WebP q=85` `12.53 KB / 41.54 dB` · `WebP q=45` `5.46 KB / 38.25 dB` · `WebP q=30` `4.39 KB / 37.17 dB` · `VP9 crf=32` `15.30 KB / 42.84 dB` · `VP9 crf=42` `8.57 KB / 41.12 dB` · `GIF 256` `134.26 KB / 41.79 dB`.
  - **`graphic_512` (formas planas, gradientes y bordes nítidos):**
    - *Lossless:* **`WebP l6` `7.48 KB`** (`2048.1 ms`) · `Sello` `30.27 KB` (`104.31 ms` / `12.25 ms`) · `PNG l9` `51.37 KB`.
    - *`v3` → `v4`:* `q=95` fallback lossless (`30.27 KB`, `INF`) · `q=85` `19.02 KB / 36.42 dB` → **`14.45 KB / 37.30 dB`** (`-24.0%`, `+0.88 dB`, `47.94 ms` / `10.54 ms`) · `q=75` **`11.40 KB / 36.65 dB`** (`-17.5%`, `+1.55 dB`) · `q=65` **`9.47 KB / 35.98 dB`** (`-18.0%`, `+1.92 dB`, `-41.2%` vs `JPEG q=12` `16.10 KB / 35.96 dB`) · `q=45` **`7.75 KB / 34.93 dB`** (`-11.5%`, `+2.16 dB`, `-41.7%` y `+0.71 dB` vs `JPEG q=18`, `+0.89 dB` vs `WebP q=45` `6.99 KB / 34.04 dB`) · `q=30` **`6.22 KB / 33.61 dB`** (`-11.9%`, `+1.66 dB`) · `q=10` **`3.04 KB / 29.13 dB`**.
    - *Otros:* **`AV1 crf=24` `3.67 KB / 37.20 dB`** (`676.0 ms`) · `AV1 crf=34` `2.95 KB / 36.67 dB` (`650.9 ms`) · `AV1 crf=42` `2.61 KB / 35.84 dB` (`630.4 ms`) · `VP9 crf=32` `12.68 KB / 37.33 dB` · `VP9 crf=42` `8.75 KB / 36.84 dB` · `WebP q=85` `12.03 KB / 36.92 dB` · `WebP q=65` `8.21 KB / 35.63 dB` · `WebP q=30` `5.84 KB / 33.16 dB` · `GIF 256` `75.63 KB / 39.23 dB`.
  - **`cat_alpha_512` (recorte circular transparente):**
    - *Lossless:* `WebP l6` `181.52 KB` (`4018.7 ms`) · `Sello` `227.98 KB` (`135.17 ms` / `20.13 ms`) · `PNG l9` `494.83 KB`.
    - *Lossy:* `v4 q=95` `62.96 KB / 43.38 dB` (`314.20 ms` / `13.63 ms`) · `q=85` `39.57 KB / 40.88 dB` (`119.54 ms` / `12.11 ms`) · `q=65` `22.67 KB / 36.91 dB` (`99.04 ms` / `12.98 ms`) · `q=45` `14.81 KB / 34.41 dB` (`MaxE 54`, `91.73 ms` / `12.60 ms`; vs `WebP q=45` `11.93 KB / 34.41 dB`, `MaxE 51`; **`8.8×` más ligero que `GIF 256` `129.84 KB / 36.07 dB`**) · `q=30` `9.73 KB / 32.28 dB` · `q=10` `4.77 KB / 28.63 dB`.
  - **Compromiso de velocidad `v3` → `v4`:** la búsqueda intra + partición `8×8/4×4` + trellis RDO sube el encode de `10–13 ms` (`v3`) a `40–120 ms` (`v4`, `q<=85`; sigue siendo mucho más rápido que `AV1` `300–676 ms` y `WebP l6` `2–6.3 s`); el decode se mantiene en **`10.5–13.6 ms`** (~`75–95 fps` vs `10.1–11.5 ms` en `v3`).
- **Segunda batería: 4 fotos reales ultra detalladas (`512×512` PNG Lanczos desde Wikimedia Commons `2.4K–5.4K`, `Sello v4` vs `v3` en Rust `--release` en memoria vs `ffmpeg 4.4.2`):**
  - **`portrait_512` (retrato cercano con pecas y cabello, `670.7 KB` PNG, CC BY 2.0):**
    - *Lossless:* `WebP l6` `261.04 KB` (`347.2 ms`) · **Sello `286.02 KB`** (`150.67 ms` / `20.45 ms`) · `PNG l9` `670.75 KB`.
    - *Lossy:* **`v4 q=45` `9.95 KB / 34.76 dB`** (`MaxE 52`, `72.21 ms` / `12.37 ms`; `-17.5%` vs `WebP q=45` `12.06 KB / 34.87 dB`, `-9.9%` y `+0.50 dB` vs `JPEG q=12` `11.04 KB / 34.26 dB`) · **`v4 q=65` `18.06 KB / 36.80 dB`** (`MaxE 35`; `+0.84 dB` vs `WebP q=65` `17.11 KB / 35.96 dB`, `+1.22 dB` vs `JPEG q=8` `15.48 KB / 35.58 dB`) · **`v4 q=75` `29.26 KB / 38.73 dB`** (`-14.7%` vs `WebP q=85` `34.30 KB / 38.63 dB`, `+0.54 dB` vs `JPEG q=4` `28.98 KB / 38.19 dB`) · `v4 q=85` `40.88 KB / 40.24 dB` (`114.04 ms` / `11.72 ms`) · `AV1 crf=34`: `7.49 KB / 34.88 dB` · `GIF 256`: `185.52 KB / 39.44 dB` (`4.5×` más pesado).
  - **`moss_512` (macro de gotas de agua en musgo, `588.0 KB` PNG, Dominio público):**
    - *Lossless:* `WebP l6` `241.95 KB` (`410.9 ms`) · **Sello `294.20 KB`** (`149.27 ms` / `20.61 ms`) · `PNG l9` `587.97 KB`.
    - *Lossy:* **`v4 q=45` `17.02 KB / 33.45 dB`** (`MaxE 80`, `69.92 ms` / `12.91 ms`; `+1.10 dB` vs `JPEG q=12` `15.42 KB / 32.35 dB`; `WebP q=45`: `15.55 KB / 33.75 dB`) · `v4 q=65` `24.91 KB / 35.42 dB` (`+1.41 dB` vs `v3 q=65` `24.62 KB / 34.01 dB`; `WebP q=65`: `19.92 KB / 34.90 dB`) · `v4 q=75` `33.68 KB / 36.95 dB` (empata `JPEG q=4` `34.10 KB / 36.93 dB`; `WebP q=85`: `34.19 KB / 37.79 dB`) · `AV1 crf=34`: `12.56 KB / 33.92 dB` · `GIF 256`: `172.93 KB / 37.13 dB` (`5.1×` más pesado).
  - **`macaw_512` (guacamaya escarlata — plumas ultra saturadas, `784.6 KB` PNG, CC BY-SA 4.0):**
    - *Lossless:* `WebP l6` `368.64 KB` (`431.1 ms`) · **Sello `429.41 KB`** (`159.19 ms` / `27.24 ms`) · `PNG l9` `784.62 KB`.
    - *Lossy:* **`v4 q=45` `41.89 KB / 29.65 dB`** (`MaxE 93`, `112.03 ms` / `14.57 ms`; `+1.77 dB` vs `v3 q=45`; `WebP q=45`: `43.60 KB / 30.24 dB`; `JPEG q=8`: `48.40 KB / 30.05 dB`; `AV1 crf=34`: `36.15 KB / 30.59 dB`) · `v4 q=65` `60.63 KB / 31.87 dB` (`MaxE 79`, `+2.43 dB` vs `v3`) · `v4 q=75` `78.94 KB / 33.53 dB` (`MaxE 84`, empata `JPEG q=4` `77.73 KB / 33.36 dB`) · `v4 q=85` `99.73 KB / 35.01 dB` (`161.30 ms` / `13.93 ms`) · `v4 q=95` (`4:4:4`): `177.61 KB / 40.96 dB` (`391.53 ms` / `16.64 ms`) · `GIF 256`: `239.75 KB / 35.18 dB` (`2.4×` más pesado).
  - **`city_512` (*Times Square* — neón, carteles y texto diminuto, `662.5 KB` PNG, CC BY-SA 4.0):**
    - *Lossless:* `WebP l6` `336.64 KB` (`420.1 ms`) · **Sello `412.49 KB`** (`138.41 ms` / `26.18 ms`) · `PNG l9` `662.50 KB`.
    - *Lossy:* **`v4 q=45` `39.74 KB / 28.86 dB`** (`MaxE 142`, `103.47 ms` / `14.14 ms`; `+2.17 dB` vs `v3 q=45`, `+1.11 dB` vs `JPEG q=12`, `-0.96 dB` vs `WebP q=45` `39.47 KB / 29.82 dB`) · `v4 q=65` `56.07 KB / 30.66 dB` (`MaxE 119`, `+2.48 dB` vs `v3 q=65`; `WebP q=65`: `48.34 KB / 31.19 dB`; `AV1 crf=34`: `35.31 KB / 30.64 dB`) · `v4 q=75` `70.15 KB / 31.95 dB` (`JPEG q=4`: `73.97 KB / 32.71 dB`; `GIF 256`: `187.66 KB / 31.95 dB`, `2.7×` más pesado) · `v4 q=95` (`4:4:4`): `161.85 KB / 41.44 dB`.
- **Histórico *El Grito* (`512×512`, `submodo 6`) y meme `"OSTIAS"` (`228×221`):**
  - *El Grito* sin texto `submodo 6`: `q=95` `124.44 KB` (`42.27 dB`) · `q=85` `44.98 KB` (`36.03 dB`) · `q=45` `15.93 KB` (`32.97 dB`) · `GIF 256` `221.73 KB`.
  - *OSTIAS* `228×221` `submodo 6`: `q=85` `6.50 KB` (`46.50 dB`) · `q=65` `4.79 KB` (`41.13 dB`) · `GIF 256` `31.61 KB` (`36.97 dB`).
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
- **Mejoras priorizadas tras `submodo 7` y la batería de 4 fotos reales:**
  1. **Partición/intra en crominancia (`Co`/`Cg`) y `4:2:0` adaptativo** (hoy solo `Y` divide en `4×4`; penaliza `macaw_512` y `city_512`).
  2. **Bloques grandes `16×16` + intra `16×16`** (mejor eficiencia en zonas suaves como `portrait_512`/`coffee_512`).
  3. **Modelado `AC` más fino en alta frecuencia** (contextos `rANS` con vecinos / agrupación de coeficientes / `sign-coding` para recortar los `0.5–1.5 dB` frente a `WebP` en `city_512`/`macaw_512`).
  4. **Extender *deblocking* / *deringing* entero a `q <= 75` y crominancia** (reducir ringing en letras/neón de `city_512`).
  5. **Compresión espacial del alpha binario `1-bit`** (`~3 KB` hoy en `cat_alpha_512` vs `~1.1 KB` en `WebP`).
  6. **Paleta e indexado `1–4 bits` con deltas para gráficos lossless** (`30.27 KB` vs `7.48 KB` en `WebP l6` en `graphic_512`).
  7. **Ajustar umbral `4:4:4` (`q=95` hoy duplica tamaño en `macaw_512`/`city_512`; mover a `q>=97` u opcional)** y evitar el doble encode lossless en `q>=88`.
  8. **Acelerar encode `v4`** (descarte rápido por `SAD` a top-2 modos en vez de evaluar todos en RDO).
  9. **Android / video:** exponer `encode_image_sticker` (`submodo 7`) en `sello-jni` / `Sello Studio` y llevar intra `8×8/4×4` + deblocking al modo lossy de video.
