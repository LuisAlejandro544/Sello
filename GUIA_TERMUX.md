# Guía de Uso de **Sello** (`.sllo`) en Termux y Consola

Todo lo necesario para instalar, convertir videos desde tu galería, ver stickers en el visor nativo, hacer benchmarks y compilar en GitHub Actions desde el teléfono (sin PC).

---

## 1. Instalación rápida en Termux (**sin instalar Rust**)

Los binarios listos (~1–2 MB) se publican manualmente en:
**https://github.com/LuisAlejandro544/Sello/releases**

### Paso A: Crear el Release en GitHub (una sola vez desde el teléfono)
1. Abre tu repositorio en GitHub → pestaña **Actions**.
2. Selecciona **Sello Release & CI** → **Run workflow**.
3. Deja la etiqueta (ej. `v0.1.0`) y pulsa **Run workflow**.
4. Al terminar, verás en **Releases** los archivos listos:
   - `sello-android-arm64` (Termux 64 bits)
   - `sello-android-armv7` (Termux 32 bits)
   - `sello-linux-x86_64` (Linux 64 bits)
   - `setup_termux.sh`, `GUIA_TERMUX.md` y `SHA256SUMS.txt`

### Paso B: Instalar en Termux (1 comando, sin Rust)
```bash
curl -fSLO https://github.com/LuisAlejandro544/Sello/releases/latest/download/setup_termux.sh && chmod +x setup_termux.sh && ./setup_termux.sh
```

El script realiza automáticamente:
1. Detecta si tu teléfono es **ARM 64 bits** (`aarch64`) o **32 bits** (`armv7l`).
2. Instala únicamente **curl** y **FFmpeg** (NO instala el pesado compilador de Rust).
3. Pide permiso de almacenamiento (`termux-setup-storage`) para leer tu galería y guardar stickers en `~/storage/shared/Stickers/`.
4. Descarga el binario precompilado desde GitHub Releases, verifica su **SHA256**, lo instala en `$PREFIX/bin/sello` y ejecuta `sello doctor`.

*(Si algún día quieres compilar manualmente desde el código fuente en Termux, puedes usar `./setup_termux.sh --from-source`.)*

---

## 2. Interfaz interactiva (menú para Termux)

Para abrir el menú guiado simplemente escribe:

```bash
sello
```

*(También funciona con `sello menu`.)*

Desde el menú puedes:
1. **Convertir video de galería a `.sllo`:** lista los videos en `DCIM/Camera`, `Movies`, `Download` y `Pictures` (o pega cualquier ruta), te pregunta **resolución** (`256`, `512` o `1024`), **FPS** (`1..=60`), **segundo de inicio**, **duración** (`1..=60 s`), **calidad** (`0 = lossless exacto`, `1..=8 = near-lossless`), **audio** (`s/n`) y **clean-alpha**, codificando en **streaming** (< 10 MB de RAM) con barra de progreso en vivo.
2. **Ver sticker `.sllo` en el visor nativo:** renderiza los fotogramas con colores reales ANSI TrueColor de 24 bits usando medios bloques (`▀`) y tablero oscuro para distinguir transparencia.
3. **Inspeccionar `.sllo` (`info`):** muestra resolución, FPS, keyframes/delta frames, audio, peso, ratio y verificación CRC32.
4. **Benchmark / comparativa:** mide peso, tiempos de *encode/decode*, error máximo, `MAE`, `PSNR` y compara contra **WebP lossless**, **APNG**, **GIF**, **WebM VP9 lossless** y **MP4 H.264 RGB (`qp=0`)**.
5. **Diagnóstico (`doctor`):** revisa arquitectura (32/64 bits), núcleos, RAM libre, almacenamiento Termux y soporte de FFmpeg.
6. **Generar sticker demo:** crea un archivo `.sllo` sintético de 60 fps con audio para probar el visor de inmediato.

---

## 3. Referencia completa de comandos CLI

### Diagnóstico del sistema
```bash
sello doctor
```

