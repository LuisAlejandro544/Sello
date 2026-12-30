// Orquestador sincronizado al frame con timeline.json (voz real edge-tts + SFX + zooms).
import React from 'react';
import { Audio, Sequence, interpolate, staticFile, useCurrentFrame } from 'remotion';
import timeline from './data/timeline.json';
import { FrameChrome } from './components/FrameChrome';
import { Captions } from './components/Captions';
import { Scene1Hook } from './scenes/Scene1Hook';
import { Scene2NoMemes } from './scenes/Scene2NoMemes';
import { Scene3TestImages } from './scenes/Scene3TestImages';
import { Scene4PhotoZoomShowcase } from './scenes/Scene4PhotoZoomShowcase';
import { Scene5AchievementBars } from './scenes/Scene5AchievementBars';
import { Scene6HonestOutro } from './scenes/Scene6HonestOutro';

export const SelloDia1Video: React.FC = () => {
  const frame = useCurrentFrame();
  const s = timeline.scenes;

  const captions = [
    { from: s.hook.startFrame, to: Math.round(s.hook.startFrame + s.hook.durationFrames * 0.5), text: 'Deja de usar GIF: conoce Sello v1 en Rust', highlight: 'Sello v1', color: '#FF6B1A' },
    { from: Math.round(s.hook.startFrame + s.hook.durationFrames * 0.5), to: s.hook.endFrame, text: 'En el CLI aplasta al GIF hasta 8.8×', highlight: '8.8×', color: '#FF6B1A' },
    { from: s.noMemes.startFrame, to: Math.round(s.noMemes.startFrame + s.noMemes.durationFrames * 0.5), text: 'En el CLI NO usamos memes de internet', highlight: 'NO usamos memes', color: '#EF4444' },
    { from: Math.round(s.noMemes.startFrame + s.noMemes.durationFrames * 0.5), to: s.noMemes.endFrame, text: 'Ya vienen rotos en JPEG y baja resolución', highlight: 'rotos en JPEG', color: '#EF4444' },
    { from: s.grid8.startFrame, to: s.grid8.endFrame, text: 'Probamos 8 imágenes limpias en 512×512 PNG', highlight: '8 imágenes limpias', color: '#22D3EE' },
    { from: s.zoomShowcase.startFrame, to: s.zoomShowcase.endFrame, text: 'Fotos reales 2.8K–7.4K de Wikimedia Commons', highlight: 'Wikimedia Commons', color: '#FB7185' },
    { from: s.bars.startFrame, to: Math.round(s.bars.startFrame + s.bars.durationFrames * 0.55), text: 'En retrato q=45 pesa 9.95 KB: −17.5% vs WebP', highlight: '−17.5% vs WebP', color: '#34D399' },
    { from: Math.round(s.bars.startFrame + s.bars.durationFrames * 0.55), to: s.bars.endFrame, text: 'Decode ~12 ms con aritmética 100% entera', highlight: '~12 ms', color: '#22D3EE' },
    { from: s.outro.startFrame, to: s.outro.endFrame, text: 'Honestidad: aún pierde con AV1 · Parte 2 pronto', highlight: 'Parte 2', color: '#F59E0B' },
  ];

  const cuts = [s.noMemes.startFrame, s.grid8.startFrame, s.zoomShowcase.startFrame, s.bars.startFrame, s.outro.startFrame];
  const flashOpacity = cuts.reduce((acc, cut) => {
    if (frame >= cut - 2 && frame <= cut + 5) {
      return Math.max(
        acc,
        interpolate(frame, [cut - 2, cut, cut + 5], [0, 0.34, 0], { extrapolateLeft: 'clamp', extrapolateRight: 'clamp' })
      );
    }
    return acc;
  }, 0);

  let currentAccent = '#FF6B1A';
  let currentBadge = 'DÍA 01 · SELLO V1';
  if (frame >= s.outro.startFrame) {
    currentAccent = '#F59E0B';
    currentBadge = 'BALANCE HONESTO';
  } else if (frame >= s.bars.startFrame) {
    currentAccent = '#34D399';
    currentBadge = 'LOGRO REAL · CLI';
  } else if (frame >= s.zoomShowcase.startFrame) {
    currentAccent = '#FB7185';
    currentBadge = 'FOTOS REALES · ZOOM';
  } else if (frame >= s.grid8.startFrame) {
    currentAccent = '#22D3EE';
    currentBadge = 'SET DE PRUEBAS CLI';
  } else if (frame >= s.noMemes.startFrame) {
    currentAccent = '#EF4444';
    currentBadge = 'REGLAS DE BENCHMARK';
  }

  return (
    <FrameChrome accent={currentAccent} badgeText={currentBadge} overlay={<Captions lines={captions} />}>
      <Audio src={staticFile('voice_master.wav')} volume={1} />

      <Sequence layout="none" from={s.hook.startFrame} durationInFrames={s.hook.durationFrames}>
        <Scene1Hook duration={s.hook.durationFrames} />
      </Sequence>

      <Sequence layout="none" from={s.noMemes.startFrame} durationInFrames={s.noMemes.durationFrames}>
        <Scene2NoMemes duration={s.noMemes.durationFrames} />
      </Sequence>

      <Sequence layout="none" from={s.grid8.startFrame} durationInFrames={s.grid8.durationFrames}>
        <Scene3TestImages duration={s.grid8.durationFrames} />
      </Sequence>

      <Sequence layout="none" from={s.zoomShowcase.startFrame} durationInFrames={s.zoomShowcase.durationFrames}>
        <Scene4PhotoZoomShowcase duration={s.zoomShowcase.durationFrames} />
      </Sequence>

      <Sequence layout="none" from={s.bars.startFrame} durationInFrames={s.bars.durationFrames}>
        <Scene5AchievementBars duration={s.bars.durationFrames} />
      </Sequence>

      <Sequence layout="none" from={s.outro.startFrame} durationInFrames={s.outro.durationFrames}>
        <Scene6HonestOutro duration={s.outro.durationFrames} />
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
