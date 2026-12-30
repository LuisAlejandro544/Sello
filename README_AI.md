# README_AI.md — Punto de entrada rápido para IAs

Si eres un asistente de IA retomando este proyecto, lee estos archivos en orden mínimo necesario:

1. **[`AI_CONTEXT.md`](AI_CONTEXT.md)** — Qué es Sello, restricciones del usuario, estado verificado, benchmarks reales y bugs conocidos.
2. **[`AGENTS.md`](AGENTS.md)** — Reglas obligatorias (Rust 1.101.0, `cargo clean`, sin WebP/GPL en el núcleo, CI manual, Kotlin/NDK sin fallbacks, diseño web `src/` intacto).
3. **[`ROADMAP.md`](ROADMAP.md)** — Qué hacer ahora (**Prioridad #1: App Android `.APK` para probar `.sllo`**).
4. **[`STRUCTURE.md`](STRUCTURE.md)** — Mapa exacto de archivos para abrir solo lo necesario.
5. **[`OBJETIVOS.md`](OBJETIVOS.md)** — Especificación binaria y matemática detallada del contenedor `.sllo` (leer solo si vas a modificar el códec).

---

## Comandos rápidos de verificación

```bash
cargo check --manifest-path sello/Cargo.toml --all-targets
cargo test --manifest-path sello/Cargo.toml
cargo clean --manifest-path sello/Cargo.toml
```

## Puntos de partida recomendados según la tarea

- **Prioridad #1 (App `.APK`):**
  1. Convertir `sello/` en librería (`lib.rs` / `cdylib` con API C/JNI) reutilizando `StreamEncoder`, `decode_sticker_streaming` e `inspect_sticker` sin tocar la matemática.
  2. Crear proyecto Android Kotlin modular con pantallas separadas (Galería `.sllo`, Reproductor con `AudioTrack` en corrutina, Importador/Convertidor con `MediaCodec`/`MediaExtractor` sin GPL, Info técnica).
  3. Añadir job manual en `.github/workflows/rust.yml` usando `nttld/setup-ndk@v1` (`arm64-v8a` + `armeabi-v7a`) para compilar y publicar el `.APK` en `https://github.com/LuisAlejandro544/Sello/releases`.
- **Arreglo rápido del visor Termux:** editar únicamente `sello/src/viewer.rs` (leer tamaño real con `TIOCGWINSZ`, activar `\x1b[?1049h` y truncar el texto inferior).
- **Optimizar compresión `.sllo`:** editar `sello/src/codec/` y `sello/src/entropy/` (deltas de paleta, empaquetado 1–4 bits, contexto orden 1 en `rANS`), validando siempre `MaxError == 0` en modo lossless.
