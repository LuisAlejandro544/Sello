// Orquestador Checkpoint 2: benchmark CLI real sobre las 8 imágenes exactas + meme OSTIAS + captura de consola.
import React from 'react';
import { Audio, Sequence, interpolate, staticFile, useCurrentFrame } from 'remotion';
import timeline from './data/timeline.json';
import bench from './data/real_bench.json';
import { FrameChrome } from './components/FrameChrome';
import { Captions } from './components/Captions';
import { Scene1Hook } from './scenes/Scene1Hook';
import { Scene2MemeFalse } from './scenes/Scene2MemeFalse';
import { Scene3TestImages } from './scenes/Scene3TestImages';
import { Scene4CliCapture } from './scenes/Scene4CliCapture';
import { Scene5AllResults } from './scenes/Scene5AllResults';
import { Scene6HonestOutro } from './scenes/Scene6HonestOutro';

export const SelloDia1Video: React.FC = () => {
  const frame = useCurrentFrame();
  const s = timeline.scenes;

  const captions = [
    { from: s.hook.startFrame, to: s.hook.endFrame, text: 'Benchmark real con las 8 imágenes del video', highlight: 'Benchmark real', color: '#22D3EE' },
    { from: s.memeFalse.startFrame, to: s.memeFalse.endFrame, text: 'Primer meme "OSTIAS" 228×221: daba datos falsos', highlight: 'datos falsos', color: '#EF4444' },
    { from: s.grid8.startFrame, to: s.grid8.endFrame, text: '8 imágenes PNG limpias directo al binario Rust', highlight: '8 imágenes PNG', color: '#22D3EE' },
    { from: s.cliCapture.startFrame, to: Math.round(s.cliCapture.startFrame + s.cliCapture.durationFrames * 0.5), text: 'Y no lo digo yo, lo dice la CLI', highlight: 'dice la CLI', color: '#34D399' },
    { from: Math.round(s.cliCapture.startFrame + s.cliCapture.durationFrames * 0.5), to: s.cliCapture.endFrame, text: `Decode promedio real: ${bench.summary.avgDecMs.toFixed(1)} ms`, highlight: `${bench.summary.avgDecMs.toFixed(1)} ms`, color: '#34D399' },
    { from: s.allResults.startFrame, to: s.allResults.endFrame, text: `Gana a WebP en ${bench.summary.winsVsWebp}/8 · hasta ${bench.summary.bestVsGif.x.toFixed(1)}× menos que GIF`, highlight: `${bench.summary.winsVsWebp}/8`, color: '#FF6B1A' },
    { from: s.outro.startFrame, to: s.outro.endFrame, text: 'Aún NO listo para uso público · Se seguirá mejorando', highlight: 'NO listo', color: '#F59E0B' },
  ];

  const cuts = [s.memeFalse.startFrame, s.grid8.startFrame, s.cliCapture.startFrame, s.allResults.startFrame, s.outro.startFrame];
  const flashOpacity = cuts.reduce((acc, cut) => {
    if (frame >= cut - 2 && frame <= cut + 5) {
      return Math.max(acc, interpolate(frame, [cut - 2, cut, cut + 5], [0, 0.36, 0], { extrapolateLeft: 'clamp', extrapolateRight: 'clamp' }));
    }
    return acc;
  }, 0);

  let currentAccent = '#FF6B1A';
  let currentBadge = 'CHECKPOINT 2 · SELLO V1';
  if (frame >= s.outro.startFrame) {
    currentAccent = '#F59E0B';
    currentBadge = 'ESTADO DEL PROYECTO';
  } else if (frame >= s.allResults.startFrame) {
    currentAccent = '#34D399';
    currentBadge = 'LAS 8 PRUEBAS REALES';
  } else if (frame >= s.cliCapture.startFrame) {
    currentAccent = '#22D3EE';
    currentBadge = 'CAPTURA REAL · CLI';
  } else if (frame >= s.grid8.startFrame) {
    currentAccent = '#22D3EE';
    currentBadge = 'SET 512×512 PNG';
  } else if (frame >= s.memeFalse.startFrame) {
    currentAccent = '#EF4444';
    currentBadge = 'POR QUÉ NO MEMES';
  }

  return (
    <FrameChrome accent={currentAccent} badgeText={currentBadge} overlay={<Captions lines={captions} />}>
      <Audio src={staticFile('voice_master.wav')} volume={1} />
      <Sequence layout="none" from={s.hook.startFrame} durationInFrames={s.hook.durationFrames}>
        <Scene1Hook duration={s.hook.durationFrames} />
      </Sequence>
      <Sequence layout="none" from={s.memeFalse.startFrame} durationInFrames={s.memeFalse.durationFrames}>
        <Scene2MemeFalse duration={s.memeFalse.durationFrames} />
      </Sequence>
      <Sequence layout="none" from={s.grid8.startFrame} durationInFrames={s.grid8.durationFrames}>
        <Scene3TestImages duration={s.grid8.durationFrames} />
      </Sequence>
      <Sequence layout="none" from={s.cliCapture.startFrame} durationInFrames={s.cliCapture.durationFrames}>
        <Scene4CliCapture duration={s.cliCapture.durationFrames} />
      </Sequence>
      <Sequence layout="none" from={s.allResults.startFrame} durationInFrames={s.allResults.durationFrames}>
        <Scene5AllResults duration={s.allResults.durationFrames} />
      </Sequence>
      <Sequence layout="none" from={s.outro.startFrame} durationInFrames={s.outro.durationFrames}>
        <Scene6HonestOutro duration={s.outro.durationFrames} />
      </Sequence>
      {flashOpacity > 0 && (
        <div style={{ position: 'absolute', inset: -200, backgroundColor: '#FFFFFF', opacity: flashOpacity, pointerEvents: 'none' }} />
      )}
    </FrameChrome>
  );
};
