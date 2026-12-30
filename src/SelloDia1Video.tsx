// Orquestador de Checkpoint 1 (540 frames @ 30 fps = 18 segundos, vertical 1080×1920).
import React from 'react';
import { Audio, Sequence, interpolate, staticFile, useCurrentFrame } from 'remotion';
import { FrameChrome } from './components/FrameChrome';
import { Captions } from './components/Captions';
import { Scene1Hook } from './scenes/Scene1Hook';
import { Scene2NoMemes } from './scenes/Scene2NoMemes';
import { Scene3TestImages } from './scenes/Scene3TestImages';
import { Scene4AchievementTeaser } from './scenes/Scene4AchievementTeaser';

const CAPTION_LINES = [
  { from: 0, to: 102, text: 'Mi formato en Rust aplasta al GIF hasta 8.8×', highlight: '8.8×', color: '#FF6B1A' },
  { from: 102, to: 168, text: 'En el CLI NO usamos memes de internet', highlight: 'NO usamos memes', color: '#EF4444' },
  { from: 168, to: 234, text: 'Casi todos ya vienen rotos en JPEG', highlight: 'rotos en JPEG', color: '#EF4444' },
  { from: 234, to: 318, text: 'Probamos 8 imágenes limpias en 512×512', highlight: '8 imágenes limpias', color: '#22D3EE' },
  { from: 318, to: 396, text: 'Con fotos 2.4K–5.4K bajadas con Lanczos', highlight: 'Lanczos', color: '#22D3EE' },
  { from: 396, to: 472, text: 'En retrato q=45 pesa menos que WebP', highlight: 'menos que WebP', color: '#34D399' },
  { from: 472, to: 540, text: 'Y en la Parte 2 te muestro dónde PIERDE', highlight: 'PIERDE', color: '#FF6B1A' },
];

export const SelloDia1Video: React.FC = () => {
  const frame = useCurrentFrame();

  const cuts = [102, 234, 396];
  const flashOpacity = cuts.reduce((acc, cut) => {
    if (frame >= cut - 2 && frame <= cut + 5) {
      const val = interpolate(frame, [cut - 2, cut, cut + 5], [0, 0.35, 0], {
        extrapolateLeft: 'clamp',
        extrapolateRight: 'clamp',
      });
      return Math.max(acc, val);
    }
    return acc;
  }, 0);

  const currentAccent =
    frame < 102 ? '#FF6B1A' : frame < 234 ? '#EF4444' : frame < 396 ? '#22D3EE' : '#34D399';
  const currentBadge =
    frame < 102
      ? 'DÍA 01 · FORMATO .SLLO'
      : frame < 234
        ? 'REGLAS DE BENCHMARK'
        : frame < 396
          ? 'SET DE PRUEBAS CLI'
          : 'LOGRO REAL · V4';

  return (
    <FrameChrome accent={currentAccent} badgeText={currentBadge} overlay={<Captions lines={CAPTION_LINES} />}>
      <Audio src={staticFile('cp1_sfx.wav')} volume={0.95} />

      <Sequence layout="none" from={0} durationInFrames={102}>
        <Scene1Hook />
      </Sequence>

      <Sequence layout="none" from={102} durationInFrames={132}>
        <Scene2NoMemes />
      </Sequence>

      <Sequence layout="none" from={234} durationInFrames={162}>
        <Scene3TestImages />
      </Sequence>

      <Sequence layout="none" from={396} durationInFrames={144}>
        <Scene4AchievementTeaser />
      </Sequence>

      {flashOpacity > 0 && (
        <div
          style={{
            position: 'absolute',
            inset: -200,
            backgroundColor: '#FFFFFF',
            opacity: flashOpacity,
            pointerEvents: 'none',
          }}
        />
      )}
    </FrameChrome>
  );
};
