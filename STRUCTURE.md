# Estructura del Repositorio

Árbol real de archivos del proyecto **Sello** (`.sllo`) y función de cada carpeta y módulo.

```text
.
├── .github/
│   └── workflows/
│       ├── rust.yml              # GitHub Actions manual (workflow_dispatch): CLI Termux/Android ARM64/ARMv7 y Linux x86_64
│       ├── android-apk.yml       # GitHub Actions manual (workflow_dispatch): libsello_jni.so + libwebp v1.6.0 + APK Sello Studio
│       └── wasm.yml              # GitHub Actions manual (workflow_dispatch): compila sello_wasm.wasm (wasm32-unknown-unknown)
├── sello-wasm/                   # Crate Rust cdylib aislado: puente C-ABI WebAssembly sin dependencias extra (204.2 KB release)
│   ├── Cargo.toml                # Dependencia única: sello (MIT OR Apache-2.0, lto=true, panic=abort)
│   └── src/
│       └── lib.rs                # Exporta encode (submodo 7)/decode/inspect/compare RGBA (PSNR aware de alpha) sin WASI ni JS glue
├── sello-jni/                    # Crate Rust cdylib aislado: puente JNI 0.22.5 + APNG/GIF para Arena de Benchmarks
│   ├── Cargo.toml                # Dependencias permisivas: sello, jni 0.22.5, png 0.18.1, gif 0.14.2
│   └── src/
│       ├── lib.rs                # API JNI de reproducción IDX1/audio, encode streaming, inspección y benchmarks
│       ├── competitors.rs        # Encode/decode real de APNG lossless y GIF animado (sin tocar el formato .sllo)
│       └── json.rs               # Utilidades mínimas de escape JSON sin dependencias extra
├── android/                      # App Android Sello Studio (Kotlin 2.5.0, AGP 9.5.3, Gradle 9.6.0, Compose BOM 2026.11.01)
│   ├── build.gradle.kts          # Plugins raíz (Kotlin integrado en AGP 9.5)
│   ├── settings.gradle.kts
│   ├── gradle/libs.versions.toml # Catálogo de versiones actualizadas
│   └── app/
│       ├── build.gradle.kts      # ABIs arm64-v8a y armeabi-v7a, minSdk 24, CMake libwebp
│       └── src/main/
│           ├── cpp/              # CMakeLists.txt + webp_bench_jni.c (libwebp v1.6.0 BSD-3-Clause)
│           └── java/com/sello/app/
│               ├── MainActivity.kt
│               ├── nativebridge/ # SelloNative.kt y WebpBenchNative.kt
│               ├── model/        # Models.kt
│               ├── media/        # VideoExtractor.kt y MediaCodecBenchmark.kt (H.264/VP9 OS sin GPL)
│               ├── data/         # SelloRepository.kt
│               └── ui/           # Tema, componentes comunes y 5 pantallas (Galería, Reproductor, Convertidor, Bench, Sistema)
├── sello/                        # Crate principal en Rust 1.101.0 (edición 2024)
│   ├── Cargo.toml                # Dependencias permisivas (clap, crc32fast) y perfil release con strip=true
│   ├── Cargo.lock                # Versiones exactas bloqueadas por Cargo
│   └── src/
│       ├── lib.rs                # Biblioteca pública del núcleo puro para JNI/Android
│       ├── main.rs               # Punto de entrada CLI y pruebas de integración (lossless, streaming, near-lossless, visor)
│       ├── cli.rs                # Subcomandos (encode, image, decode, info, view, bench, doctor, menu), probe_video_fps (ffprobe) y puente externo con ffmpeg
│       ├── image_edit.rs         # Recorte rectangular, escalado proporcional bilineal entero y texto bitmap 5x7 con contorno para stickers
│       ├── menu.rs               # Asistente interactivo de consola para elegir videos de galería en Termux y convertirlos
│       ├── doctor.rs             # Diagnóstico de OS, arquitectura 32/64 bits, núcleos, RAM, almacenamiento Termux y códecs FFmpeg
│       ├── progress.rs           # Barra de progreso en vivo (%, frames, FPS, ETA y tamaño acumulado) por stderr
│       ├── viewer.rs             # Visor ANSI TrueColor en streaming con medios bloques (▀) y tablero para transparencia
│       ├── container/            # Capa del formato binario .sllo
│       │   ├── mod.rs            # Magic "SELLO\0\x01\0", límites v1 (1024x1024, 60fps, 60s), flags (incl. FLAG_LOSSY/FLAG_LOSSY_AUDIO) y presets
│       │   ├── header.rs         # Cabecera fija de 48 bytes (little-endian) + validación + CRC32
│       │   ├── index.rs          # Tabla de índice temporal IDX1 con CRC32 para arranque y seek instantáneo
│       │   └── io.rs             # Lectura y escritura de chunks en streaming (Keyframe, Delta, Audio) con CRC32
│       ├── math/                 # Matemática 100 % entera (sin punto flotante, determinista en 32/64 bits)
│       │   ├── mod.rs            # Exportación de primitivas matemáticas
│       │   ├── color.rs          # Transformada reversible YCoCg-R, planos RGBA directos y limpieza de RGB con alpha=0
│       │   ├── lossy.rs        # Lossy propio entero: DCT 8x8 v3 (submodo 6 y compat. 3/4/5) + utilidades pub(crate)
│       │   ├── lossy_intra.rs  # Lossy v4 (submodo 7): intra 8x8/4x4 (6 modos + MPM), DCT 4x4, trellis RDO, rANS 12 ctx, matrices YCoCg-R y deblocking q<=65
│       │   ├── predict.rs      # Predictores espaciales (None, Left, Up, Avg, Paeth, MED) y cuantización de lazo cerrado (ε)
│       │   ├── motion.rs       # Bloques 8x8: SKIP, Diamond Search (±8 px) con salida temprana, semilla vecina y empaquetado compacto 2 bits + delta MV
│       │   └── audio_lpc.rs    # Lifting Mid/Side exacto y predictor lineal entero adaptativo (órdenes 0..=3) lossless y lossy cuantizado
│       ├── entropy/            # Codificadores entrópicos propios sin librerías de compresión externas
│       │   ├── mod.rs          # ZigZag (i16/i32), compress_extra_bits ligero y selector automático (Raw, rANS, LZ-Sello, LZ+rANS, RLE0+Rice)
│       │   ├── bits.rs         # Escritor y lector de bits LSB-first
│       │   ├── rice.rs         # RLE para ceros + Golomb-Rice adaptativo con escape acotado
│       │   ├── lz.rs           # LZ-Sello: ventana 64 KiB, cadena hash corta (4 intentos) y copia en bloque extend_from_within
│       │   └── rans.rs         # rANS 32 bits (M = 4096) sin divisiones, tabla L1 de 4 KiB y modo multicontexto (encode_ctx/RansCtxDecoder)
│       ├── codec/              # API pública del códec de stickers animados y fijos con audio
│       │   ├── mod.rs          # Tipos AudioTrack, StickerInput, EncodeOptions, ImageEncodeOptions, DecodedSticker, StickerInfo y exportaciones
│       │   ├── encoder.rs      # StreamEncoder con doble buffer, encode_image_sticker (submodo 7; v3 conservado para A/B) y clamp_target_fps
│       │   ├── decoder.rs      # decode_sticker, decode_sticker_streaming y StreamingDecoder (submodos keyframe 0..=7 + audio lossless/lossy)
│       │   └── quality.rs        # Métricas exactas PSNR, MAE, MaxError y verificación bit a bit video/audio
│       └── bench/                # Benchmarking y escenas reproducibles
│           ├── mod.rs            # Runner comparativo: Sello vs WebP lossless lvl 6, APNG, GIF, WebM VP9 y H.264 RGB
│           └── synthetic.rs      # Generador determinista de stickers sintéticos (gráfico y tipo video) con audio estéreo
├── setup_termux.sh               # Instalador ligero para Termux: baja el binario desde GitHub Releases (sin instalar Rust)
├── OBJETIVOS.md                  # Especificación y metas del formato .sllo
├── ROADMAP.md                    # Hoja de ruta (prioridad actual: app Android .APK)
├── README.md                     # Documentación principal del proyecto
├── STRUCTURE.md                  # Este archivo
├── GUIA_TERMUX.md                # Guía completa de instalación, menú, CLI y benchmarks en Termux
├── README_AI.md                  # Punto de entrada rápido para IAs
├── AI_CONTEXT.md                 # Contexto técnico, estado actual y problemas conocidos
├── AGENTS.md                     # Reglas obligatorias para agentes de IA
├── index.html                    # Entrada web PWA (Sello Studio, meta iOS/OG, fuentes Bricolage Grotesque/DM Sans/JetBrains Mono)
├── metadata.json                 # Metadatos del proyecto web (Sello Studio)
├── package.json                  # Dependencias Vite/React/Tailwind/vite-plugin-pwa
├── tsconfig.json                 # Configuración TypeScript (incluye vite-plugin-pwa/client)
├── vite.config.ts                # Configuración Vite + VitePWA (caché offline incl. **/*.wasm)
├── public/                       # Activos estáticos servidos y cacheados por Service Worker
│   ├── icon.svg                  # Emblema vectorial Sello
│   ├── pwa-192x192.png           # Icono PWA any 192×192
│   ├── pwa-512x512.png           # Icono PWA any 512×512
│   ├── pwa-maskable-512x512.png  # Icono PWA maskable 512×512
│   ├── apple-touch-icon.png      # Icono iOS 180×180
│   └── wasm/
│       └── sello_wasm.wasm       # Binario Rust WebAssembly compilado (204.2 KB / 209097 bytes, Imports: [])
├── .env.example                  # Plantilla de variables de entorno web
├── .gitignore                    # Exclusiones de Git
└── src/                          # PWA local-first Sello Studio (React 19 + TypeScript + Tailwind v4)
    ├── App.tsx                   # Enrutado de 4 pantallas (Inicio, Estudio, Biblioteca, SDK) + ?autostart=1
    ├── index.css                 # Tokens cálidos (60-30-10), tablero alfa, sliders táctiles y tipografía
    ├── main.tsx                  # Arranque React
    ├── assets/images/            # Recursos originales generados para hero y muestras del estudio
    ├── workers/
    │   └── sello.worker.ts       # Web Worker que instancia /wasm/sello_wasm.wasm fuera del hilo principal
    ├── hooks/
    │   ├── useOnlineStatus.ts    # Detección real de estado online/offline
    │   └── usePWAInstall.ts      # Gestión de beforeinstallprompt y modo standalone
    ├── lib/
    │   ├── selloClient.ts        # Cliente tipado sobre el Web Worker WASM
    │   ├── slloStorage.ts        # Biblioteca persistente local con IndexedDB
    │   ├── stickerMath.ts        # Matemática pura (encuadre, texto multilínea, formatos y tabla El Grito)
    │   ├── stickerMath.test.ts   # Pruebas unitarias node:test (8/8 aprobadas)
    │   ├── sdkSnippet.ts         # Snippets JS/React/Inspección para renderizar .sllo en webs externas
    │   └── sampleAssets.ts       # Presets de muestra incluidos en el estudio
    └── components/
        ├── Header.tsx            # Barra superior de 3 zonas (PC) y navegación inferior táctil (móvil)
        ├── WelcomeScreen.tsx     # Bienvenida, arquitectura local y benchmark real El Grito 512×512
        ├── StickerStudio.tsx     # Estudio de imagen con texto, recorte circular, comparación y métricas reales
        ├── LibraryScreen.tsx     # Biblioteca IndexedDB con miniaturas decodificadas por WASM e inspector CRC32
        ├── SdkScreen.tsx         # SDK web copiable y descarga directa de sello_wasm.wasm
        ├── PWAInstallButton.tsx  # Botón de instalación nativa PWA
        └── OfflineIndicator.tsx  # Aviso discreto cuando el dispositivo está sin conexión
```

---

## Notas clave de arquitectura

- **Cero dependencias de códec dentro de `.sllo`:** `container/`, `math/`, `entropy/` y `codec/` usan únicamente `std` y `crc32fast`.
- **Puente externo aislado:** toda invocación a `ffmpeg` vive exclusivamente en `sello/src/cli.rs` y `sello/src/bench/mod.rs`.
- **Artefactos temporales excluidos:** `sello/target/` no debe permanecer en el repositorio (se limpia siempre con `cargo clean`).
- **Base lista para `.APK`:** `codec/` ya soporta *streaming* en lectura y escritura con aritmética entera, facilitando envolverlo como librería nativa (`cdylib` / JNI) para `arm64-v8a` y `armeabi-v7a`.
