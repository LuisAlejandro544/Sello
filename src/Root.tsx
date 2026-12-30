// Registro de composiciones verticales (9:16, 1080×1920 @ 30 fps) para TikTok/Reels/Shorts.
import React from 'react';
import { Composition } from 'remotion';
import { SelloDia1Video } from './SelloDia1Video';

export const RemotionRoot: React.FC = () => {
  return (
    <Composition
      id="SelloDia1CP1"
      component={SelloDia1Video}
      durationInFrames={540}
      fps={30}
      width={1080}
      height={1920}
    />
  );
};
