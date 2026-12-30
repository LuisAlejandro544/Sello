# Sello Video Studio (rama `video`)

Entorno aislado en **Remotion** para crear y renderizar videos verticales (`9:16`, `1080×1920 @ 30 fps`) estilo TikTok/Reels/Shorts sobre el formato binario **`.sllo`**, sin modificar la rama `main`.

## Qué incluye Checkpoint 1
- `out/sello_dia1_checkpoint1.mp4` — Primer tramo animado (18 s, 540 frames @ 30 fps, SFX sintetizados).
- `docs/GUION_DIA1.md` — Guión de retención alta revisado (sin mención a teléfono, destacando pruebas reales en **CLI** y por qué se descartaron memes).
- `src/` — Escenas modulares en React/TypeScript con zonas seguras de TikTok y datos exactos de `AI_CONTEXT.md`.
- `.skills/remotion/` — Skills oficiales de Remotion (`remotion-dev/skills`) guardados para mantener contexto en los próximos checkpoints.
- `generate_sfx.py` — Generador determinista de pulso rítmico y efectos de transición (cero audio con copyright).
- `.github/workflows/render-video.yml` — Workflow manual (`workflow_dispatch`) para re-renderizar desde GitHub Actions si se desea.

## Comandos locales
```bash
npm install
npm run typecheck
npm run render:cp1
```
