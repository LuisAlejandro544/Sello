/// <reference lib="webworker" />

/**
 * Web Worker dedicado para ejecutar el núcleo Rust WebAssembly (`sello_wasm.wasm`)
 * fuera del hilo principal de la interfaz. Garantiza que la compresión y
 * descompresión de stickers `.sllo` nunca congele el desplazamiento ni los toques.
 */

interface SelloWasmExports extends WebAssembly.Exports {
  memory: WebAssembly.Memory;
  sello_alloc: (len: number) => number;
  sello_free: (ptr: number, len: number) => void;
  sello_result_ptr: () => number;
  sello_result_len: () => number;
  sello_error_ptr: () => number;
  sello_error_len: () => number;
  sello_decode_width: () => number;
  sello_decode_height: () => number;
  sello_decode_is_lossy: () => number;
  sello_version_ptr: () => number;
  sello_version_len: () => number;
  sello_encode_image: (
    rgbaPtr: number,
    width: number,
    height: number,
    quality: number,
    lossless: number,
    cleanAlpha: number
  ) => number;
  sello_decode: (slloPtr: number, slloLen: number) => number;
  sello_inspect: (slloPtr: number, slloLen: number) => number;
  sello_compare_rgba: (
    origPtr: number,
    decPtr: number,
    len: number,
    outMetricsPtr: number
  ) => number;
}

type WorkerRequest =
  | { id: number; type: 'init' }
  | {
      id: number;
      type: 'encode';
      rgba: ArrayBuffer;
      width: number;
      height: number;
      quality: number;
      lossless: boolean;
      cleanAlpha: boolean;
    }
  | { id: number; type: 'decode'; sllo: ArrayBuffer }
  | { id: number; type: 'inspect'; sllo: ArrayBuffer };

const decoder = new TextDecoder();
let wasmPromise: Promise<SelloWasmExports> | null = null;

/**
 * Lee y valida el módulo `/wasm/sello_wasm.wasm` una sola vez por sesión de Worker.
 */
async function loadWasm(): Promise<SelloWasmExports> {
  if (!wasmPromise) {
    wasmPromise = (async () => {
      const response = await fetch('/wasm/sello_wasm.wasm');
      if (!response.ok) {
        throw new Error(
          `No se pudo cargar el binario WebAssembly (/wasm/sello_wasm.wasm): HTTP ${response.status}.`
        );
      }
      let result: WebAssembly.WebAssemblyInstantiatedSource;
      try {
        result = await WebAssembly.instantiateStreaming(response.clone(), {});
      } catch {
        const bytes = await response.arrayBuffer();
        result = await WebAssembly.instantiate(bytes, {});
      }
      return result.instance.exports as SelloWasmExports;
    })().catch((err) => {
      wasmPromise = null;
      throw err;
    });
  }
  return wasmPromise;
}

function readError(e: SelloWasmExports): string {
  const ptr = e.sello_error_ptr();
  const len = e.sello_error_len();
  if (len === 0) return 'Error desconocido dentro del núcleo Sello WASM.';
  return decoder.decode(new Uint8Array(e.memory.buffer, ptr, len));
}

function readVersion(e: SelloWasmExports): string {
  return decoder.decode(
    new Uint8Array(e.memory.buffer, e.sello_version_ptr(), e.sello_version_len())
  );
}

function copyResultBytes(e: SelloWasmExports): Uint8Array {
  const ptr = e.sello_result_ptr();
  const len = e.sello_result_len();
  return new Uint8Array(e.memory.buffer.slice(ptr, ptr + len));
}

