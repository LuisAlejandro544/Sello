# Sello Video Studio (rama `video`)

Entorno aislado en **Remotion** para crear y renderizar videos verticales (`9:16`, `1080×1920 @ 30 fps`) estilo TikTok/Reels/Shorts sobre **Sello v1** (`.sllo`), sin modificar la rama `main`.

## Qué incluye Checkpoint 1 (`v1.1`)
- **Pre-Release `video-cp1`** — Video MP4 vertical (~42–48 s @ 30 fps, H.264 + AAC) con voz neural en español (`edge-tts` `es-MX-JorgeNeural`), pulso rítmico y SFX de transición, generado automáticamente en GitHub Actions.
- `docs/GUION_DIA1.md` — Guión de alta retención para **Sello v1** (destacando pruebas en **CLI**, sin mención a teléfono, y por qué se descartaron memes).
- `public/bench/` + `public/bench/credits.json` — 4 fotos reales de alta resolución de Wikimedia Commons recortadas y escaladas con Lanczos a `512×512 PNG`, con sus licencias exactas.
- `generate_voice.py` — Genera voz en español, cama SFX sutil y actualiza `src/data/timeline.json` al frame exacto.
- `src/` — 6 escenas modulares en React/TypeScript con zooms dinámicos y zonas seguras de TikTok.
- `.skills/remotion/` — Skills oficiales de Remotion (`remotion-dev/skills`).
- `.github/workflows/render-video.yml` — Workflow **manual (`workflow_dispatch`)** que sintetiza la voz, renderiza el MP4 y lo publica en el Pre-Release `video-cp1`.

## Comandos locales
```bash
npm install
npm run voice
npm run typecheck
npm run render:cp1
```
