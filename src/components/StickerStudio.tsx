import {
  Check,
  Download,
  ImagePlus,
  Loader2,
  Save,
  Sparkles,
  Type,
  SlidersHorizontal,
  AlertCircle,
} from 'lucide-react';
import { useEffect, useRef, useState, type ChangeEvent } from 'react';
import { SAMPLE_PRESETS } from '../lib/sampleAssets';
import { encodeImageToSello, type EncodeStickerResult } from '../lib/selloClient';
import { saveSticker } from '../lib/slloStorage';
import {
  computeCaptionStartY,
  computeImageDrawRect,
  computeSavingsPercent,
  describeQuality,
  formatBytes,
  formatPsnr,
  formatRatio,
  sanitizeSlloFilename,
  wrapCaptionLines,
  type FitMode,
  type TextAlignPosition,
} from '../lib/stickerMath';

type StudioTab = 'image' | 'text' | 'export';
type BackdropMode = 'checker' | 'dark' | 'light';
type PreviewMode = 'original' | 'decoded';

const TEXT_COLORS = ['#FFFFFF', '#FDE047', '#181614', '#FF6B4A', '#5EEAD4'];
const STROKE_COLORS = ['#181614', '#FFFFFF', '#7F1D1D', '#0F766E'];
const SIZES = [256, 512, 1024] as const;

interface StickerStudioProps {
  onLibraryChanged: () => void;
}

/**
 * Estudio de stickers de imagen con texto:
 * Compone la imagen y tipografía en HTML5 Canvas, envía el buffer RGBA8 al
 * Web Worker con Rust WebAssembly (`sello_wasm.wasm`), decodifica el `.sllo`
 * resultante para comparar visualmente y permite guardarlo en IndexedDB o descargarlo.
 */
