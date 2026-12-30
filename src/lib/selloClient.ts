/**
 * Cliente tipado para comunicarse con `sello.worker.ts` mediante promesas.
 * Mantiene una única instancia compartida del Web Worker y del módulo WASM.
 */

export interface EncodeStickerResult {
  sllo: ArrayBuffer;
  decodedRgba: Uint8ClampedArray;
  width: number;
  height: number;
  isLossy: boolean;
  encodeMs: number;
  decodeMs: number;
  mae: number;
  maxError: number;
  psnrDb: number;
  rawVideoBytes: number;
  version: string;
}

export interface DecodeStickerResult {
  rgba: Uint8ClampedArray;
  width: number;
  height: number;
  isLossy: boolean;
  decodeMs: number;
}

export interface SelloInspectInfo {
  ok: boolean;
  width: number;
  height: number;
  frameCount: number;
  totalBytes: number;
  rawVideoBytes: number;
  videoPayloadBytes: number;
  keyframeCount: number;
  epsilon: number;
  isLossy: boolean;
  isNearLossless: boolean;
  cleanAlpha: boolean;
  loop: boolean;
  hasAudio: boolean;
  crcOk: boolean;
  version: string;
}

interface PendingCall {
  resolve: (value: any) => void;
  reject: (reason: Error) => void;
}

let worker: Worker | null = null;
let nextId = 1;
const pending = new Map<number, PendingCall>();

function getWorker(): Worker {
  if (!worker) {
    worker = new Worker(new URL('../workers/sello.worker.ts', import.meta.url), {
      type: 'module',
    });
    worker.onmessage = (event: MessageEvent<any>) => {
      const msg = event.data;
      const entry = pending.get(msg.id);
      if (!entry) return;
      pending.delete(msg.id);
      if (msg.ok) {
        entry.resolve(msg);
      } else {
        entry.reject(new Error(msg.error || 'Error interno en Sello WASM.'));
      }
    };
    worker.onerror = () => {
      for (const [, entry] of pending) {
        entry.reject(new Error('El hilo WebAssembly encontró un fallo inesperado.'));
      }
      pending.clear();
    };
  }
  return worker;
}

function sendRequest<T>(payload: Record<string, unknown>, transfer: Transferable[] = []): Promise<T> {
  const id = nextId++;
  return new Promise<T>((resolve, reject) => {
    pending.set(id, { resolve, reject });
    getWorker().postMessage({ id, ...payload }, transfer);
  });
}

/**
 * Inicializa el motor Rust WebAssembly y devuelve su cadena de versión.
 */
export async function initSelloWasm(): Promise<string> {
  const res = await sendRequest<{ version: string }>({ type: 'init' });
  return res.version;
}

/**
 * Codifica un buffer RGBA8 en `.sllo`, lo vuelve a decodificar y calcula métricas reales.
 */
export async function encodeImageToSello(params: {
  rgba: Uint8ClampedArray;
  width: number;
  height: number;
  quality: number;
  lossless: boolean;
  cleanAlpha: boolean;
}): Promise<EncodeStickerResult> {
  const copy = new Uint8Array(params.rgba).buffer;
  const res = await sendRequest<any>(
    {
      type: 'encode',
      rgba: copy,
      width: params.width,
      height: params.height,
      quality: params.quality,
      lossless: params.lossless,
      cleanAlpha: params.cleanAlpha,
    },
    [copy]
  );
  return {
    sllo: res.sllo,
    decodedRgba: new Uint8ClampedArray(res.decodedRgba),
    width: res.width,
    height: res.height,
    isLossy: res.isLossy,
    encodeMs: res.encodeMs,
    decodeMs: res.decodeMs,
    mae: res.mae,
    maxError: res.maxError,
    psnrDb: res.psnrDb,
    rawVideoBytes: res.rawVideoBytes,
    version: res.version,
  };
}

/**
 * Decodifica un archivo binario `.sllo` a píxeles `RGBA8`.
 */
export async function decodeSelloBytes(sllo: ArrayBuffer): Promise<DecodeStickerResult> {
  const copy = sllo.slice(0);
  const res = await sendRequest<any>({ type: 'decode', sllo: copy }, [copy]);
  return {
    rgba: new Uint8ClampedArray(res.rgba),
    width: res.width,
    height: res.height,
    isLossy: res.isLossy,
    decodeMs: res.decodeMs,
  };
}

/**
 * Inspecciona la cabecera y valida CRC32 de un archivo `.sllo`.
 */
export async function inspectSelloBytes(sllo: ArrayBuffer): Promise<SelloInspectInfo> {
  const copy = sllo.slice(0);
  const res = await sendRequest<{ info: SelloInspectInfo }>({ type: 'inspect', sllo: copy }, [copy]);
  return res.info;
}
