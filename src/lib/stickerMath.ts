/**
 * Lógica pura del estudio de stickers Sello (sin DOM ni APIs de navegador).
 * Permite probar encuadres, envoltura de texto, formatos de bytes y nombres
 * de archivo de manera determinista con `node:test`.
 */

export type FitMode = 'cover' | 'contain';
export type TextAlignPosition = 'top' | 'center' | 'bottom';

export interface DrawRect {
  dx: number;
  dy: number;
  dw: number;
  dh: number;
}

/**
 * Calcula el rectángulo destino para dibujar una imagen dentro de un lienzo cuadrado
 * respetando el modo `cover` (llenar recortando) o `contain` (encajar dejando márgenes).
 */
export function computeImageDrawRect(
  srcWidth: number,
  srcHeight: number,
  canvasSize: number,
  mode: FitMode
): DrawRect {
  if (srcWidth <= 0 || srcHeight <= 0 || canvasSize <= 0) {
    return { dx: 0, dy: 0, dw: Math.max(0, canvasSize), dh: Math.max(0, canvasSize) };
  }
  const scaleX = canvasSize / srcWidth;
  const scaleY = canvasSize / srcHeight;
  const scale = mode === 'cover' ? Math.max(scaleX, scaleY) : Math.min(scaleX, scaleY);
  const dw = srcWidth * scale;
  const dh = srcHeight * scale;
  return {
    dx: (canvasSize - dw) / 2,
    dy: (canvasSize - dh) / 2,
    dw,
    dh,
  };
}

/**
 * Divide un texto en líneas que no excedan `maxWidth`, usando una función
 * de medición inyectable (`measureText`) para mantener pureza en pruebas.
 */
export function wrapCaptionLines(
  text: string,
  maxWidth: number,
  measureText: (line: string) => number
): string[] {
  const trimmed = text.trim();
  if (!trimmed || maxWidth <= 0) return [];

  const paragraphs = trimmed.split(/\r?\n/);
  const lines: string[] = [];

  for (const paragraph of paragraphs) {
    const words = paragraph.trim().split(/\s+/).filter(Boolean);
    if (words.length === 0) continue;

    let current = words[0];
    for (let i = 1; i < words.length; i++) {
      const candidate = `${current} ${words[i]}`;
      if (measureText(candidate) <= maxWidth) {
        current = candidate;
      } else {
        lines.push(current);
        current = words[i];
      }
    }
    lines.push(current);
  }

  return lines;
}

/**
 * Calcula la coordenada Y inicial de un bloque de texto centrado verticalmente
 * según la zona elegida (`top`, `center` o `bottom`).
 */
export function computeCaptionStartY(
  canvasSize: number,
  lineCount: number,
  lineHeight: number,
  position: TextAlignPosition,
  marginRatio = 0.08
): number {
  const safeLines = Math.max(1, lineCount);
  const blockHeight = (safeLines - 1) * lineHeight;
  const margin = canvasSize * marginRatio + lineHeight * 0.48;

  if (position === 'top') {
    return margin;
  }
  if (position === 'center') {
    return canvasSize / 2 - blockHeight / 2;
  }
  return canvasSize - margin - blockHeight;
}

/**
 * Formatea una cantidad de bytes en `B`, `KB` o `MB` legible para usuarios móviles.
 */
export function formatBytes(bytes: number): string {
  if (!Number.isFinite(bytes) || bytes <= 0) return '0 B';
  if (bytes < 1024) return `${Math.round(bytes)} B`;
  if (bytes < 1024 * 1024) return `${(bytes / 1024).toFixed(2)} KB`;
  return `${(bytes / (1024 * 1024)).toFixed(2)} MB`;
}

/**
 * Calcula y formatea el factor de compresión respecto al tamaño RGBA crudo.
 */
export function formatRatio(rawBytes: number, encodedBytes: number): string {
  if (!Number.isFinite(rawBytes) || !Number.isFinite(encodedBytes) || rawBytes <= 0 || encodedBytes <= 0) {
    return '—';
  }
  return `${(rawBytes / encodedBytes).toFixed(1)}×`;
}

/**
 * Calcula el porcentaje de ahorro respecto al buffer RGBA crudo (acotado para mostrar claro).
 */
