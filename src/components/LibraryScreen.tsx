import {
  AlertCircle,
  Download,
  Eye,
  FileUp,
  FolderOpen,
  Trash2,
  X,
} from 'lucide-react';
import { useEffect, useRef, useState, type ChangeEvent } from 'react';
import {
  decodeSelloBytes,
  inspectSelloBytes,
  type SelloInspectInfo,
} from '../lib/selloClient';
import {
  deleteSticker,
  listStickers,
  type StoredSticker,
} from '../lib/slloStorage';
import { formatBytes, formatPsnr, sanitizeSlloFilename } from '../lib/stickerMath';

interface StickerThumbProps {
  bytes: ArrayBuffer;
  label: string;
}

/**
 * Decodifica en tiempo real los bytes `.sllo` guardados en `IndexedDB`
 * usando el Web Worker WASM y los dibuja en un `<canvas>` miniatura.
 */
function SelloThumb({ bytes, label }: StickerThumbProps) {
  const canvasRef = useRef<HTMLCanvasElement | null>(null);
  const [failed, setFailed] = useState(false);

  useEffect(() => {
    let active = true;
    decodeSelloBytes(bytes)
      .then((res) => {
        if (!active || !canvasRef.current) return;
        const canvas = canvasRef.current;
        canvas.width = res.width;
        canvas.height = res.height;
        const ctx = canvas.getContext('2d');
        if (!ctx) return;
        ctx.putImageData(
          new ImageData(new Uint8ClampedArray(res.rgba), res.width, res.height),
          0,
          0
        );
      })
      .catch(() => {
        if (active) setFailed(true);
      });
    return () => {
      active = false;
    };
  }, [bytes]);

  if (failed) {
    return (
      <div className="flex h-full w-full items-center justify-center bg-[#EFEAE0] text-xs text-[#5E584E]">
        Error WASM
      </div>
    );
  }

  return (
    <canvas
      ref={canvasRef}
      aria-label={`Vista previa de ${label}`}
      className="h-full w-full object-contain"
    />
  );
}

interface LibraryScreenProps {
  refreshSignal: number;
  onLibraryChanged: () => void;
  onGoToStudio: () => void;
}

interface InspectedItem {
  name: string;
  bytes: ArrayBuffer;
  info: SelloInspectInfo;
  psnrDb?: number;
}

/**
 * Biblioteca local persistente (`IndexedDB`) + inspector de archivos `.sllo` externos.
 * Cada vista previa se decodifica realmente con el motor Rust en WebAssembly.
 */
