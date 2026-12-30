# Sello Video Studio (rama `video`)

Entorno aislado en **Remotion** para crear y renderizar videos verticales (`9:16`, `1080×1920 @ 30 fps`) estilo TikTok/Reels/Shorts sobre **Sello v1** (`.sllo`), sin modificar la rama `main`.

## Qué incluye Checkpoint 1 (`v1.2`)
- **Pre-Release `video-cp1`** — Video MP4 vertical (~42–50 s @ 30 fps, H.264 + AAC) con voz rápida y energética (`es-CO-GonzaloNeural`, `+18%`, `+3Hz`), beat 124 BPM y SFX de transición, renderizado en GitHub Actions.
- **Sin clickbait:** guión enfocado como experimento honesto en **CLI (`sello --release`)**, con pregunta final para generar comentarios.
- **Animaciones mejoradas:** subtítulos karaoke palabra por palabra, partículas + pulso 124 BPM, aro punteado giratorio + contador vivo en Scene 1, onda expansiva + shake + scanline en Scene 2, grid 3D en Scene 3, visor de cámara en Scene 4, carrera con conteo + chispas en Scene 5 y CTA animado en Scene 6.
- **Inputs configurables en GitHub Actions (`workflow_dispatch`):** puedes cambiar `tts_voice`, `tts_rate` y `tts_pitch` directo desde el móvil.