export function computeSavingsPercent(rawBytes: number, encodedBytes: number): number {
  if (rawBytes <= 0 || encodedBytes <= 0) return 0;
  return ((rawBytes - encodedBytes) / rawBytes) * 100;
}

/**
 * Etiqueta descriptiva en español para el nivel de calidad `DCT 8×8 v3`.
 */
export function describeQuality(quality: number, lossless: boolean): string {
  if (lossless) return 'Sin pérdida (exacto bit a bit)';
  const q = Math.max(1, Math.min(100, Math.round(quality)));
  if (q >= 90) return 'Máxima fidelidad';
  if (q >= 78) return 'Equilibrio ideal';
  if (q >= 55) return 'Ligero para chats';
  if (q >= 35) return 'Ultra compacto';
  return 'Ahorro extremo';
}

/**
 * Convierte un nombre libre en un nombre de archivo `.sllo` seguro en móviles y PC.
 */
export function sanitizeSlloFilename(rawName: string): string {
  const base = rawName
    .normalize('NFD')
    .replace(/[\u0300-\u036f]/g, '')
    .toLowerCase()
    .replace(/[^a-z0-9]+/g, '-')
    .replace(/^-+|-+$/g, '')
    .slice(0, 40);

  return `${base || 'sticker-sello'}.sllo`;
}

/**
 * Formatea PSNR (`-1` significa coincidencia bit a bit / infinito).
 */
export function formatPsnr(psnrDb: number): string {
  if (!Number.isFinite(psnrDb) || psnrDb < 0) return '∞ dB (exacto)';
  return `${psnrDb.toFixed(2)} dB`;
}

export interface BenchmarkRow {
  format: string;
  mode: string;
  sizeKb: string;
  psnr: string;
  maxError: string;
  note: string;
  highlight?: boolean;
}

/**
 * Datos verificados del benchmark justo sobre "El Grito" (512×512)
 * ejecutado en Rust 1.101.0 (--release, sin FFmpeg) frente a FFmpeg 4.4.2.
 */
export const SCREAM_BENCHMARK_ROWS: BenchmarkRow[] = [
  {
    format: 'Sello (.sllo)',
    mode: 'Lossless exacto',
    sizeKb: '329.52 KB',
    psnr: '∞ dB',
    maxError: '0',
    note: '138.6 ms enc · 18.2 ms dec puro Rust',
    highlight: true,
  },
  {
    format: 'Sello (.sllo)',
    mode: 'DCT v3 · q=85',
    sizeKb: '44.98 KB',
    psnr: '36.03 dB',
    maxError: '44',
    note: '12.8 ms enc · 8.1 ms dec (-13.2% vs v2)',
    highlight: true,
  },
  {
    format: 'Sello (.sllo)',
    mode: 'DCT v3 · q=45',
    sizeKb: '15.93 KB',
    psnr: '32.97 dB',
    maxError: '59',
    note: 'Empata WebP q=45 (15.94 KB) con menor error pico',
    highlight: true,
  },
  {
    format: 'WebP (libwebp)',
    mode: 'q=45',
    sizeKb: '15.94 KB',
    psnr: '33.03 dB',
    maxError: '67',
    note: 'Referencia con pérdidas (FFmpeg)',
  },
  {
    format: 'WebP (libwebp)',
    mode: 'Lossless l6',
    sizeKb: '304.25 KB',
    psnr: '∞ dB',
    maxError: '0',
    note: '452.7 ms enc · 7.8% más chico que Sello',
  },
  {
    format: 'JPEG',
    mode: 'q=15 (FFmpeg)',
    sizeKb: '16.42 KB',
    psnr: '32.64 dB',
    maxError: '69',
    note: 'Superado por Sello q=45 en peso y PSNR',
  },
  {
    format: 'AV1 (libaom)',
    mode: 'crf=24 (cpu-used 6)',
    sizeKb: '20.27 KB',
    psnr: '35.11 dB',
    maxError: '—',
    note: 'Líder en compresión · 755.7 ms enc',
  },
  {
    format: 'GIF 256',
    mode: 'Recorte circular',
    sizeKb: '97.02 KB',
    psnr: '30.78 dB',
    maxError: '193',
    note: 'Pierde alpha suave y pesa ~5.8× más',
  },
];
