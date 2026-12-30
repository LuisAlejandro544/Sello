# Guión TikTok — Día 1 (`v1.2`): Experimento **Sello v1** (`.sllo`)

**Formato:** Vertical `9:16` (`1080×1920`, `30 fps`, duración dinámica ~42–50 s sincronizada a voz rápida **`es-CO-GonzaloNeural`**, `rate=+18%`, `pitch=+3Hz`).
**Enfoque:** Sin clickbait (`"Deja de usar GIF"` eliminado). Presentado con honestidad como **experimento en CLI (`sello --release` vs `ffmpeg 4.4.2`)** y cerrado con pregunta para generar comentarios.

## Escenas (`Checkpoint 1 v1.2`)
1. **Hook honesto (`hook`):** *"¿Qué pasa si creas tu propio formato de stickers desde cero en Rust? Esto es un experimento real, y en consola CLI ya achica un GIF hasta ocho punto ocho veces."*
2. **Por qué NO memes (`noMemes`):** *"Dato honesto: no usamos memes de internet. Casi todos ya vienen rotos por recompresión JPEG y arruinan cualquier prueba real."* (Nota visible: `"OSTIAS" · 228×221`.)
3. **Las 8 imágenes reales (`grid8`):** *"Usamos ocho imágenes limpias en quinientos doce por quinientos doce: gato, café, gráficos planos, transparencia y cuatro fotos reales de Wikimedia."*
4. **Zoom visor (`zoomShowcase`):** *"Mira el detalle: retrato con pecas, gotas en musgo, una guacamaya ultra saturada y Times Square lleno de neón."*
5. **Logro en barras (`bars`):** *"En el retrato a calidad cuarenta y cinco, Sello v1 pesó nueve punto noventa y cinco kilobytes: diecisiete punto cinco por ciento menos que WebP, en doce milisegundos."*
6. **Honestidad + pregunta CTA (`outro`):** *"Igual es un experimento: aún pierde contra AV1 y en neón o plumas gana WebP. Comenta con qué imagen lo probamos en la Parte dos."*

## Fuentes de fotos reales (ver `public/bench/credits.json`)
- `portrait_512.png`: `File:Woman redhead natural portrait 1.jpg` (`2824×2328`, CC BY 2.0)
- `moss_512.png`: `File:Water drops moss.jpg` (`3008×2000`, Public domain)
- `macaw_512.png`: `File:Scarlet macaw ara macao.jpg` (`4292×2861`, CC BY-SA 4.0)
- `city_512.png`: `File:1 times square night 2013.jpg` (`7360×4912`, CC BY-SA 4.0)