export function LibraryScreen({
  refreshSignal,
  onLibraryChanged,
  onGoToStudio,
}: LibraryScreenProps) {
  const [items, setItems] = useState<StoredSticker[]>([]);
  const [loading, setLoading] = useState(true);
  const [error, setError] = useState<string | null>(null);
  const [inspected, setInspected] = useState<InspectedItem | null>(null);
  const fileInputRef = useRef<HTMLInputElement | null>(null);

  const loadItems = async () => {
    setLoading(true);
    setError(null);
    try {
      const rows = await listStickers();
      setItems(rows);
    } catch (err) {
      setError(
        err instanceof Error ? err.message : 'No se pudo cargar la biblioteca local.'
      );
    } finally {
      setLoading(false);
    }
  };

  useEffect(() => {
    void loadItems();
  }, [refreshSignal]);

  const handleDelete = async (id: string) => {
    try {
      await deleteSticker(id);
      setItems((prev) => prev.filter((item) => item.id !== id));
      onLibraryChanged();
    } catch (err) {
      setError(err instanceof Error ? err.message : 'No se pudo eliminar el archivo.');
    }
  };

  const handleDownload = (name: string, bytes: ArrayBuffer) => {
    const blob = new Blob([bytes], { type: 'application/octet-stream' });
    const url = URL.createObjectURL(blob);
    const link = document.createElement('a');
    link.href = url;
    link.download = sanitizeSlloFilename(name);
    document.body.appendChild(link);
    link.click();
    link.remove();
    URL.revokeObjectURL(url);
  };

  const handleInspect = async (name: string, bytes: ArrayBuffer, psnrDb?: number) => {
    setError(null);
    try {
      const info = await inspectSelloBytes(bytes);
      setInspected({ name, bytes, info, psnrDb });
    } catch (err) {
      setError(
        err instanceof Error ? err.message : 'El archivo .sllo no superó la validación CRC32.'
      );
    }
  };

  const handleOpenExternalSllo = async (event: ChangeEvent<HTMLInputElement>) => {
    const file = event.target.files?.[0];
    if (!file) return;
    try {
      const buffer = await file.arrayBuffer();
      await handleInspect(file.name.replace(/\.sllo$/i, ''), buffer);
    } catch (err) {
      setError(err instanceof Error ? err.message : 'No se pudo leer el archivo seleccionado.');
    } finally {
      event.target.value = '';
    }
  };

  return (
    <div className="screen-enter mx-auto max-w-6xl px-4 pt-8 pb-24 sm:px-6 md:pt-12 md:pb-20">
      <div className="flex flex-col gap-4 sm:flex-row sm:items-end sm:justify-between">
        <div>
          <h1 className="font-display text-3xl font-bold tracking-tight text-[#181614]">
            Biblioteca local
          </h1>
          <p className="mt-1 text-sm text-[#5E584E]">
            Tus archivos <span className="font-mono-tabular">.sllo</span> guardados en este dispositivo con <span className="font-mono-tabular">IndexedDB</span>.
          </p>
        </div>

        <div>
          <input
            ref={fileInputRef}
            type="file"
            accept=".sllo,application/octet-stream"
            onChange={(e) => void handleOpenExternalSllo(e)}
            className="hidden"
          />
          <button
            type="button"
            onClick={() => fileInputRef.current?.click()}
            className="inline-flex min-h-[44px] items-center justify-center gap-2 rounded-xl border border-[#D8D0C2] bg-white px-4 py-2 text-sm font-semibold text-[#181614] transition-colors hover:bg-[#EFEAE0]"
          >
            <FileUp className="h-4 w-4 text-[#D94826]" aria-hidden="true" />
            <span>Inspeccionar .sllo externo</span>
          </button>
        </div>
      </div>

      {error && (
        <div
          role="alert"
          className="mt-6 flex items-center gap-2.5 rounded-2xl border border-[#F2C6C2] bg-[#FEF3F2] p-4 text-sm text-[#912018]"
        >
          <AlertCircle className="h-4 w-4 shrink-0" aria-hidden="true" />
          <span>{error}</span>
        </div>
      )}

      {loading ? (
        <p className="mt-10 text-sm text-[#5E584E]">Cargando biblioteca local...</p>
      ) : items.length === 0 ? (
        <div className="mt-10 flex flex-col items-center justify-center rounded-3xl border border-dashed border-[#D8D0C2] bg-white px-6 py-16 text-center">
          <FolderOpen className="h-10 w-10 text-[#A89E8E]" aria-hidden="true" />
          <h2 className="font-display mt-4 text-xl font-bold text-[#181614]">
            Aún no hay stickers guardados
          </h2>
          <p className="mt-2 max-w-[44ch] text-sm text-[#5E584E]">
            Crea un sticker en el estudio, codifícalo a <span className="font-mono-tabular">.sllo</span> y pulsa <strong>Guardar local</strong> para tenerlo siempre disponible sin conexión.
          </p>
          <button
            type="button"
            onClick={onGoToStudio}
            className="mt-6 inline-flex min-h-[46px] items-center justify-center rounded-xl bg-[#D94826] px-6 py-2.5 text-sm font-semibold text-white transition-colors hover:bg-[#BF3B1C]"
          >
            Ir al estudio
          </button>
        </div>
      ) : (
        <div className="mt-8 grid gap-5 sm:grid-cols-2 lg:grid-cols-3">
          {items.map((item) => (
            <article
              key={item.id}
              className="flex flex-col overflow-hidden rounded-2xl border border-[#E5DFD3] bg-white"
            >
              <div className="bg-checkerboard aspect-square w-full overflow-hidden border-b border-[#ECE7DC]">
                <SelloThumb bytes={item.bytes} label={item.name} />
              </div>
              <div className="flex flex-1 flex-col p-4">
                <h2 className="truncate font-semibold text-[#181614]">{item.name}</h2>
                <p className="font-mono-tabular mt-1 text-xs text-[#5E584E]">
                  {formatBytes(item.totalBytes)} · {item.width}×{item.height} ·{' '}
                  {item.isLossy ? `DCT v3` : 'Lossless'}
                </p>

                <div className="mt-4 flex items-center gap-2 pt-2">
                  <button
                    type="button"
                    onClick={() => void handleInspect(item.name, item.bytes, item.psnrDb)}
                    aria-label={`Inspeccionar ${item.name}`}
                    className="inline-flex min-h-[42px] flex-1 items-center justify-center gap-1.5 rounded-xl border border-[#E5DFD3] bg-[#FAF8F4] px-3 text-xs font-semibold text-[#181614] transition-colors hover:bg-[#EFEAE0]"
                  >
                    <Eye className="h-3.5 w-3.5" aria-hidden="true" />
                    <span>Ver</span>
                  </button>
                  <button
                    type="button"
                    onClick={() => handleDownload(item.name, item.bytes)}
                    aria-label={`Descargar ${item.name}`}
                    className="inline-flex min-h-[42px] min-w-[42px] items-center justify-center rounded-xl bg-[#181614] text-white transition-colors hover:bg-[#2F2B27]"
                  >
                    <Download className="h-4 w-4" aria-hidden="true" />
                  </button>
                  <button
                    type="button"
                    onClick={() => void handleDelete(item.id)}
                    aria-label={`Eliminar ${item.name}`}
                    className="inline-flex min-h-[42px] min-w-[42px] items-center justify-center rounded-xl border border-[#E5DFD3] text-[#912018] transition-colors hover:bg-[#FEF3F2]"
                  >
                    <Trash2 className="h-4 w-4" aria-hidden="true" />
                  </button>
                </div>
              </div>
            </article>
          ))}
        </div>
      )}

      {/* Modal de inspección estructural del archivo .sllo */}
      {inspected && (
        <div
          role="dialog"
          aria-modal="true"
          aria-label={`Detalles de ${inspected.name}`}
          className="fixed inset-0 z-50 flex items-center justify-center bg-black/50 p-4 backdrop-blur-xs"
          onClick={() => setInspected(null)}
        >
          <div
            className="w-full max-w-lg overflow-hidden rounded-3xl border border-[#E5DFD3] bg-white shadow-xl"
            onClick={(e) => e.stopPropagation()}
          >
            <div className="flex items-center justify-between border-b border-[#ECE7DC] px-5 py-4">
              <h3 className="font-display truncate pr-4 text-lg font-bold text-[#181614]">
                {inspected.name}
              </h3>
              <button
                type="button"
                onClick={() => setInspected(null)}
                aria-label="Cerrar inspector"
                className="flex min-h-[40px] min-w-[40px] items-center justify-center rounded-xl text-[#5E584E] hover:bg-[#EFEAE0]"
              >
                <X className="h-5 w-5" aria-hidden="true" />
              </button>
            </div>
            <div className="p-5">
              <div className="bg-checkerboard mx-auto aspect-square max-h-[260px] overflow-hidden rounded-2xl border border-[#E5DFD3] p-2">
                <SelloThumb bytes={inspected.bytes} label={inspected.name} />
              </div>

              <dl className="mt-5 grid grid-cols-2 gap-x-4 gap-y-3 text-sm">
                <div>
                  <dt className="text-xs text-[#5E584E]">Peso total</dt>
                  <dd className="font-mono-tabular font-semibold text-[#181614]">
                    {formatBytes(inspected.info.totalBytes)}
                  </dd>
                </div>
                <div>
                  <dt className="text-xs text-[#5E584E]">Dimensiones</dt>
                  <dd className="font-mono-tabular font-semibold text-[#181614]">
                    {inspected.info.width}×{inspected.info.height}
                  </dd>
                </div>
                <div>
                  <dt className="text-xs text-[#5E584E]">Modo</dt>
                  <dd className="font-semibold text-[#181614]">
                    {inspected.info.isLossy ? 'DCT 8×8 v3 (lossy)' : 'Lossless exacto'}
                  </dd>
                </div>
                <div>
                  <dt className="text-xs text-[#5E584E]">Integridad CRC32</dt>
                  <dd className="font-semibold text-[#156B5E]">
                    {inspected.info.crcOk ? 'Válida' : 'Error'}
                  </dd>
                </div>
                {inspected.psnrDb !== undefined && (
                  <div>
                    <dt className="text-xs text-[#5E584E]">Fidelidad PSNR</dt>
                    <dd className="font-mono-tabular font-semibold text-[#181614]">
                      {formatPsnr(inspected.psnrDb)}
                    </dd>
                  </div>
                )}
                <div>
                  <dt className="text-xs text-[#5E584E]">Clean-alpha</dt>
                  <dd className="font-semibold text-[#181614]">
                    {inspected.info.cleanAlpha ? 'Activado' : 'No'}
                  </dd>
                </div>
              </dl>

              <button
                type="button"
                onClick={() => handleDownload(inspected.name, inspected.bytes)}
                className="mt-6 flex min-h-[46px] w-full items-center justify-center gap-2 rounded-xl bg-[#D94826] px-4 text-sm font-semibold text-white hover:bg-[#BF3B1C]"
              >
                <Download className="h-4 w-4" aria-hidden="true" />
                <span>Descargar .sllo</span>
              </button>
            </div>
          </div>
        </div>
      )}
    </div>
  );
}
