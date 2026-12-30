// Marco global vertical 1080×1920 con pulso 124 BPM, partículas sutiles y zonas seguras de TikTok.
import React from 'react';
import { AbsoluteFill, interpolate, useCurrentFrame, useVideoConfig } from 'remotion';

interface FrameChromeProps {
  accent?: string;
  badgeText?: string;
  overlay?: React.ReactNode;
  children: React.ReactNode;
}

const PARTICLES = Array.from({ length: 14 }, (_, i) => ({
  x: (i * 73 + 11) % 96 + 2,
  baseY: (i * 41 + 9) % 100,
  size: 4 + (i % 4) * 2.5,
  speed: 0.25 + (i % 5) * 0.11,
  phase: i * 1.15,
}));

export const FrameChrome: React.FC<FrameChromeProps> = ({
  accent = '#FF6B1A',
  badgeText = 'EXPERIMENTO · SELLO V1',
  overlay,
  children,
}) => {
  const frame = useCurrentFrame();
  const { durationInFrames, fps } = useVideoConfig();

  const progress = interpolate(frame, [0, durationInFrames - 1], [0, 100], {
    extrapolateLeft: 'clamp',
    extrapolateRight: 'clamp',
  });
  const beatFrames = (60 / 124) * fps;
  const beatPulse = Math.pow(Math.max(0, Math.cos(((frame % beatFrames) / beatFrames) * Math.PI * 2)), 4);
  const gridShiftY = (frame * 1.35) % 64;
  const glowX = 50 + Math.sin(frame / 28) * 20;
  const glowY = 26 + Math.cos(frame / 34) * 14;

  return (
    <AbsoluteFill
      style={{
        backgroundColor: '#09090B',
        color: '#FAFAFA',
        fontFamily: '"Noto Sans", "Liberation Sans", sans-serif',
        overflow: 'hidden',
      }}
    >
      {/* Resplandor dinámico sincronizado al beat */}
      <div
        style={{
          position: 'absolute',
          inset: 0,
          background: `radial-gradient(circle at ${glowX}% ${glowY}%, ${accent}${beatPulse > 0.5 ? '4A' : '32'} 0%, ${accent}10 32%, transparent 66%)`,
        }}
      />
      {/* Rejilla con movimiento continuo */}
      <div
        style={{
          position: 'absolute',
          inset: -64,
          transform: `translateY(${gridShiftY}px)`,
          backgroundImage:
            'linear-gradient(to right, rgba(255,255,255,0.052) 1px, transparent 1px), linear-gradient(to bottom, rgba(255,255,255,0.052) 1px, transparent 1px)',
          backgroundSize: '64px 64px',
        }}
      />
      {/* Partículas ambientales sutiles */}
      {PARTICLES.map((p, idx) => {
        const y = (p.baseY - frame * p.speed * 0.18 + 200) % 108 - 4;
        const x = p.x + Math.sin(frame * 0.04 + p.phase) * 2.2;
        const op = 0.18 + 0.18 * Math.sin(frame * 0.06 + p.phase);
        return (
          <div
            key={idx}
            style={{
              position: 'absolute',
              left: `${x}%`,
              top: `${y}%`,
              width: p.size,
              height: p.size,
              borderRadius: '50%',
              backgroundColor: idx % 3 === 0 ? '#22D3EE' : accent,
              opacity: op,
            }}
          />
        );
      })}
      {/* Viñeta cinematográfica */}
      <div
        style={{
          position: 'absolute',
          inset: 0,
          background: 'radial-gradient(ellipse at center, transparent 48%, rgba(0,0,0,0.72) 100%)',
        }}
      />

      {/* Barra de progreso superior brillante */}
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

      {/* Cabecera de marca con punto pulsante */}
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
            border: `2px solid ${accent}BB`,
            borderRadius: 16,
            padding: '10px 20px',
          }}
        >
          <div
            style={{
              width: 14,
              height: 14,
              borderRadius: '50%',
              backgroundColor: accent,
              transform: `scale(${1 + beatPulse * 0.35})`,
            }}
          />
          <span
            style={{
              fontFamily: '"JetBrains Mono", monospace',
              fontSize: 22,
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

      {/* Contenedor seguro para escenas */}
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

      {/* Capa inferior reservada para subtítulos */}
      {overlay}
    </AbsoluteFill>
  );
};
