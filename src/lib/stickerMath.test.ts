import assert from 'node:assert/strict';
import { describe, it } from 'node:test';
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
} from './stickerMath.ts';

describe('computeImageDrawRect', () => {
  it('ajusta imagen panorámica en modo cover llenando el lienzo', () => {
    const rect = computeImageDrawRect(1000, 500, 512, 'cover');
    assert.equal(rect.dh, 512);
    assert.equal(rect.dw, 1024);
    assert.equal(rect.dx, -256);
    assert.equal(rect.dy, 0);
  });

  it('encaja imagen vertical en modo contain dejando márgenes laterales', () => {
    const rect = computeImageDrawRect(400, 800, 512, 'contain');
    assert.equal(rect.dh, 512);
    assert.equal(rect.dw, 256);
    assert.equal(rect.dx, 128);
    assert.equal(rect.dy, 0);
  });

  it('maneja dimensiones cero sin NaN', () => {
    const rect = computeImageDrawRect(0, 0, 256, 'cover');
    assert.deepEqual(rect, { dx: 0, dy: 0, dw: 256, dh: 256 });
  });
});

describe('wrapCaptionLines', () => {
  const charMeasure = (text: string) => text.length * 10;

  it('separa palabras cuando superan el ancho máximo', () => {
    const lines = wrapCaptionLines('NO PUEDO CREER ESTO', 100, charMeasure);
    assert.deepEqual(lines, ['NO PUEDO', 'CREER ESTO']);
  });

  it('respeta saltos de línea manuales e ignora vacío', () => {
    assert.deepEqual(wrapCaptionLines('Hola\nmundo', 200, charMeasure), ['Hola', 'mundo']);
    assert.deepEqual(wrapCaptionLines('   ', 200, charMeasure), []);
  });
});

describe('computeCaptionStartY', () => {
  it('ubica texto arriba, centro y abajo dentro del lienzo', () => {
    const top = computeCaptionStartY(512, 1, 48, 'top');
    const center = computeCaptionStartY(512, 1, 48, 'center');
    const bottom = computeCaptionStartY(512, 1, 48, 'bottom');
    assert.ok(top < center);
    assert.ok(center < bottom);
    assert.equal(center, 256);
  });
});

describe('formatos y etiquetas', () => {
  it('formatea bytes, ratios y ahorro', () => {
    assert.equal(formatBytes(0), '0 B');
    assert.equal(formatBytes(512), '512 B');
    assert.equal(formatBytes(15930), '15.56 KB');
    assert.equal(formatBytes(2 * 1024 * 1024), '2.00 MB');
    assert.equal(formatRatio(1024 * 1024, 1024 * 16), '64.0×');
    assert.equal(Math.round(computeSavingsPercent(1000, 250)), 75);
  });

  it('describe calidad, PSNR y limpia nombres de archivo', () => {
    assert.equal(describeQuality(50, true), 'Sin pérdida (exacto bit a bit)');
    assert.equal(describeQuality(85, false), 'Equilibrio ideal');
    assert.equal(formatPsnr(-1), '∞ dB (exacto)');
    assert.equal(formatPsnr(36.034), '36.03 dB');
    assert.equal(sanitizeSlloFilename('¡Café Rápido 2026!'), 'cafe-rapido-2026.sllo');
    assert.equal(sanitizeSlloFilename('   '), 'sticker-sello.sllo');
  });
});
