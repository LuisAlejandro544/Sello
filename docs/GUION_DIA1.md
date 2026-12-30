# Guión TikTok — Día 1: Logros reales de **Sello v1** (`.sllo`)

**Formato:** Vertical `9:16` (`1080×1920`, `30 fps`, duración dinámica ~42–48 s sincronizada a voz real `edge-tts` `es-MX-JorgeNeural`).
**Nota técnica:** En el video se presenta públicamente como **Sello v1** (corresponde al motor interno `submodo 7` de `AI_CONTEXT.md`). No se menciona teléfono; se destaca que las pruebas se ejecutaron en **CLI (`sello --release` vs `ffmpeg 4.4.2`)**.

## Escenas (Checkpoint 1 v1.1)
1. **Hook explosivo (`hook`):** *"Deja de usar GIF. Mira lo que logra Sello v1, mi formato propio de stickers hecho en Rust. En pruebas de consola CLI, aplasta al GIF hasta ocho punto ocho veces en tamaño."*
2. **Por qué NO memes (`noMemes`):** *"Primero, una aclaración honesta. En los benchmarks del CLI no usamos memes de internet. Casi todos ya vienen recomprimidos en JPEG y en baja resolución. Medir un códec con una imagen destruida da datos falsos."* (Incluye nota honesta sobre `"OSTIAS" 228×221`.)
3. **Las 8 imágenes reales (`grid8`):** *"Así que probamos ocho imágenes limpias en quinientos doce por quinientos doce: gato, café, gráficos planos, recorte con transparencia y cuatro fotos reales de alta resolución de Wikimedia Commons."*
4. **Zoom showcase de fotos reales (`zoomShowcase`):** *"Mira el nivel de detalle: un retrato cercano con pecas y cabello, macro de gotas en musgo, una guacamaya con plumas ultra saturadas y Times Square lleno de neón y texto diminuto."*
5. **Logro en barras (`bars`):** *"En el retrato a calidad cuarenta y cinco, Sello v1 pesó nueve punto noventa y cinco kilobytes. Menos que JPEG y diecisiete punto cinco por ciento menos que WebP, decodificando en unos doce milisegundos con matemática entera."*
6. **Honestidad + cierre (`outro`):** *"Pero no todo es perfecto. Sello v1 todavía pierde contra AV1 y, en escenas extremas como neón y plumas, queda un poco atrás de WebP. En la Parte dos te muestro cómo vamos a mejorarlo."*

## Fuentes de fotos reales (ver `public/bench/credits.json`)
- `portrait_512.png`: `File:Woman redhead natural portrait 1.jpg` (`2824×2328`, CC BY 2.0)
- `moss_512.png`: `File:Water drops moss.jpg` (`3008×2000`, Public domain)
- `macaw_512.png`: `File:Scarlet macaw ara macao.jpg` (`4292×2861`, CC BY-SA 4.0)
- `city_512.png`: `File:1 times square night 2013.jpg` (`7360×4912`, CC BY-SA 4.0)