### Codificar video real en streaming (baja RAM + progreso en vivo)
```bash
# 30 fps con audio, 5 segundos, resolución 512x512, lossless exacto
sello encode -i mi_video.mp4 -o Stickers/salida_30fps_audio.sllo --preset tipico --fps 30 --duration 5 --gop 30

# 60 fps sin audio, 5 segundos, resolución 256x256, near-lossless mínimo (ε=1)
sello encode -i mi_video.mp4 -o Stickers/salida_60fps_mudo.sllo --preset pequeno --fps 60 --duration 5 --epsilon 1 --no-audio --clean-alpha

# Desde segundo 2, duración 8 segundos, resolución grande 1024x1024
sello encode -i mi_video.mp4 -o Stickers/hd.sllo --preset grande --fps 60 --start 2 --duration 8 --gop 60
```

### Codificar escena sintética (sin video externo)
```bash
sello encode -o Stickers/demo.sllo --preset pequeno --scene grafico --fps 60 --frames 60
```

### Ver un sticker en el visor nativo de terminal
```bash
# Reproducción en bucle ajustada automáticamente a la pantalla de Termux
sello view Stickers/salida_30fps_audio.sllo

# Reproducir una sola vuelta con ancho fijo de 48 columnas
sello view Stickers/salida_30fps_audio.sllo --once --width 48
```
*(Sal con `Ctrl+C` en cualquier momento. Nota: el visor ANSI muestra video y transparencia; el audio permanece intacto dentro del `.sllo`.)*

### Inspeccionar archivo `.sllo`
```bash
sello info Stickers/salida_30fps_audio.sllo
```

### Decodificar y exportar vista previa reproducible (`.mp4` con audio)
```bash
# Solo verificar integridad CRC32 y velocidad de decode
sello decode -i Stickers/salida_30fps_audio.sllo

# Exportar video MP4 (H.264 + AAC) para abrir en la galería del teléfono
sello decode -i Stickers/salida_30fps_audio.sllo -o Stickers/vista_previa.mp4
```

### Ejecutar benchmark / comparativa
```bash
# Con escena sintética (rápido en móvil)
sello bench --preset pequeno --scene grafico --fps 60 --frames 30

# Con video real (recomendado empezar con 20-30 frames en 256x256)
sello bench -i mi_video.mp4 --preset pequeno --fps 30 --frames 30

# Solo medir Sello (sin esperar a WebP lossless lvl 6)
sello bench -i mi_video.mp4 --preset tipico --fps 30 --frames 30 --no-external
```

---

## 4. Cómo hacer benchmarks correctamente (sin agotar el teléfono)

1. **Empieza corto y comparable:** usa `--preset pequeno --frames 20` o `30` (el codificador `libwebp -lossless 1 -compression_level 6` es muy lento en CPU; en `512×512` puede tardar minutos incluso en servidores).
2. **Compara siempre con la misma entrada:** el comando `sello bench` pasa exactamente los mismos fotogramas `RGBA` a Sello (`ε=0`, `ε=0 + clean-alpha`, `ε=1`), WebP lossless máximo, APNG, GIF, WebM VP9 lossless y MP4 H.264 RGB (`qp=0`).
3. **Qué mirar en la tabla:**
   - **Tamaño / Ratio:** bytes finales y cuántas veces encoge respecto a RAW.
   - **Encode / Decode:** tiempo total en milisegundos. Para **60 FPS** fluidos necesitas `Decode / frames < 16.6 ms`.
   - **Fidelidad:** `EXACTO (MaxErr=0)` confirma lossless real bit a bit; en `near-lossless` revisa que `MaxErr <= ε` y `PSNR > 50 dB`.
4. **Limpieza:** si compilas manualmente desde `sello/`, ejecuta siempre `cargo clean --manifest-path sello/Cargo.toml` al terminar para liberar espacio en el teléfono.

---

## 5. GitHub Actions (solo ejecución manual)

El flujo `.github/workflows/rust.yml` está configurado exclusivamente con **`workflow_dispatch`** (no se ejecuta solo en cada `push`).
Para publicar un Release desde el teléfono:
1. Abre tu repositorio en GitHub → pestaña **Actions**.
2. Selecciona **Sello Release & CI** → botón **Run workflow**.
3. Define el `tag` (por defecto `v0.1.0`), si deseas marcarlo como pre-release y si quieres correr las pruebas unitarias.
4. Al finalizar, los binarios (`sello-android-arm64`, `sello-android-armv7`, `sello-linux-x86_64`), `setup_termux.sh`, `GUIA_TERMUX.md` y `SHA256SUMS.txt` aparecerán listos en **https://github.com/LuisAlejandro544/Sello/releases**.