export function StickerStudio({ onLibraryChanged }: StickerStudioProps) {
  const [activeTab, setActiveTab] = useState<StudioTab>('image');
  const [backdrop, setBackdrop] = useState<BackdropMode>('checker');
  const [previewMode, setPreviewMode] = useState<PreviewMode>('original');

  // Estado de imagen
  const [selectedPresetId, setSelectedPresetId] = useState<string>(SAMPLE_PRESETS[0].id);
  const [imageSrc, setImageSrc] = useState<string>(SAMPLE_PRESETS[0].imageUrl);
  const [imageObj, setImageObj] = useState<HTMLImageElement | null>(null);
  const [imageError, setImageError] = useState<string | null>(null);
  const [outputSize, setOutputSize] = useState<(typeof SIZES)[number]>(512);
  const [fitMode, setFitMode] = useState<FitMode>('cover');
  const [circleCutout, setCircleCutout] = useState<boolean>(SAMPLE_PRESETS[0].defaultCircleCutout);

  // Estado de texto
  const [caption, setCaption] = useState<string>(SAMPLE_PRESETS[0].defaultCaption);
  const [textPosition, setTextPosition] = useState<TextAlignPosition>(
    SAMPLE_PRESETS[0].captionPosition
  );
  const [fontSizePct, setFontSizePct] = useState<number>(11);
  const [textColor, setTextColor] = useState<string>('#FFFFFF');
  const [strokeColor, setStrokeColor] = useState<string>('#181614');
  const [strokeWidth, setStrokeWidth] = useState<number>(10);
  const [dropShadow, setDropShadow] = useState<boolean>(true);

  // Estado de exportación .sllo
  const [lossless, setLossless] = useState<boolean>(false);
  const [quality, setQuality] = useState<number>(85);
  const [cleanAlpha, setCleanAlpha] = useState<boolean>(true);
  const [stickerName, setStickerName] = useState<string>('');

  // Estado de codificación real en Web Worker
  const [isEncoding, setIsEncoding] = useState<boolean>(false);
  const [encodeError, setEncodeError] = useState<string | null>(null);
  const [result, setResult] = useState<EncodeStickerResult | null>(null);
  const [savedNotice, setSavedNotice] = useState<boolean>(false);

  const originalCanvasRef = useRef<HTMLCanvasElement | null>(null);
  const decodedCanvasRef = useRef<HTMLCanvasElement | null>(null);
  const fileInputRef = useRef<HTMLInputElement | null>(null);
  const uploadObjectUrlRef = useRef<string | null>(null);

  // Carga la imagen actual de forma segura
  useEffect(() => {
    let active = true;
    setImageError(null);
    const img = new Image();
    img.crossOrigin = 'anonymous';
    img.onload = () => {
      if (active) setImageObj(img);
    };
    img.onerror = () => {
      if (active) {
        setImageObj(null);
        setImageError('No se pudo cargar la imagen seleccionada. Prueba con otro archivo.');
      }
    };
    img.src = imageSrc;
    return () => {
      active = false;
    };
  }, [imageSrc]);

  // Libera ObjectURL temporales creados al subir fotos del usuario
  useEffect(() => {
    return () => {
      if (uploadObjectUrlRef.current) {
        URL.revokeObjectURL(uploadObjectUrlRef.current);
      }
    };
  }, []);

  // Redibuja el lienzo original cada vez que cambia imagen, encuadre, texto o tamaño
  useEffect(() => {
    const canvas = originalCanvasRef.current;
    if (!canvas) return;
    canvas.width = outputSize;
    canvas.height = outputSize;
    const ctx = canvas.getContext('2d', { willReadFrequently: true });
    if (!ctx) return;

    ctx.clearRect(0, 0, outputSize, outputSize);
    ctx.save();

    if (circleCutout) {
      const radius = outputSize * 0.47;
      ctx.beginPath();
      ctx.arc(outputSize / 2, outputSize / 2, radius, 0, Math.PI * 2);
      ctx.closePath();
      ctx.clip();
    }

    if (imageObj) {
      const rect = computeImageDrawRect(
        imageObj.naturalWidth || imageObj.width,
        imageObj.naturalHeight || imageObj.height,
        outputSize,
        fitMode
      );
      ctx.imageSmoothingEnabled = true;
      ctx.imageSmoothingQuality = 'high';
      ctx.drawImage(imageObj, rect.dx, rect.dy, rect.dw, rect.dh);
    } else {
      ctx.fillStyle = '#E5DFD3';
      ctx.fillRect(0, 0, outputSize, outputSize);
    }

    ctx.restore();

    // Borde sutil blanco cuando el usuario activa recorte circular tipo sticker
    if (circleCutout) {
      ctx.save();
      ctx.strokeStyle = 'rgba(255,255,255,0.94)';
      ctx.lineWidth = Math.max(3, outputSize * 0.015);
      ctx.beginPath();
      ctx.arc(outputSize / 2, outputSize / 2, outputSize * 0.47, 0, Math.PI * 2);
      ctx.stroke();
      ctx.restore();
    }

    // Dibuja texto nítido con contorno y sombra opcional
    const trimmed = caption.trim();
    if (trimmed) {
      const pxSize = Math.round((outputSize * fontSizePct) / 100);
      const lineHeight = pxSize * 1.14;
      const maxWidth = outputSize * (circleCutout ? 0.72 : 0.88);
      ctx.font = `800 ${pxSize}px "Bricolage Grotesque", system-ui, sans-serif`;
      ctx.textAlign = 'center';
      ctx.textBaseline = 'middle';
      ctx.lineJoin = 'round';
      ctx.miterLimit = 2;

      const lines = wrapCaptionLines(trimmed, maxWidth, (text) => ctx.measureText(text).width);
      const startY = computeCaptionStartY(
        outputSize,
        lines.length,
        lineHeight,
        textPosition,
        circleCutout ? 0.14 : 0.075
      );

      if (dropShadow) {
        ctx.shadowColor = 'rgba(0, 0, 0, 0.38)';
        ctx.shadowBlur = Math.max(3, outputSize * 0.014);
        ctx.shadowOffsetY = Math.max(2, outputSize * 0.008);
      }

      const scaledStroke = Math.round((strokeWidth / 100) * pxSize * 1.9);
      lines.forEach((line, idx) => {
        const y = startY + idx * lineHeight;
        if (scaledStroke > 0) {
          ctx.strokeStyle = strokeColor;
          ctx.lineWidth = scaledStroke;
          ctx.strokeText(line, outputSize / 2, y);
        }
        ctx.fillStyle = textColor;
        ctx.fillText(line, outputSize / 2, y);
      });

      ctx.shadowColor = 'transparent';
    }
  }, [
    imageObj,
    outputSize,
    fitMode,
    circleCutout,
    caption,
    textPosition,
    fontSizePct,
    textColor,
    strokeColor,
    strokeWidth,
    dropShadow,
  ]);

  // Pinta los píxeles reales decodificados desde `.sllo` cuando existe un resultado
  useEffect(() => {
    if (!result || !decodedCanvasRef.current) return;
    const canvas = decodedCanvasRef.current;
    canvas.width = result.width;
    canvas.height = result.height;
    const ctx = canvas.getContext('2d');
    if (!ctx) return;
    const imgData = new ImageData(
      new Uint8ClampedArray(result.decodedRgba),
      result.width,
      result.height
    );
    ctx.putImageData(imgData, 0, 0);
  }, [result, previewMode]);

  const handleSelectPreset = (presetId: string) => {
    const preset = SAMPLE_PRESETS.find((p) => p.id === presetId);
    if (!preset) return;
    setSelectedPresetId(preset.id);
    setImageSrc(preset.imageUrl);
    setCaption(preset.defaultCaption);
    setCircleCutout(preset.defaultCircleCutout);
    setTextPosition(preset.captionPosition);
    setResult(null);
    setPreviewMode('original');
    setSavedNotice(false);
    setEncodeError(null);
  };

  const handleUploadFile = (event: ChangeEvent<HTMLInputElement>) => {
    const file = event.target.files?.[0];
    if (!file) return;
    if (!file.type.startsWith('image/')) {
      setImageError('El archivo seleccionado no parece ser una imagen.');
      return;
    }
    if (uploadObjectUrlRef.current) {
      URL.revokeObjectURL(uploadObjectUrlRef.current);
    }
    const url = URL.createObjectURL(file);
    uploadObjectUrlRef.current = url;
    setSelectedPresetId('custom');
    setImageSrc(url);
    setStickerName(file.name.replace(/\.[^.]+$/, ''));
    setResult(null);
    setPreviewMode('original');
    setSavedNotice(false);
    setEncodeError(null);
    event.target.value = '';
  };

  const handleEncode = async () => {
    const canvas = originalCanvasRef.current;
    if (!canvas) return;
    const ctx = canvas.getContext('2d', { willReadFrequently: true });
    if (!ctx) return;

    setIsEncoding(true);
    setEncodeError(null);
    setSavedNotice(false);

    try {
      const imageData = ctx.getImageData(0, 0, outputSize, outputSize);
      const encoded = await encodeImageToSello({
        rgba: imageData.data,
        width: outputSize,
        height: outputSize,
        quality,
        lossless,
        cleanAlpha,
      });
      setResult(encoded);
      setPreviewMode('decoded');
    } catch (err) {
      setEncodeError(
        err instanceof Error ? err.message : 'No se pudo codificar el sticker a .sllo.'
      );
    } finally {
      setIsEncoding(false);
    }
  };

  const handleDownload = () => {
    if (!result) return;
    const filename = sanitizeSlloFilename(stickerName || caption || 'sticker-sello');
    const blob = new Blob([result.sllo], { type: 'application/octet-stream' });
    const url = URL.createObjectURL(blob);
    const link = document.createElement('a');
    link.href = url;
    link.download = filename;
    document.body.appendChild(link);
    link.click();
    link.remove();
    URL.revokeObjectURL(url);
  };

  const handleSaveToLibrary = async () => {
    if (!result) return;
    try {
      const displayName = (stickerName || caption || 'Sticker sin título').trim().slice(0, 48);
      await saveSticker({
        id: `${Date.now()}-${Math.random().toString(36).slice(2, 8)}`,
        name: displayName,
        caption: caption.trim(),
        width: result.width,
        height: result.height,
        totalBytes: result.sllo.byteLength,
        rawVideoBytes: result.rawVideoBytes,
        isLossy: result.isLossy,
        quality: lossless ? null : quality,
        cleanAlpha,
        psnrDb: result.psnrDb,
        maxError: result.maxError,
        createdAt: Date.now(),
        bytes: result.sllo.slice(0),
      });
      setSavedNotice(true);
      onLibraryChanged();
    } catch (err) {
      setEncodeError(
        err instanceof Error ? err.message : 'No se pudo guardar el sticker en IndexedDB.'
      );
    }
  };

  const backdropClass =
    backdrop === 'checker'
      ? 'bg-checkerboard'
      : backdrop === 'dark'
        ? 'bg-[#181614]'
        : 'bg-white';

  const savingsPct = result
    ? computeSavingsPercent(result.rawVideoBytes, result.sllo.byteLength)
    : 0;

  return (
    <div className="screen-enter mx-auto max-w-6xl px-4 pt-6 pb-24 sm:px-6 md:pt-10 md:pb-20">
      <div className="mb-6 flex flex-col gap-1 sm:flex-row sm:items-end sm:justify-between">
        <div>
          <h1 className="font-display text-2xl font-bold tracking-tight text-[#181614] sm:text-3xl">
            Estudio de stickers
          </h1>
          <p className="text-sm text-[#5E584E]">
            Imagen fija con texto · Codificación local <span className="font-mono-tabular">DCT 8×8 v3</span> en WebAssembly.
          </p>
        </div>
        <button
          type="button"
          onClick={() => void handleEncode()}
          disabled={isEncoding || !imageObj}
          className="mt-3 inline-flex min-h-[44px] items-center justify-center gap-2 rounded-xl bg-[#D94826] px-5 py-2.5 text-sm font-semibold text-white transition-colors hover:bg-[#BF3B1C] disabled:opacity-50 sm:mt-0"
        >
          {isEncoding ? (
            <>
              <Loader2 className="h-4 w-4 animate-spin" aria-hidden="true" />
              <span>Codificando...</span>
            </>
          ) : (
            <>
              <Sparkles className="h-4 w-4" aria-hidden="true" />
              <span>Codificar a .sllo</span>
            </>
          )}
        </button>
      </div>

      <div className="grid gap-8 lg:grid-cols-12 lg:items-start">
        {/* Columna de lienzo y vista previa */}
        <section className="lg:col-span-6 lg:sticky lg:top-20">
          <div
            className={`relative mx-auto aspect-square w-full max-w-[400px] overflow-hidden rounded-3xl border border-[#DFD8CA] ${backdropClass}`}
          >
            <canvas
              ref={originalCanvasRef}
              aria-label="Vista previa del sticker original"
              className={`h-full w-full object-contain ${
                previewMode === 'decoded' && result ? 'hidden' : 'block'
              }`}
            />
            <canvas
              ref={decodedCanvasRef}
              aria-label="Vista previa del sticker decodificado desde .sllo"
              className={`h-full w-full object-contain ${
                previewMode === 'decoded' && result ? 'block' : 'hidden'
              }`}
            />
          </div>

          {imageError && (
            <p role="alert" className="mt-3 flex items-center gap-2 text-sm text-[#B42318]">
              <AlertCircle className="h-4 w-4 shrink-0" aria-hidden="true" />
              <span>{imageError}</span>
            </p>
          )}

          {/* Controles rápidos de vista previa */}
          <div className="mx-auto mt-3 flex max-w-[400px] flex-wrap items-center justify-between gap-2.5">
            <div className="flex items-center gap-1 rounded-xl border border-[#E5DFD3] bg-white p-1">
              {(
                [
                  { id: 'checker', label: 'Ajedrez' },
                  { id: 'dark', label: 'Oscuro' },
                  { id: 'light', label: 'Claro' },
                ] as const
              ).map((opt) => (
                <button
                  key={opt.id}
                  type="button"
                  onClick={() => setBackdrop(opt.id)}
                  className={`min-h-[34px] rounded-lg px-2.5 text-xs font-medium transition-colors ${
                    backdrop === opt.id
                      ? 'bg-[#EFEAE0] text-[#181614]'
                      : 'text-[#5E584E] hover:text-[#181614]'
                  }`}
                >
                  {opt.label}
                </button>
              ))}
            </div>

            {result && (
              <div className="flex items-center gap-1 rounded-xl border border-[#E5DFD3] bg-white p-1">
                <button
                  type="button"
                  onClick={() => setPreviewMode('original')}
                  className={`min-h-[34px] rounded-lg px-2.5 text-xs font-semibold transition-colors ${
                    previewMode === 'original'
                      ? 'bg-[#181614] text-white'
                      : 'text-[#5E584E] hover:text-[#181614]'
                  }`}
                >
                  Original
                </button>
                <button
                  type="button"
                  onClick={() => setPreviewMode('decoded')}
                  className={`min-h-[34px] rounded-lg px-2.5 text-xs font-semibold transition-colors ${
                    previewMode === 'decoded'
                      ? 'bg-[#156B5E] text-white'
                      : 'text-[#5E584E] hover:text-[#181614]'
                  }`}
                >
                  Decodificado
                </button>
              </div>
            )}
          </div>

          {/* Resumen de resultado real tras codificar */}
          {result && (
            <div className="mx-auto mt-3.5 max-w-[400px] rounded-2xl border border-[#E5DFD3] bg-white p-4">
              <div className="grid grid-cols-3 gap-x-3 gap-y-2">
                <div>
                  <p className="text-[11px] font-semibold uppercase tracking-wide text-[#5E584E]">
                    Peso .sllo
                  </p>
                  <p className="font-mono-tabular mt-0.5 text-base font-bold text-[#181614]">
                    {formatBytes(result.sllo.byteLength)}
                  </p>
                </div>
                <div>
                  <p className="text-[11px] font-semibold uppercase tracking-wide text-[#5E584E]">
                    Ratio
                  </p>
                  <p className="font-mono-tabular mt-0.5 text-base font-bold text-[#156B5E]">
                    {formatRatio(result.rawVideoBytes, result.sllo.byteLength)}
                  </p>
                  <p className="font-mono-tabular text-[11px] text-[#5E584E]">
                    -{savingsPct.toFixed(1)}%
                  </p>
                </div>
                <div>
                  <p className="text-[11px] font-semibold uppercase tracking-wide text-[#5E584E]">
                    Fidelidad
                  </p>
                  <p className="font-mono-tabular mt-0.5 text-sm font-bold text-[#181614]">
                    {formatPsnr(result.psnrDb)}
                  </p>
                  <p className="font-mono-tabular text-[11px] text-[#5E584E]">
                    Máx. {result.maxError}
                  </p>
                </div>
              </div>

              <div className="mt-3 flex flex-wrap items-center justify-between gap-2 border-t border-[#ECE7DC] pt-2.5 text-[11px] text-[#5E584E]">
                <span className="font-mono-tabular">
                  {result.isLossy ? 'DCT 8×8 v3' : 'Lossless'} · {result.width}×{result.height}
                </span>
                <span className="font-mono-tabular">
                  Enc {result.encodeMs.toFixed(1)} ms · Dec {result.decodeMs.toFixed(1)} ms
                </span>
              </div>

              <div className="mt-3 flex flex-wrap gap-2">
                <button
                  type="button"
                  onClick={() => void handleSaveToLibrary()}
                  className="inline-flex min-h-[42px] flex-1 items-center justify-center gap-2 rounded-xl border border-[#D8D0C2] bg-[#F7F4EE] px-3 text-sm font-semibold text-[#181614] transition-colors hover:bg-[#EFEAE0]"
                >
                  {savedNotice ? (
                    <>
                      <Check className="h-4 w-4 text-[#156B5E]" aria-hidden="true" />
                      <span>Guardado</span>
                    </>
                  ) : (
                    <>
                      <Save className="h-4 w-4 text-[#5E584E]" aria-hidden="true" />
                      <span>Guardar local</span>
                    </>
                  )}
                </button>
                <button
                  type="button"
                  onClick={handleDownload}
                  className="inline-flex min-h-[42px] flex-1 items-center justify-center gap-2 rounded-xl bg-[#181614] px-3 text-sm font-semibold text-white transition-colors hover:bg-[#2F2B27]"
                >
                  <Download className="h-4 w-4" aria-hidden="true" />
                  <span>Descargar .sllo</span>
                </button>
              </div>
            </div>
          )}

          {encodeError && (
            <div
              role="alert"
              className="mx-auto mt-4 flex max-w-[480px] items-start gap-2.5 rounded-2xl border border-[#F2C6C2] bg-[#FEF3F2] p-4 text-sm text-[#912018]"
            >
              <AlertCircle className="mt-0.5 h-4 w-4 shrink-0" aria-hidden="true" />
              <span>{encodeError}</span>
            </div>
          )}
        </section>

        {/* Columna de controles organizada en pestañas cómodas */}
        <section className="lg:col-span-6">
          <div className="rounded-3xl border border-[#E5DFD3] bg-white p-5 sm:p-6">
            <div className="mb-6 grid grid-cols-3 gap-1.5 rounded-2xl bg-[#F3EFE7] p-1">
              {(
                [
                  { id: 'image', label: 'Imagen', icon: ImagePlus },
                  { id: 'text', label: 'Texto', icon: Type },
                  { id: 'export', label: 'Exportar', icon: SlidersHorizontal },
                ] as const
              ).map((tab) => {
                const Icon = tab.icon;
                const active = activeTab === tab.id;
                return (
                  <button
                    key={tab.id}
                    type="button"
                    onClick={() => setActiveTab(tab.id)}
                    className={`flex min-h-[44px] items-center justify-center gap-2 rounded-xl px-2 text-sm font-semibold transition-colors ${
                      active
                        ? 'bg-white text-[#181614] shadow-xs'
                        : 'text-[#5E584E] hover:text-[#181614]'
                    }`}
                  >
                    <Icon className="h-4 w-4" aria-hidden="true" />
                    <span>{tab.label}</span>
                  </button>
                );
              })}
            </div>

            {activeTab === 'image' && (
              <div className="space-y-6">
                <div>
                  <label className="mb-2 block text-xs font-semibold uppercase tracking-wide text-[#5E584E]">
                    Tu foto
                  </label>
                  <input
                    ref={fileInputRef}
                    type="file"
                    accept="image/*"
                    onChange={handleUploadFile}
                    className="hidden"
                  />
                  <button
                    type="button"
                    onClick={() => fileInputRef.current?.click()}
                    className="flex min-h-[52px] w-full items-center justify-center gap-2 rounded-2xl border border-dashed border-[#CBBFAF] bg-[#FAF8F4] px-4 py-3 text-sm font-semibold text-[#181614] transition-colors hover:border-[#D94826] hover:bg-[#FDEEE9]"
                  >
                    <ImagePlus className="h-4 w-4 text-[#D94826]" aria-hidden="true" />
                    <span>Elegir imagen del teléfono o PC</span>
                  </button>
                </div>

                <div>
                  <p className="mb-2 text-xs font-semibold uppercase tracking-wide text-[#5E584E]">
                    Muestras integradas
                  </p>
                  <div className="grid grid-cols-2 gap-3">
                    {SAMPLE_PRESETS.map((preset) => {
                      const active = selectedPresetId === preset.id;
                      return (
                        <button
                          key={preset.id}
                          type="button"
                          onClick={() => handleSelectPreset(preset.id)}
                          className={`flex items-center gap-3 rounded-2xl border p-2 text-left transition-colors ${
                            active
                              ? 'border-[#D94826] bg-[#FDF6F3]'
                              : 'border-[#E5DFD3] bg-white hover:bg-[#FAF8F4]'
                          }`}
                        >
                          <img
                            src={preset.imageUrl}
                            alt=""
                            className="h-12 w-12 shrink-0 rounded-xl object-cover"
                          />
                          <span className="text-sm font-semibold text-[#181614]">
                            {preset.label}
                          </span>
                        </button>
                      );
                    })}
                  </div>
                </div>

                <div className="grid gap-5 sm:grid-cols-2">
                  <div>
                    <p className="mb-2 text-xs font-semibold uppercase tracking-wide text-[#5E584E]">
                      Resolución de salida
                    </p>
                    <div className="grid grid-cols-3 gap-2">
                      {SIZES.map((sz) => (
                        <button
                          key={sz}
                          type="button"
                          onClick={() => {
                            setOutputSize(sz);
                            setResult(null);
                            setPreviewMode('original');
                          }}
                          className={`font-mono-tabular min-h-[42px] rounded-xl border text-sm font-semibold transition-colors ${
                            outputSize === sz
                              ? 'border-[#181614] bg-[#181614] text-white'
                              : 'border-[#E5DFD3] bg-white text-[#4C473F] hover:bg-[#F3EFE7]'
                          }`}
                        >
                          {sz}
                        </button>
                      ))}
                    </div>
                  </div>

                  <div>
                    <p className="mb-2 text-xs font-semibold uppercase tracking-wide text-[#5E584E]">
                      Encuadre
                    </p>
                    <div className="grid grid-cols-2 gap-2">
                      {(
                        [
                          { id: 'cover', label: 'Cubrir' },
                          { id: 'contain', label: 'Encajar' },
                        ] as const
                      ).map((mode) => (
                        <button
                          key={mode.id}
                          type="button"
                          onClick={() => setFitMode(mode.id)}
                          className={`min-h-[42px] rounded-xl border text-sm font-semibold transition-colors ${
                            fitMode === mode.id
                              ? 'border-[#181614] bg-[#181614] text-white'
                              : 'border-[#E5DFD3] bg-white text-[#4C473F] hover:bg-[#F3EFE7]'
                          }`}
                        >
                          {mode.label}
                        </button>
                      ))}
                    </div>
                  </div>
                </div>

                <label className="flex cursor-pointer items-center justify-between gap-4 rounded-2xl border border-[#E5DFD3] bg-[#FAF8F4] px-4 py-3.5">
                  <div>
                    <p className="text-sm font-semibold text-[#181614]">Recorte circular</p>
                    <p className="text-xs text-[#5E584E]">
                      Ideal para probar transparencia alfa y relleno de bordes del modo v3.
                    </p>
                  </div>
                  <input
                    type="checkbox"
                    checked={circleCutout}
                    onChange={(e) => setCircleCutout(e.target.checked)}
                    className="h-5 w-5 accent-[#D94826]"
                  />
                </label>
              </div>
            )}

            {activeTab === 'text' && (
              <div className="space-y-5">
                <div>
                  <label
                    htmlFor="sticker-caption"
                    className="mb-2 block text-xs font-semibold uppercase tracking-wide text-[#5E584E]"
                  >
                    Texto del sticker
                  </label>
                  <textarea
                    id="sticker-caption"
                    rows={2}
                    value={caption}
                    onChange={(e) => setCaption(e.target.value)}
                    placeholder="Escribe una frase o usa emojis..."
                    className="w-full rounded-2xl border border-[#D8D0C2] bg-[#FAF8F4] px-4 py-3 text-base text-[#181614] outline-none focus:border-[#D94826]"
                  />
                </div>

                <div>
                  <p className="mb-2 text-xs font-semibold uppercase tracking-wide text-[#5E584E]">
                    Posición
                  </p>
                  <div className="grid grid-cols-3 gap-2">
                    {(
                      [
                        { id: 'top', label: 'Arriba' },
                        { id: 'center', label: 'Centro' },
                        { id: 'bottom', label: 'Abajo' },
                      ] as const
                    ).map((pos) => (
                      <button
                        key={pos.id}
                        type="button"
                        onClick={() => setTextPosition(pos.id)}
                        className={`min-h-[42px] rounded-xl border text-sm font-semibold transition-colors ${
                          textPosition === pos.id
                            ? 'border-[#181614] bg-[#181614] text-white'
                            : 'border-[#E5DFD3] bg-white text-[#4C473F] hover:bg-[#F3EFE7]'
                        }`}
                      >
                        {pos.label}
                      </button>
                    ))}
                  </div>
                </div>

                <div>
                  <div className="mb-2 flex items-center justify-between text-xs">
                    <span className="font-semibold uppercase tracking-wide text-[#5E584E]">
                      Tamaño de letra
                    </span>
                    <span className="font-mono-tabular font-semibold text-[#181614]">
                      {fontSizePct}%
                    </span>
                  </div>
                  <input
                    type="range"
                    min={6}
                    max={18}
                    value={fontSizePct}
                    onChange={(e) => setFontSizePct(Number(e.target.value))}
                    className="sello-slider"
                  />
                </div>

                <div>
                  <div className="mb-2 flex items-center justify-between text-xs">
                    <span className="font-semibold uppercase tracking-wide text-[#5E584E]">
                      Grosor de borde
                    </span>
                    <span className="font-mono-tabular font-semibold text-[#181614]">
                      {strokeWidth}
                    </span>
                  </div>
                  <input
                    type="range"
                    min={0}
                    max={18}
                    value={strokeWidth}
                    onChange={(e) => setStrokeWidth(Number(e.target.value))}
                    className="sello-slider"
                  />
                </div>

                <div className="grid gap-5 sm:grid-cols-2">
                  <div>
                    <p className="mb-2 text-xs font-semibold uppercase tracking-wide text-[#5E584E]">
                      Color de texto
                    </p>
                    <div className="flex items-center gap-2.5">
                      {TEXT_COLORS.map((hex) => (
                        <button
                          key={hex}
                          type="button"
                          onClick={() => setTextColor(hex)}
                          aria-label={`Color de texto ${hex}`}
                          className={`h-9 w-9 rounded-full border-2 transition-transform ${
                            textColor === hex
                              ? 'scale-110 border-[#D94826]'
                              : 'border-[#D8D0C2]'
                          }`}
                          style={{ backgroundColor: hex }}
                        />
                      ))}
                    </div>
                  </div>
                  <div>
                    <p className="mb-2 text-xs font-semibold uppercase tracking-wide text-[#5E584E]">
                      Color de contorno
                    </p>
                    <div className="flex items-center gap-2.5">
                      {STROKE_COLORS.map((hex) => (
                        <button
                          key={hex}
                          type="button"
                          onClick={() => setStrokeColor(hex)}
                          aria-label={`Color de contorno ${hex}`}
                          className={`h-9 w-9 rounded-full border-2 transition-transform ${
                            strokeColor === hex
                              ? 'scale-110 border-[#D94826]'
                              : 'border-[#D8D0C2]'
                          }`}
                          style={{ backgroundColor: hex }}
                        />
                      ))}
                    </div>
                  </div>
                </div>

                <label className="flex cursor-pointer items-center justify-between rounded-2xl border border-[#E5DFD3] bg-[#FAF8F4] px-4 py-3">
                  <span className="text-sm font-semibold text-[#181614]">Sombra suave</span>
                  <input
                    type="checkbox"
                    checked={dropShadow}
                    onChange={(e) => setDropShadow(e.target.checked)}
                    className="h-5 w-5 accent-[#D94826]"
                  />
                </label>
              </div>
            )}

            {activeTab === 'export' && (
              <div className="space-y-5">
                <div>
                  <label
                    htmlFor="sticker-name"
                    className="mb-2 block text-xs font-semibold uppercase tracking-wide text-[#5E584E]"
                  >
                    Nombre del archivo
                  </label>
                  <input
                    id="sticker-name"
                    type="text"
                    value={stickerName}
                    onChange={(e) => setStickerName(e.target.value)}
                    placeholder={caption || 'mi-sticker'}
                    className="min-h-[44px] w-full rounded-xl border border-[#D8D0C2] bg-[#FAF8F4] px-4 text-sm text-[#181614] outline-none focus:border-[#D94826]"
                  />
                  <p className="font-mono-tabular mt-1.5 text-[11px] text-[#5E584E]">
                    Se guardará como {sanitizeSlloFilename(stickerName || caption || 'sticker-sello')}
                  </p>
                </div>

                <div>
                  <p className="mb-2 text-xs font-semibold uppercase tracking-wide text-[#5E584E]">
                    Modo de compresión
                  </p>
                  <div className="grid grid-cols-2 gap-2">
                    <button
                      type="button"
                      onClick={() => setLossless(false)}
                      className={`min-h-[44px] rounded-xl border px-3 text-sm font-semibold transition-colors ${
                        !lossless
                          ? 'border-[#D94826] bg-[#FDF6F3] text-[#B83516]'
                          : 'border-[#E5DFD3] bg-white text-[#4C473F] hover:bg-[#F3EFE7]'
                      }`}
                    >
                      DCT 8×8 v3
                    </button>
                    <button
                      type="button"
                      onClick={() => setLossless(true)}
                      className={`min-h-[44px] rounded-xl border px-3 text-sm font-semibold transition-colors ${
                        lossless
                          ? 'border-[#156B5E] bg-[#E6F4F1] text-[#105349]'
                          : 'border-[#E5DFD3] bg-white text-[#4C473F] hover:bg-[#F3EFE7]'
                      }`}
                    >
                      Sin pérdida
                    </button>
                  </div>
                </div>

                {!lossless && (
                  <div>
                    <div className="mb-2 flex items-center justify-between text-xs">
                      <span className="font-semibold uppercase tracking-wide text-[#5E584E]">
                        Calidad ({describeQuality(quality, lossless)})
                      </span>
                      <span className="font-mono-tabular text-sm font-bold text-[#181614]">
                        q={quality}
                      </span>
                    </div>
                    <input
                      type="range"
                      min={1}
                      max={100}
                      value={quality}
                      onChange={(e) => setQuality(Number(e.target.value))}
                      className="sello-slider"
                    />
                    <div className="mt-1.5 flex justify-between text-[11px] text-[#5E584E]">
                      <span>Más ligero</span>
                      <span>Más nítido</span>
                    </div>
                  </div>
                )}

                <label className="flex cursor-pointer items-center justify-between gap-4 rounded-2xl border border-[#E5DFD3] bg-[#FAF8F4] px-4 py-3.5">
                  <div>
                    <p className="text-sm font-semibold text-[#181614]">Clean-alpha</p>
                    <p className="text-xs text-[#5E584E]">
                      Limpia colores invisibles donde la transparencia es total para ahorrar espacio.
                    </p>
                  </div>
                  <input
                    type="checkbox"
                    checked={cleanAlpha}
                    onChange={(e) => setCleanAlpha(e.target.checked)}
                    className="h-5 w-5 accent-[#D94826]"
                  />
                </label>

                <button
                  type="button"
                  onClick={() => void handleEncode()}
                  disabled={isEncoding || !imageObj}
                  className="flex min-h-[48px] w-full items-center justify-center gap-2 rounded-xl bg-[#D94826] px-5 py-3 text-base font-semibold text-white transition-colors hover:bg-[#BF3B1C] disabled:opacity-50"
                >
                  {isEncoding ? (
                    <>
                      <Loader2 className="h-4 w-4 animate-spin" aria-hidden="true" />
                      <span>Procesando en WebAssembly...</span>
                    </>
                  ) : (
                    <>
                      <Sparkles className="h-4 w-4" aria-hidden="true" />
                      <span>Generar archivo .sllo</span>
                    </>
                  )}
                </button>
              </div>
            )}
          </div>
        </section>
      </div>
    </div>
  );
}
