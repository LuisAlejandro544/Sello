/**
 * Fragmentos listos para copiar que muestran cómo cualquier sitio web o app
 * puede renderizar archivos `.sllo` en `<canvas>` usando el binario
 * independiente `sello_wasm.wasm` (166 KB, cero dependencias).
 */

export type SdkTabId = 'js' | 'react' | 'inspect';

export interface SdkSnippet {
  id: SdkTabId;
  label: string;
  filename: string;
  description: string;
  code: string;
}

export const SDK_SNIPPETS: SdkSnippet[] = [
  {
    id: 'js',
    label: 'JavaScript puro',
    filename: 'sello-render.js',
    description: 'Carga el binario WASM una vez y dibuja cualquier archivo .sllo en un <canvas>.',
    code: `// Renderizador mínimo de stickers .sllo (100% cliente, cero servidor)
let wasmExports = null;

export async function initSello(wasmUrl = '/wasm/sello_wasm.wasm') {
  if (wasmExports) return wasmExports;
  const response = await fetch(wasmUrl);
  const { instance } = await WebAssembly.instantiateStreaming(response, {});
  wasmExports = instance.exports;
  return wasmExports;
}

export async function renderSelloToCanvas(slloBytes, canvas) {
  const e = await initSello();
  const input = slloBytes instanceof Uint8Array ? slloBytes : new Uint8Array(slloBytes);

  const ptr = e.sello_alloc(input.length);
  new Uint8Array(e.memory.buffer).set(input, ptr);
  const rc = e.sello_decode(ptr, input.length);
  e.sello_free(ptr, input.length);

  if (rc !== 0) {
    const errBytes = new Uint8Array(e.memory.buffer, e.sello_error_ptr(), e.sello_error_len());
    throw new Error(new TextDecoder().decode(errBytes));
  }

  const width = e.sello_decode_width();
  const height = e.sello_decode_height();
  const rgba = new Uint8ClampedArray(
    e.memory.buffer.slice(e.sello_result_ptr(), e.sello_result_ptr() + e.sello_result_len())
  );

  canvas.width = width;
  canvas.height = height;
  const ctx = canvas.getContext('2d');
  ctx.putImageData(new ImageData(rgba, width, height), 0, 0);
  return { width, height, isLossy: e.sello_decode_is_lossy() === 1 };
}`,
  },
  {
    id: 'react',
    label: 'Componente React',
    filename: 'SelloSticker.tsx',
    description: 'Envuelve el renderizador en un componente reutilizable para chats, foros o tiendas.',
    code: `import { useEffect, useRef, useState } from 'react';
import { renderSelloToCanvas } from './sello-render';

interface SelloStickerProps {
  src: string; // URL o ruta local a un archivo .sllo
  size?: number;
  className?: string;
}

export function SelloSticker({ src, size = 160, className }: SelloStickerProps) {
  const canvasRef = useRef<HTMLCanvasElement | null>(null);
  const [error, setError] = useState<string | null>(null);

  useEffect(() => {
    let active = true;
    setError(null);

    fetch(src)
      .then((res) => res.arrayBuffer())
      .then((buf) => {
        if (!active || !canvasRef.current) return;
        return renderSelloToCanvas(new Uint8Array(buf), canvasRef.current);
      })
      .catch((err) => {
        if (active) setError(err instanceof Error ? err.message : 'Error al leer .sllo');
      });

    return () => { active = false; };
  }, [src]);

  if (error) return <span role="alert">{error}</span>;
  return <canvas ref={canvasRef} style={{ width: size, height: size }} className={className} />;
}`,
  },
  {
    id: 'inspect',
    label: 'Inspeccionar CRC32',
    filename: 'inspect-sllo.js',
    description: 'Valida firma mágica, dimensiones y suma CRC32 sin descomprimir todos los píxeles.',
    code: `import { initSello } from './sello-render.js';

export async function inspectSello(slloBytes) {
  const e = await initSello();
  const input = slloBytes instanceof Uint8Array ? slloBytes : new Uint8Array(slloBytes);

  const ptr = e.sello_alloc(input.length);
  new Uint8Array(e.memory.buffer).set(input, ptr);
  const rc = e.sello_inspect(ptr, input.length);
  e.sello_free(ptr, input.length);

  if (rc !== 0) {
    const err = new Uint8Array(e.memory.buffer, e.sello_error_ptr(), e.sello_error_len());
    throw new Error(new TextDecoder().decode(err));
  }

  const raw = new Uint8Array(e.memory.buffer, e.sello_result_ptr(), e.sello_result_len());
  return JSON.parse(new TextDecoder().decode(raw));
}`,
  },
];
