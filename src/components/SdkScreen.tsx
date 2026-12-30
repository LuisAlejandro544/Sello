import { Check, Copy, Download } from 'lucide-react';
import { useState } from 'react';
import { SDK_SNIPPETS, type SdkTabId } from '../lib/sdkSnippet';

/**
 * Pantalla del SDK web: explica cómo integrar el binario independiente
 * `sello_wasm.wasm` (166 KB, cero dependencias) en cualquier página para
 * renderizar stickers `.sllo` sin depender de servidores.
 */
export function SdkScreen() {
  const [activeTab, setActiveTab] = useState<SdkTabId>('js');
  const [copiedId, setCopiedId] = useState<SdkTabId | null>(null);

  const current = SDK_SNIPPETS.find((s) => s.id === activeTab) ?? SDK_SNIPPETS[0];

  const handleCopy = async () => {
    try {
      await navigator.clipboard.writeText(current.code);
      setCopiedId(current.id);
      window.setTimeout(() => setCopiedId(null), 2000);
    } catch {
      // Silencioso en contextos sin permiso de portapapeles
    }
  };

  return (
    <div className="screen-enter mx-auto max-w-5xl px-4 pt-8 pb-24 sm:px-6 md:pt-12 md:pb-20">
      <div className="flex flex-col gap-5 sm:flex-row sm:items-end sm:justify-between">
        <div>
          <p className="font-mono-tabular mb-2 text-xs font-semibold uppercase tracking-[0.14em] text-[#156B5E]">
            Integración web · MIT / Apache-2.0
          </p>
          <h1 className="font-display text-3xl font-bold tracking-tight text-[#181614] sm:text-4xl">
            Renderiza stickers <span className="text-[#D94826]">.sllo</span> en tu web
          </h1>
          <p className="mt-2 max-w-[62ch] text-sm leading-relaxed text-[#4C473F] sm:text-base">
            El módulo <span className="font-mono-tabular font-semibold">sello_wasm.wasm</span> no tiene importaciones externas ni requiere bundlers especiales. Cópialo a tu proyecto y úsalo con un <span className="font-mono-tabular">&lt;canvas&gt;</span> normal.
          </p>
        </div>

        <a
          href="/wasm/sello_wasm.wasm"
          download="sello_wasm.wasm"
          className="inline-flex min-h-[44px] shrink-0 items-center justify-center gap-2 rounded-xl border border-[#D8D0C2] bg-white px-4 py-2.5 text-sm font-semibold text-[#181614] transition-colors hover:bg-[#EFEAE0]"
        >
          <Download className="h-4 w-4 text-[#D94826]" aria-hidden="true" />
          <span>Descargar .wasm (166 KB)</span>
        </a>
      </div>

      {/* Pestañas de código */}
      <div className="mt-8 flex flex-wrap items-center gap-2 border-b border-[#E5DFD3] pb-3">
        {SDK_SNIPPETS.map((tab) => {
          const active = tab.id === activeTab;
          return (
            <button
              key={tab.id}
              type="button"
              onClick={() => setActiveTab(tab.id)}
              className={`min-h-[40px] rounded-xl px-4 py-2 text-sm font-medium transition-colors ${
                active
                  ? 'bg-[#181614] text-white'
                  : 'bg-[#EFEAE0] text-[#4C473F] hover:text-[#181614]'
              }`}
            >
              {tab.label}
            </button>
          );
        })}
      </div>

      <div className="mt-5 overflow-hidden rounded-2xl border border-[#2C313A] bg-[#1B1E23] text-[#EAECEF]">
        <div className="flex flex-wrap items-center justify-between gap-3 border-b border-[#2C313A] px-4 py-3 sm:px-5">
          <div>
            <p className="font-mono-tabular text-xs font-semibold text-[#F7F4EE]">
              {current.filename}
            </p>
            <p className="mt-0.5 text-xs text-[#9BA3AF]">{current.description}</p>
          </div>
          <button
            type="button"
            onClick={() => void handleCopy()}
            className="inline-flex min-h-[38px] items-center gap-1.5 rounded-lg border border-[#3B424E] bg-[#252930] px-3 py-1.5 text-xs font-semibold text-[#F7F4EE] transition-colors hover:bg-[#313640]"
          >
            {copiedId === current.id ? (
              <>
                <Check className="h-3.5 w-3.5 text-[#5BD6BE]" aria-hidden="true" />
                <span>Copiado</span>
              </>
            ) : (
              <>
                <Copy className="h-3.5 w-3.5" aria-hidden="true" />
                <span>Copiar código</span>
              </>
            )}
          </button>
        </div>
        <pre className="font-mono-tabular overflow-x-auto p-4 text-[12.5px] leading-relaxed text-[#E3E7EE] sm:p-5">
          <code>{current.code}</code>
        </pre>
      </div>

      {/* Contrato binario resumido */}
      <section className="mt-10 grid gap-6 border-t border-[#E5DFD3] pt-8 sm:grid-cols-2">
        <div>
          <h2 className="font-display text-lg font-bold text-[#181614]">
            Funciones exportadas por el binario
          </h2>
          <ul className="mt-3 space-y-2 text-sm text-[#4C473F]">
            <li><span className="font-mono-tabular font-semibold text-[#181614]">sello_encode_image</span> — Convierte RGBA8 a `.sllo` (`DCT v3` o lossless).</li>
            <li><span className="font-mono-tabular font-semibold text-[#181614]">sello_decode</span> — Extrae el fotograma RGBA8 desde bytes `.sllo`.</li>
            <li><span className="font-mono-tabular font-semibold text-[#181614]">sello_inspect</span> — Devuelve JSON con dimensiones, flags y validación CRC32.</li>
            <li><span className="font-mono-tabular font-semibold text-[#181614]">sello_compare_rgba</span> — Calcula MAE, error pico y PSNR exacto en Rust.</li>
          </ul>
        </div>
        <div>
          <h2 className="font-display text-lg font-bold text-[#181614]">
            Por qué esto evita depender de servidores
          </h2>
          <p className="mt-3 text-sm leading-relaxed text-[#4C473F]">
            Cada página que quiera soportar stickers de Sello solo sirve este archivo estático desde su CDN o carpeta pública. La decodificación corre en el dispositivo de cada lector, con el mismo resultado matemático en 32 y 64 bits.
          </p>
        </div>
      </section>
    </div>
  );
}
