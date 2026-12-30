# AGENTS.md — Reglas obligatorias para agentes de IA

Cualquier agente de IA que trabaje en este repositorio debe seguir estas reglas antes de editar archivos o ejecutar comandos.

---

## 1. Prioridades y alcance
- **Prioridad actual:** mantener sincronizados la **app Android `.APK`** (ver `ROADMAP.md`) y la **PWA WebAssembly `Sello Studio`** (`src/` + `sello-wasm/`, 100% local en navegador), ambas apoyadas en el núcleo Rust existente (`sello/`).
- **Respetar el diseño web ya creado:** no cambiar el diseño, iconos ni lógica funcional de `src/`, `index.html` ni `package.json` salvo que el usuario lo pida explícitamente.
- **No cambiar diseño, iconos ni lógica funcional existente** si no es necesario para la tarea pedida.
- **No inspeccionar archivos innecesarios:** leer únicamente los archivos implicados en el cambio solicitado.

## 2. Reglas técnicas de Rust y `.sllo`
- **Versión:** Rust **1.101.0**, edición **`2024`**.
- **Comandos de verificación:** ejecutar siempre `cargo check --manifest-path sello/Cargo.toml --all-targets`, `cargo test --manifest-path sello/Cargo.toml` y finalizar con **`cargo clean --manifest-path sello/Cargo.toml`** para no dejar `target/`.
- **Aritmética determinista:** mantener el núcleo (`math/`, `entropy/`, `container/`, `codec/`) con **enteros exactos** (sin punto flotante en transformaciones/predicción) para garantizar resultados idénticos en **32 y 64 bits**.
- **Prohibiciones del códec:**
  - Nunca integrar WebP, VP9, H.264 ni otros códecs externos dentro del formato `.sllo`.
  - `ffmpeg` solo puede invocarse como proceso externo aislado en utilidades CLI (`cli.rs`, `bench/`), nunca incrustado en el formato ni en el `.APK`.
- **Licencias:** no agregar ni recomendar dependencias copyleft (GPL/LGPL/AGPL) que obliguen a abrir el proyecto o imponer restricciones de distribución.
- **Streaming de RAM baja:** conservar `StreamEncoder` y `decode_sticker_streaming` sin volver a cargar videos completos en memoria.

## 3. Reglas de Android / `.APK` (cuando se implemente)
- Distribución pensada para **APK de terceros / Uptodown** (no asumir Google Play).
- **Sin fallbacks silenciosos en Kotlin:** si una función se implementa en Rust (C++/JNI/NDK), debe integrarse y compilarse realmente en Gradle; nunca reemplazarla por una implementación falsa en Kotlin.
- **Arquitecturas:** soportar siempre **64 bits (`arm64-v8a`) y 32 bits (`armeabi-v7a`)**.
- **Concurrencia:** usar corrutinas en Android y nunca bloquear el hilo principal con decodificación de video o audio.
- **Compatibilidad:** revisar siempre el `minSdk` antes de añadir APIs nuevas.
- **UI modular con varias pantallas:** evitar pantallas únicas revueltas y evitar minimalismo extremo; usar navegación clara entre pantallas o diálogos donde aplique.
- **Prohibición:** si alguna vez se toca optimización móvil, nunca usar `persist.sys.*`.

## 4. CI, entorno del usuario y estilo
- **El usuario trabaja desde un teléfono (sin PC):** mantener instrucciones breves, claras y listas para copiar/pegar en Termux o GitHub móvil.
- **GitHub Actions (`.github/workflows/rust.yml`):** mantener **activación únicamente manual (`workflow_dispatch`)**. Para Android NDK usar **`nttld/setup-ndk@v1`** (`v3` no existe).
- **Documentación dentro del código:** cada archivo de código debe incluir comentarios claros en **español** explicando qué hace su lógica.
- **Sin marcas protegidas** en nombres de archivos/paquetes.
- **Si existe `commit_message.txt`:** mantener su contenido en español y no modificarlo salvo petición expresa.
- **Respuestas honestas:** no afirmar que se probó algo que no se ejecutó en realidad; reportar límites/timeouts del entorno con transparencia.
