// Escena 3 (7.8s – 13.2s, 162 frames): Las 8 imágenes limpias 512×512 usadas en el CLI.
import React from 'react';
import { Img, spring, staticFile, useCurrentFrame, useVideoConfig } from 'remotion';
import { TEST_IMAGES, type TestImageCard } from '../data/benchmarks';

const CardThumb: React.FC<{ item: TestImageCard }> = ({ item }) => {
  if (item.kind === 'cat') {
    return <Img src={staticFile('cat_preview.jpg')} style={{ width: '100%', height: '100%', objectFit: 'cover' }} />;
  }
  if (item.kind === 'coffee') {
    return <Img src={staticFile('coffee_preview.jpg')} style={{ width: '100%', height: '100%', objectFit: 'cover' }} />;
  }
  if (item.kind === 'graphic') {
    return (
      <div
        style={{
          width: '100%',
          height: '100%',
          background: 'linear-gradient(135deg, #0EA5E9 0%, #22D3EE 52%, #F59E0B 100%)',
          display: 'flex',
          alignItems: 'center',
          justifyContent: 'center',
        }}
      >
        <div
          style={{
            width: 52,
            height: 52,
            borderRadius: 12,
            backgroundColor: '#09090B',
            border: '4px solid #FAFAFA',
            transform: 'rotate(14deg)',
          }}
        />
      </div>
    );
  }
  if (item.kind === 'alpha') {
    return (
      <div
        style={{
          width: '100%',
          height: '100%',
          backgroundImage:
            'linear-gradient(45deg, #27272A 25%, transparent 25%), linear-gradient(-45deg, #27272A 25%, transparent 25%), linear-gradient(45deg, transparent 75%, #27272A 75%), linear-gradient(-45deg, transparent 75%, #27272A 75%)',
          backgroundSize: '20px 20px',
          backgroundPosition: '0 0, 0 10px, 10px -10px, -10px 0px',
          backgroundColor: '#18181B',
          display: 'flex',
          alignItems: 'center',
          justifyContent: 'center',
        }}
      >
        <div
          style={{
            width: 72,
            height: 72,
            borderRadius: '50%',
            overflow: 'hidden',
            border: '3px solid #34D399',
          }}
        >
          <Img src={staticFile('cat_preview.jpg')} style={{ width: '100%', height: '100%', objectFit: 'cover' }} />
        </div>
      </div>
    );
  }

  const bgMap: Record<string, string> = {
    portrait: 'linear-gradient(135deg, #9F1239 0%, #FB7185 100%)',
    moss: 'linear-gradient(135deg, #14532D 0%, #4ADE80 100%)',
    macaw: 'linear-gradient(135deg, #DC2626 0%, #FACC15 55%, #2563EB 100%)',
    city: 'linear-gradient(135deg, #0F172A 0%, #0EA5E9 55%, #F43F5E 100%)',
  };
  const symbolMap: Record<string, string> = {
    portrait: '2.4K+',
    moss: 'MACRO',
    macaw: 'COLOR',
    city: 'NEÓN',
  };

  return (
    <div
      style={{
        width: '100%',
        height: '100%',
        background: bgMap[item.kind],
        display: 'flex',
        flexDirection: 'column',
        alignItems: 'center',
        justifyContent: 'center',
        gap: 4,
      }}
    >
      <span
        style={{
          fontFamily: '"JetBrains Mono", monospace',
          fontSize: 19,
          fontWeight: 800,
          color: '#FFFFFF',
          letterSpacing: 1,
        }}
      >
        {symbolMap[item.kind]}
      </span>
      <span
        style={{
          fontFamily: '"JetBrains Mono", monospace',
          fontSize: 13,
          fontWeight: 700,
          color: '#FFFFFF',
          backgroundColor: 'rgba(0,0,0,0.48)',
          padding: '2px 7px',
          borderRadius: 6,
        }}
      >
        PNG
      </span>
    </div>
  );
};

export const Scene3TestImages: React.FC = () => {
  const frame = useCurrentFrame();
  const { fps } = useVideoConfig();

  const headerIn = spring({ frame, fps, config: { damping: 14, stiffness: 220 } });

  return (
    <div style={{ width: '100%', height: '100%', display: 'flex', flexDirection: 'column', justifyContent: 'center', gap: 28 }}>
      <div style={{ opacity: headerIn, transform: `translateY(${(1 - headerIn) * -20}px)` }}>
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
        <div style={{ fontSize: 56, fontWeight: 800, lineHeight: 1.04, letterSpacing: -1.4 }}>
          Las <span style={{ color: '#FF6B1A' }}>8 imágenes</span> reales del CLI
        </div>
      </div>

      <div style={{ display: 'grid', gridTemplateColumns: '1fr 1fr', gap: 20, marginTop: 10 }}>
        {TEST_IMAGES.map((item, idx) => {
          const pop = spring({
            frame: frame - (10 + idx * 8),
            fps,
            config: { damping: 13, stiffness: 240, mass: 0.7 },
          });

          return (
            <div
              key={item.id}
              style={{
                opacity: Math.max(0, pop),
                transform: `scale(${0.86 + pop * 0.14}) translateY(${(1 - pop) * 26}px)`,
                backgroundColor: 'rgba(24,24,27,0.96)',
                border: `2px solid ${item.accent}77`,
                borderRadius: 20,
                padding: 18,
                display: 'flex',
                alignItems: 'center',
                gap: 14,
              }}
            >
              <div
                style={{
                  width: 110,
                  height: 110,
                  borderRadius: 14,
                  overflow: 'hidden',
                  flexShrink: 0,
                  border: `2px solid ${item.accent}`,
                }}
              >
                <CardThumb item={item} />
              </div>

              <div style={{ display: 'flex', flexDirection: 'column', gap: 4, minWidth: 0 }}>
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
          marginTop: 8,
          backgroundColor: 'rgba(255,107,26,0.14)',
          border: '1px solid rgba(255,107,26,0.55)',
          borderRadius: 16,
          padding: '14px 22px',
          fontFamily: '"JetBrains Mono", monospace',
          fontSize: 22,
          color: '#FED7AA',
          textAlign: 'center',
        }}
      >
        Batería 2: Wikimedia 2.4K–5.4K → Lanczos 512×512 PNG
      </div>
    </div>
  );
};
