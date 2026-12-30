// Registro dinámico de la composición vertical usando los tiempos exactos de timeline.json.
import React from 'react';
import { Composition } from 'remotion';
import timeline from './data/timeline.json';
import { SelloDia1Video } from './SelloDia1Video';

export const RemotionRoot: React.FC = () => {
  return (
    <Composition
      id="SelloDia1CP1"
      component={SelloDia1Video}
      durationInFrames={timeline.totalFrames}
      fps={timeline.fps}
      width={1080}
      height={1920}
    />
  );
};