self.onmessage = async (event: MessageEvent<WorkerRequest>) => {
  const msg = event.data;
  try {
    const e = await loadWasm();

    if (msg.type === 'init') {
      self.postMessage({ id: msg.id, ok: true, version: readVersion(e) });
      return;
    }

    if (msg.type === 'encode') {
      const origRgba = new Uint8Array(msg.rgba);
      const rgbaPtr = e.sello_alloc(origRgba.length);
      new Uint8Array(e.memory.buffer).set(origRgba, rgbaPtr);

      const tEncStart = performance.now();
      const encRc = e.sello_encode_image(
        rgbaPtr,
        msg.width,
        msg.height,
        msg.quality,
        msg.lossless ? 1 : 0,
        msg.cleanAlpha ? 1 : 0
      );
      const encodeMs = performance.now() - tEncStart;

      if (encRc !== 0) {
        e.sello_free(rgbaPtr, origRgba.length);
        throw new Error(readError(e));
      }

      const slloBytes = copyResultBytes(e);
      const isLossy = e.sello_decode_is_lossy() === 1;

      // Decodifica inmediatamente los bytes .sllo generados para previsualizar el resultado real
      const slloPtr = e.sello_alloc(slloBytes.length);
      new Uint8Array(e.memory.buffer).set(slloBytes, slloPtr);
      const tDecStart = performance.now();
      const decRc = e.sello_decode(slloPtr, slloBytes.length);
      const decodeMs = performance.now() - tDecStart;
      e.sello_free(slloPtr, slloBytes.length);

      if (decRc !== 0) {
        e.sello_free(rgbaPtr, origRgba.length);
        throw new Error(readError(e));
      }

      const decodedRgba = copyResultBytes(e);

      // Calcula MAE, MaxError y PSNR reales directamente en Rust WASM
      const decPtr = e.sello_alloc(decodedRgba.length);
      new Uint8Array(e.memory.buffer).set(decodedRgba, decPtr);
      const metricsPtr = e.sello_alloc(24);
      const cmpRc = e.sello_compare_rgba(rgbaPtr, decPtr, origRgba.length, metricsPtr);
      let mae = 0;
      let maxError = 0;
      let psnrDb = -1;
      if (cmpRc === 0) {
        const metricsView = new Float64Array(e.memory.buffer.slice(metricsPtr, metricsPtr + 24));
        mae = metricsView[0];
        maxError = metricsView[1];
        psnrDb = metricsView[2];
      }
      e.sello_free(metricsPtr, 24);
      e.sello_free(decPtr, decodedRgba.length);
      e.sello_free(rgbaPtr, origRgba.length);

      const slloBuf = slloBytes.buffer as ArrayBuffer;
      const decBuf = decodedRgba.buffer as ArrayBuffer;
      self.postMessage(
        {
          id: msg.id,
          ok: true,
          sllo: slloBuf,
          decodedRgba: decBuf,
          width: msg.width,
          height: msg.height,
          isLossy,
          encodeMs,
          decodeMs,
          mae,
          maxError,
          psnrDb,
          rawVideoBytes: origRgba.length,
          version: readVersion(e),
        },
        [slloBuf, decBuf]
      );
      return;
    }

    if (msg.type === 'decode') {
      const slloBytes = new Uint8Array(msg.sllo);
      const ptr = e.sello_alloc(slloBytes.length);
      new Uint8Array(e.memory.buffer).set(slloBytes, ptr);
      const t0 = performance.now();
      const rc = e.sello_decode(ptr, slloBytes.length);
      const decodeMs = performance.now() - t0;
      e.sello_free(ptr, slloBytes.length);

      if (rc !== 0) {
        throw new Error(readError(e));
      }

      const rgba = copyResultBytes(e);
      const buf = rgba.buffer as ArrayBuffer;
      self.postMessage(
        {
          id: msg.id,
          ok: true,
          rgba: buf,
          width: e.sello_decode_width(),
          height: e.sello_decode_height(),
          isLossy: e.sello_decode_is_lossy() === 1,
          decodeMs,
        },
        [buf]
      );
      return;
    }

    if (msg.type === 'inspect') {
      const slloBytes = new Uint8Array(msg.sllo);
      const ptr = e.sello_alloc(slloBytes.length);
      new Uint8Array(e.memory.buffer).set(slloBytes, ptr);
      const rc = e.sello_inspect(ptr, slloBytes.length);
      e.sello_free(ptr, slloBytes.length);

      if (rc !== 0) {
        throw new Error(readError(e));
      }

      const jsonBytes = copyResultBytes(e);
      const info = JSON.parse(decoder.decode(jsonBytes));
      self.postMessage({ id: msg.id, ok: true, info });
    }
  } catch (err) {
    self.postMessage({
      id: msg.id,
      ok: false,
      error: err instanceof Error ? err.message : 'No se pudo completar la operación WASM.',
    });
  }
};
