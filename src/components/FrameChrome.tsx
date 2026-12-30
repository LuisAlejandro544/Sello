// Marco visual compartido con grilla técnica, progreso superior y zonas seguras de TikTok.
import React from 'react';
import { AbsoluteFill, interpolate, useCurrentFrame, useVideoConfig } from 'remotion';

interface FrameChromeProps {
  accent?: string;
  badgeText?: string;
  overlay?: React.ReactNode;
  children: React.ReactNode;
}

export const FrameChrome: React.FC<FrameChromeProps> = ({
  accent = '#FF6B1A',
  badgeText = 'DÍA 01 · SELLO V1',
  overlay,
  children,
}) => {
  const frame = useCurrentFrame();
  const { durationInFrames } = useVideoConfig();

  const progress = interpolate(frame, [0, durationInFrames - 1], [0, 100], {
    extrapolateLeft: 'clamp',
    extrapolateRight: 'clamp',
  });
  const gridShiftY = (frame * 0.9) % 64;
  const glowX = 50 + Math.sin(frame / 36) * 18;
  const glowY = 28 + Math.cos(frame / 44) * 12;

  return (
    <AbsoluteFill
      style={{
        backgroundColor: '#09090B',
        color: '#FAFAFA',
        fontFamily: '"Noto Sans", "Liberation Sans", sans-serif',
        overflow: 'hidden',
      }}
    >
      <div
        style={{
          position: 'absolute',
          inset: 0,
          background: `radial-gradient(circle at ${glowX}% ${glowY}%, ${accent}38 0%, ${accent}12 30%, transparent 64%)`,
        }}
      />
      <div
        style={{
          position: 'absolute',
          inset: -64,
          transform: `translateY(${gridShiftY}px)`,
          backgroundImage:
            'linear-gradient(to right, rgba(255,255,255,0.048) 1px, transparent 1px), linear-gradient(to bottom, rgba(255,255,255,0.048) 1px, transparent 1px)',
          backgroundSize: '64px 64px',
        }}
      />
      <div
        style={{
          position: 'absolute',
          inset: 0,
          background: 'radial-gradient(ellipse at center, transparent 48%, rgba(0,0,0,0.68) 100%)',
        }}
      />
      <div
        style={{
          position: 'absolute',
          top: 52,
          left: 56,
          right: 56,
          height: 8,
          borderRadius: 99,
          backgroundColor: 'rgba(255,255,255,0.14)',
          overflow: 'hidden',
        }}
      >
        <div
          style={{
            height: '100%',
            width: `${progress}%`,
            borderRadius: 99,
            background: `linear-gradient(90deg, ${accent}, #22D3EE)`,
          }}
        />
      </div>

      <div
        style={{
          position: 'absolute',
          top: 86,
          left: 56,
          right: 56,
          display: 'flex',
          alignItems: 'center',
          justifyContent: 'space-between',
        }}
      >
        <div
          style={{
            display: 'flex',
            alignItems: 'center',
            gap: 14,
            backgroundColor: 'rgba(24,24,27,0.92)',
            border: `2px solid ${accent}AA`,
            borderRadius: 16,
            padding: '10px 20px',
          }}
        >
          <div style={{ width: 14, height: 14, borderRadius: '50%', backgroundColor: accent }} />
          <span
            style={{
              fontFamily: '"JetBrains Mono", monospace',
              fontSize: 23,
              fontWeight: 700,
              letterSpacing: 1.4,
              color: '#F4F4F5',
            }}
          >
            {badgeText}
          </span>
        </div>

        <span
          style={{
            fontFamily: '"JetBrains Mono", monospace',
            fontSize: 25,
            fontWeight: 800,
            color: accent,
            letterSpacing: 1.2,
          }}
        >
          .SLLO v1
        </span>
      </div>

      <div
        style={{
          position: 'absolute',
          top: 168,
          left: 56,
          right: 84,
          bottom: 345,
          display: 'flex',
          flexDirection: 'column',
          justifyContent: 'center',
        }}
      >
        {children}
      </div>

      {overlay}
    </AbsoluteFill>
  );
};
