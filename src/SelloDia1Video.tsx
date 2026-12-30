// Orquestador sincronizado al frame con timeline.json (voz rápida es-CO-GonzaloNeural + SFX 124 BPM + zooms).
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
    { from: s.hook.startFrame, to: Math.round(s.hook.startFrame + s.hook.durationFrames * 0.52), text: '¿Crear mi propio formato en Rust?', highlight: 'propio formato', color: '#22D3EE' },
    { from: Math.round(s.hook.startFrame + s.hook.durationFrames * 0.52), to: s.hook.endFrame, text: 'Experimento CLI: hasta 8.8× menos que GIF', highlight: '8.8× menos', color: '#34D399' },
    { from: s.noMemes.startFrame, to: Math.round(s.noMemes.startFrame + s.noMemes.durationFrames * 0.5), text: 'Dato honesto: NO usamos memes', highlight: 'NO usamos memes', color: '#EF4444' },
    { from: Math.round(s.noMemes.startFrame + s.noMemes.durationFrames * 0.5), to: s.noMemes.endFrame, text: 'El JPEG roto arruina cualquier prueba', highlight: 'JPEG roto', color: '#EF4444' },
    { from: s.grid8.startFrame, to: s.grid8.endFrame, text: '8 imágenes limpias en 512×512 PNG', highlight: '8 imágenes limpias', color: '#22D3EE' },
    { from: s.zoomShowcase.startFrame, to: s.zoomShowcase.endFrame, text: 'Retrato, musgo, guacamaya y Times Square', highlight: 'Times Square', color: '#FB7185' },
    { from: s.bars.startFrame, to: Math.round(s.bars.startFrame + s.bars.durationFrames * 0.56), text: 'Sello v1: 9.95 KB · −17.5% vs WebP', highlight: '−17.5% vs WebP', color: '#34D399' },
    { from: Math.round(s.bars.startFrame + s.bars.durationFrames * 0.56), to: s.bars.endFrame, text: 'Solo ~12 ms con aritmética entera', highlight: '~12 ms', color: '#22D3EE' },
    { from: s.outro.startFrame, to: Math.round(s.outro.startFrame + s.outro.durationFrames * 0.54), text: 'Aún pierde contra AV1 y WebP en neón', highlight: 'pierde contra AV1', color: '#F59E0B' },
    { from: Math.round(s.outro.startFrame + s.outro.durationFrames * 0.54), to: s.outro.endFrame, text: 'Comenta qué imagen probamos en Parte 2', highlight: 'Parte 2', color: '#FF6B1A' },
  ];

  const cuts = [s.noMemes.startFrame, s.grid8.startFrame, s.zoomShowcase.startFrame, s.bars.startFrame, s.outro.startFrame];
  const flashOpacity = cuts.reduce((acc, cut) => {
    if (frame >= cut - 2 && frame <= cut + 5) {
      return Math.max(
        acc,
        interpolate(frame, [cut - 2, cut, cut + 5], [0, 0.36, 0], { extrapolateLeft: 'clamp', extrapolateRight: 'clamp' })
      );
    }
    return acc;
  }, 0);

  let currentAccent = '#FF6B1A';
  let currentBadge = 'EXPERIMENTO · SELLO V1';
  if (frame >= s.outro.startFrame) {
    currentAccent = '#F59E0B';
    currentBadge = 'BALANCE HONESTO';
  } else if (frame >= s.bars.startFrame) {
    currentAccent = '#34D399';
    currentBadge = 'RESULTADO REAL · CLI';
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
