# Guión TikTok — Día 1: Logros reales de Sello (`.sllo`)

**Formato:** Vertical `9:16` (`1080×1920`, `30 fps`)
**Estructura de retención:** Gancho de 3 capas (visual + texto + voz en 0–3s) → Ruptura de patrón cada 3–4s → Micro-tensión honesta → Cierre en bucle abierto (*loop anchor*).
**Aclaraciones obligatorias aplicadas:**
- **No** se menciona que se programó en un teléfono.
- **Sí** se deja claro que las pruebas/benchmarks se ejecutaron en **CLI (`sello --release` vs `ffmpeg 4.4.2`)**.
- **Sí** se explica por qué **no** se usaron memes en los benchmarks principales.

---

## Checkpoint 1 (RENDERIZADO — `0:00` a `0:18`, `540 frames`)

| Tiempo | Escena | Texto en pantalla / animación | Guión de voz sugerido |
| --- | --- | --- | --- |
| `0:00 – 0:03.4` | **Hook explosivo** | `DEJA DE USAR GIF` (tachado rojo con impacto) + `$ sello bench --cli --v4` + contador `129.8 → 14.8 KB` (`cat_alpha_512`) | *"Deja de usar GIF. Este formato propio en Rust lo aplasta hasta 8.8 veces en tamaño."* |
| `0:03.4 – 0:07.8` | **Por qué NO memes** | Tarjeta simulando meme JPEG recomprimido + sello `DESCARTADOS` + nota `OSTIAS 228×221` | *"Y ojo: en las pruebas del CLI no usamos memes de internet. Casi todos ya vienen rotos en JPEG y con mala resolución; medir un códec así da datos falsos."* |
| `0:07.8 – 0:13.2` | **Las 8 imágenes reales** | Cuadrícula `2×4` animada con las 8 imágenes `512×512 PNG` (Batería 1 + Batería 2 Wikimedia Commons `2.4K–5.4K` bajadas con Lanczos y sus licencias) | *"Así que corrimos el CLI sobre ocho imágenes limpias de 512 por 512: gato, café, gráficos planos, recorte con transparencia… y cuatro fotos de alta resolución de Wikimedia: retrato, musgo, guacamaya y Times Square."* |
| `0:13.2 – 0:18.0` | **Teaser de logro** | Carrera de barras `portrait_512 (q=45)`: `GIF 185.52 KB` · `WebP 12.06 KB` · `JPEG 11.04 KB` · **`Sello v4 9.95 KB`** + sello `−17.5% vs WebP` + `PARTE 2 →` | *"En el retrato a calidad 45, Sello v4 pesó 9.95 KB… menos que WebP. ¿Y dónde todavía pierde? Mira la Parte 2."* |

---

## Checkpoint 2 (Pendiente — `0:18` a `0:50`)

- **Velocidad y otros logros del CLI:**
  - `coffee_512` (`q=30`): `5.20 KB / 37.20 dB` (`−44.4%` vs `JPEG q=18` `9.36 KB`).
  - `graphic_512` (`q=45`): `7.75 KB / 34.93 dB` (`−41.7%` vs `JPEG q=18`).
  - Decodificación en memoria Rust puro: **`10.5–13.6 ms`** (batería 1) y **`11.5–16.6 ms`** (batería 2).
  - Motor WebAssembly compilado: **`204.2 KB`, `Imports: []`**.
- **Honestidad brutal (dónde PIERDE hoy):**
  - Sigue perdiendo contra **AV1** (`crf=34`).
  - En escenas brutales (`city_512`, `macaw_512`) todavía queda un poco atrás de **WebP**.
  - En gráficos planos lossless (`graphic_512`): `30.27 KB` vs `WebP l6` `7.48 KB`.
- **Cierre / loop anchor:**
  - *"Día 1 listo. Mañana atacamos el modo lossy para video con audio… para que puedas decirle a cualquiera:"* → *(enlaza con el inicio: "Deja de usar GIF")*.
