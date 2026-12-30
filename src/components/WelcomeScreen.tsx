import { ArrowRight, Code2, Cpu, HardDrive, ShieldCheck } from 'lucide-react';
import { HERO_IMAGE_URL } from '../lib/sampleAssets';
import { SCREAM_BENCHMARK_ROWS } from '../lib/stickerMath';
import { PWAInstallButton } from './PWAInstallButton';
import type { ScreenId } from './Header';

interface WelcomeScreenProps {
  onNavigate: (screen: ScreenId) => void;
}

/**
 * Pantalla de bienvenida que explica qué es Sello (`.sllo`), por qué corre
 * 100% local mediante Rust + WebAssembly y presenta resultados reales medidos
 * antes de llevar al usuario al estudio de stickers.
 */
export function WelcomeScreen({ onNavigate }: WelcomeScreenProps) {
  return (
    <div className="screen-enter mx-auto max-w-6xl px-4 pt-8 pb-24 sm:px-6 md:pt-14 md:pb-20">
      {/* Hero editorial asimétrico */}
      <section className="grid items-center gap-8 lg:grid-cols-12 lg:gap-12">
        <div className="lg:col-span-6">
          <p className="font-mono-tabular mb-3 text-xs font-semibold uppercase tracking-[0.14em] text-[#156B5E]">
            Formato propio · Rust + WebAssembly
          </p>
          <h1
            className="font-display font-bold tracking-[-0.03em] text-[#181614] leading-[1.06]"
            style={{ fontSize: 'clamp(2.2rem, 4.4vw, 3.6rem)' }}
          >
            Crea stickers <span className="text-[#D94826]">.sllo</span> sin subir tus fotos a ningún servidor.
          </h1>
          <p className="mt-5 max-w-[54ch] text-base leading-relaxed text-[#4C473F] sm:text-lg">
            Sello es un formato abierto e independiente hecho en Rust con matemática entera determinista.
            En esta web puedes diseñar stickers de imagen con texto y comprimirlos directamente en tu teléfono o PC usando WebAssembly.
          </p>

          <div className="mt-7 flex flex-wrap items-center gap-3">
            <button
              type="button"
              onClick={() => onNavigate('studio')}
              className="inline-flex min-h-[48px] items-center justify-center gap-2 rounded-xl bg-[#D94826] px-6 py-3 text-base font-semibold text-white transition-colors hover:bg-[#BF3B1C] focus-visible:outline-2 focus-visible:outline-offset-2 focus-visible:outline-[#D94826]"
            >
              <span>Entrar al estudio</span>
              <ArrowRight className="h-4 w-4" aria-hidden="true" />
            </button>
            <PWAInstallButton className="min-h-[48px] px-5 text-base" />
            <button
              type="button"
              onClick={() => onNavigate('sdk')}
              className="inline-flex min-h-[48px] items-center justify-center gap-1.5 rounded-xl px-4 py-3 text-sm font-semibold text-[#181614] underline-offset-4 transition-colors hover:bg-[#EFEAE0] hover:underline focus-visible:outline-2 focus-visible:outline-offset-2 focus-visible:outline-[#D94826]"
            >
              <Code2 className="h-4 w-4 text-[#5E584E]" aria-hidden="true" />
              <span>Ver SDK web</span>
            </button>
          </div>
        </div>

        <div className="lg:col-span-6">
          <div className="overflow-hidden rounded-3xl border border-[#E5DFD3] bg-[#EFEAE0]">
            <img
              src={HERO_IMAGE_URL}
              alt="Muestrario colorido de stickers geométricos sobre una mesa cálida"
              className="aspect-[16/10] w-full object-cover"
              loading="eager"
            />
          </div>
          <p className="mt-3 text-xs text-[#5E584E]">
            Núcleo binario real de <span className="font-mono-tabular font-semibold text-[#181614]">166 KB</span> (.wasm) · Funciona incluso sin conexión tras cargar una vez.
          </p>
        </div>
      </section>

      {/* Tres principios clave en diseño abierto con líneas divisorias */}
      <section className="mt-16 border-t border-[#E5DFD3] pt-10 md:mt-20">
        <div className="grid gap-8 md:grid-cols-3 md:gap-10">
          <div>
            <div className="mb-3 flex items-center gap-2.5 text-[#D94826]">
              <Cpu className="h-5 w-5" aria-hidden="true" />
              <span className="font-mono-tabular text-xs font-semibold tracking-wider text-[#5E584E]">
                01
              </span>
            </div>
            <h2 className="font-display text-xl font-bold text-[#181614]">
              100% en tu dispositivo
            </h2>
            <p className="mt-2 text-sm leading-relaxed text-[#4C473F]">
              No hay Cloudflare Workers, colas remotas ni cuentas. El motor Rust compila tu archivo <span className="font-mono-tabular">.sllo</span> dentro de un Web Worker en tu propio navegador.
            </p>
          </div>

          <div>
            <div className="mb-3 flex items-center gap-2.5 text-[#156B5E]">
              <ShieldCheck className="h-5 w-5" aria-hidden="true" />
              <span className="font-mono-tabular text-xs font-semibold tracking-wider text-[#5E584E]">
                02
              </span>
            </div>
            <h2 className="font-display text-xl font-bold text-[#181614]">
              Motor propio verificable
            </h2>
            <p className="mt-2 text-sm leading-relaxed text-[#4C473F]">
              Usa <span className="font-mono-tabular">YCoCg-R + DCT 8×8 v3</span>, entropía <span className="font-mono-tabular">rANS</span> multicontexto y sumas <span className="font-mono-tabular">CRC32</span>. Sin WebP, VP9 ni H.264 ocultos dentro del archivo.
            </p>
          </div>

          <div>
            <div className="mb-3 flex items-center gap-2.5 text-[#181614]">
              <HardDrive className="h-5 w-5" aria-hidden="true" />
              <span className="font-mono-tabular text-xs font-semibold tracking-wider text-[#5E584E]">
                03
              </span>
            </div>
            <h2 className="font-display text-xl font-bold text-[#181614]">
              Biblioteca local y SDK
            </h2>
            <p className="mt-2 text-sm leading-relaxed text-[#4C473F]">
              Guarda tus creaciones en <span className="font-mono-tabular">IndexedDB</span> y descarga cada <span className="font-mono-tabular">.sllo</span>. Además incluimos código listo para renderizarlos en cualquier web externa.
            </p>
          </div>
        </div>
      </section>

      {/* Tabla honesta de resultados medidos */}
      <section className="mt-16 border-t border-[#E5DFD3] pt-10 md:mt-20">
        <div className="flex flex-col gap-2 sm:flex-row sm:items-end sm:justify-between">
          <div>
            <h2 className="font-display text-2xl font-bold tracking-tight text-[#181614] sm:text-3xl">
              Resultados reales del motor de imagen
            </h2>
            <p className="mt-1.5 max-w-[65ch] text-sm text-[#4C473F]">
              Medición justa sobre la pintura <em>El Grito</em> (512×512) con el núcleo puro en Rust 1.101.0 (sin FFmpeg) frente a FFmpeg 4.4.2.
            </p>
          </div>
        </div>

        <div className="mt-6 overflow-x-auto rounded-2xl border border-[#E5DFD3] bg-white">
          <table className="w-full min-w-[620px] border-collapse text-left text-sm">
            <thead>
              <tr className="border-b border-[#E5DFD3] bg-[#F3EFE7] text-xs font-semibold uppercase tracking-wide text-[#5E584E]">
                <th className="px-4 py-3">Formato</th>
                <th className="px-4 py-3">Modo</th>
                <th className="px-4 py-3 text-right">Peso</th>
                <th className="px-4 py-3 text-right">PSNR</th>
                <th className="px-4 py-3 text-right">Error máx.</th>
                <th className="px-4 py-3">Lectura</th>
              </tr>
            </thead>
            <tbody className="divide-y divide-[#ECE7DC]">
              {SCREAM_BENCHMARK_ROWS.map((row) => (
                <tr
                  key={`${row.format}-${row.mode}`}
                  className={row.highlight ? 'bg-[#FDF6F3]' : 'bg-white'}
                >
                  <td className="px-4 py-3 font-semibold text-[#181614] whitespace-nowrap">
                    {row.format}
                  </td>
                  <td className="px-4 py-3 text-[#4C473F] whitespace-nowrap">{row.mode}</td>
                  <td className="font-mono-tabular px-4 py-3 text-right font-semibold text-[#181614] whitespace-nowrap">
                    {row.sizeKb}
                  </td>
                  <td className="font-mono-tabular px-4 py-3 text-right text-[#156B5E] whitespace-nowrap">
                    {row.psnr}
                  </td>
                  <td className="font-mono-tabular px-4 py-3 text-right text-[#4C473F] whitespace-nowrap">
                    {row.maxError}
                  </td>
                  <td className="px-4 py-3 text-xs text-[#5E584E]">{row.note}</td>
                </tr>
              ))}
            </tbody>
          </table>
        </div>
        <p className="mt-3 text-xs leading-relaxed text-[#5E584E]">
          Nota transparente: en esta primera etapa el estudio web solo habilita stickers de <strong>imagen fija con texto</strong>, que es la parte ya pulida. Los stickers animados con audio y la app Android nativa siguen en desarrollo.
        </p>
      </section>

      {/* Cierre con acción directa */}
      <section className="mt-14 flex flex-col items-start justify-between gap-5 rounded-3xl border border-[#E5DFD3] bg-white p-6 sm:flex-row sm:items-center sm:p-8">
        <div>
          <h2 className="font-display text-2xl font-bold text-[#181614]">
            Pruébalo ahora con tus propias fotos
          </h2>
          <p className="mt-1 text-sm text-[#4C473F]">
            Sube una imagen o usa las muestras incluidas, añade texto y compara el original contra el archivo <span className="font-mono-tabular">.sllo</span> real.
          </p>
        </div>
        <button
          type="button"
          onClick={() => onNavigate('studio')}
          className="inline-flex min-h-[48px] shrink-0 items-center justify-center gap-2 rounded-xl bg-[#D94826] px-6 py-3 text-sm font-semibold text-white transition-colors hover:bg-[#BF3B1C] focus-visible:outline-2 focus-visible:outline-offset-2 focus-visible:outline-[#D94826]"
        >
          <span>Abrir estudio</span>
          <ArrowRight className="h-4 w-4" aria-hidden="true" />
        </button>
      </section>
    </div>
  );
}
