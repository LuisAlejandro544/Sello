// Escena 3: Entrada rápida 3D de las 8 imágenes limpias (512×512 PNG) usadas en los benchmarks CLI.
import React from 'react';
import { Img, interpolate, spring, staticFile, useCurrentFrame, useVideoConfig } from 'remotion';
import { TEST_IMAGES, TestImageCard } from '../data/benchmarks';

interface SceneProps {
  duration: number;
}

const CardThumb: React.FC<{ item: TestImageCard; frame: number; duration: number }> = ({ item, frame, duration }) => {
  const z = interpolate(frame, [0, duration], [1.0, 1.18], { extrapolateRight: 'clamp' });
  if (item.kind === 'alpha') {
    return (
      <div
        style={{
          width: '100%',
          height: '100%',
          backgroundImage:
            'linear-gradient(45deg, #27272A 25%, transparent 25%), linear-gradient(-45deg, #27272A 25%, transparent 25%), linear-gradient(45deg, transparent 75%, #27272A 75%), linear-gradient(-45deg, transparent 75%, #27272A 75%)',
          backgroundSize: '18px 18px',
          backgroundPosition: '0 0, 0 9px, 9px -9px, -9px 0px',
          backgroundColor: '#18181B',
          display: 'flex',
          alignItems: 'center',
          justifyContent: 'center',
        }}
      >
        <Img src={staticFile('bench/cat_alpha_512.png')} style={{ width: '96%', height: '96%', objectFit: 'contain', transform: `scale(${z})` }} />
      </div>
    );
  }
  return <Img src={staticFile(item.src ?? 'bench/cat_512.png')} style={{ width: '100%', height: '100%', objectFit: 'cover', transform: `scale(${z})` }} />;
};

export const Scene3TestImages: React.FC<SceneProps> = ({ duration }) => {
  const frame = useCurrentFrame();
  const { fps } = useVideoConfig();
  const headerIn = spring({ frame, fps, config: { damping: 14, stiffness: 240 } });

  return (
    <div style={{ width: '100%', height: '100%', display: 'flex', flexDirection: 'column', justifyContent: 'center', gap: 26 }}>
      <div style={{ opacity: headerIn, transform: `translateY(${(1 - headerIn) * -18}px)` }}>
        <div
          style={{
            fontFamily: '"JetBrains Mono", monospace',
            fontSize: 24,
            fontWeight: 700,
            color: '#22D3EE',
            marginBottom: 8,
            letterSpacing: 1.2,
          }}
        >
          $ sello --release · 512×512 PNG
        </div>
        <div style={{ fontSize: 58, fontWeight: 900, lineHeight: 1.04, letterSpacing: -1.6 }}>
          Las <span style={{ color: '#FF6B1A' }}>8 imágenes</span> limpias del CLI
        </div>
      </div>

      <div style={{ display: 'grid', gridTemplateColumns: '1fr 1fr', gap: 18, perspective: 1000 }}>
        {TEST_IMAGES.map((item, idx) => {
          const pop = spring({
            frame: frame - (4 + idx * 6),
            fps,
            config: { damping: 12, stiffness: 260, mass: 0.65 },
          });
          const tilt = (1 - pop) * (idx % 2 === 0 ? -18 : 18);
          return (
            <div
              key={item.id}
              style={{
                opacity: Math.max(0, pop),
                transform: `rotateY(${tilt}deg) scale(${0.84 + pop * 0.16}) translateY(${(1 - pop) * 24}px)`,
                backgroundColor: 'rgba(24,24,27,0.96)',
                border: `2px solid ${item.accent}AA`,
                borderRadius: 20,
                padding: 15,
                display: 'flex',
                alignItems: 'center',
                gap: 15,
              }}
            >
              <div
                style={{
                  width: 118,
                  height: 118,
                  borderRadius: 14,
                  overflow: 'hidden',
                  flexShrink: 0,
                  border: `2px solid ${item.accent}`,
                }}
              >
                <CardThumb item={item} frame={frame} duration={duration} />
              </div>
              <div style={{ display: 'flex', flexDirection: 'column', gap: 5, minWidth: 0 }}>
                <span style={{ fontFamily: '"JetBrains Mono", monospace', fontSize: 21, fontWeight: 800, color: '#FAFAFA' }}>
                  {item.label}
                </span>
                <span style={{ fontSize: 18, color: '#A1A1AA', lineHeight: 1.18 }}>
                  {item.detail}
                </span>
                <span
                  style={{
                    alignSelf: 'flex-start',
                    marginTop: 4,
                    fontFamily: '"JetBrains Mono", monospace',
                    fontSize: 14,
                    fontWeight: 700,
                    color: item.accent,
                    backgroundColor: `${item.accent}22`,
                    borderRadius: 6,
                    padding: '2px 8px',
                  }}
                >
                  {item.license ? item.license : `Batería ${item.battery}`}
                </span>
              </div>
            </div>
          );
        })}
      </div>

      <div
        style={{
          backgroundColor: 'rgba(255,107,26,0.14)',
          border: '1px solid rgba(255,107,26,0.55)',
          borderRadius: 16,
          padding: '14px 22px',
          fontFamily: '"JetBrains Mono", monospace',
          fontSize: 21,
          color: '#FED7AA',
          textAlign: 'center',
        }}
      >
        Batería 2: Wikimedia Commons → Lanczos 512×512 PNG
      </div>
    </div>
  );
};
