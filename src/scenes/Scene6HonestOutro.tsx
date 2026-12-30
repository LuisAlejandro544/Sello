// Escena 6: Honestidad técnica (dónde todavía pierde Sello v1) + cierre en loop hacia Parte 2.
import React from 'react';
import { Img, interpolate, spring, staticFile, useCurrentFrame, useVideoConfig } from 'remotion';

interface SceneProps {
  duration: number;
}

export const Scene6HonestOutro: React.FC<SceneProps> = ({ duration }) => {
  const frame = useCurrentFrame();
  const { fps } = useVideoConfig();

  const inA = spring({ frame, fps, config: { damping: 14, stiffness: 200 } });
  const inB = spring({ frame: frame - 20, fps, config: { damping: 14, stiffness: 200 } });
  const z = interpolate(frame, [0, duration], [1.0, 1.14], { extrapolateRight: 'clamp' });

  return (
    <div style={{ width: '100%', height: '100%', display: 'flex', flexDirection: 'column', justifyContent: 'center', gap: 32 }}>
      <div>
        <div
          style={{
            fontFamily: '"JetBrains Mono", monospace',
            fontSize: 25,
            fontWeight: 700,
            color: '#F59E0B',
            marginBottom: 8,
            letterSpacing: 1.2,
          }}
        >
          // HONESTIDAD TÉCNICA
        </div>
        <div style={{ fontSize: 64, fontWeight: 800, lineHeight: 1.04, letterSpacing: -1.6 }}>
          ¿Dónde todavía <span style={{ color: '#F59E0B' }}>PIERDE</span>?
        </div>
      </div>

      <div style={{ display: 'grid', gridTemplateColumns: '1fr 1fr', gap: 22, opacity: inA, transform: `translateY(${(1 - inA) * 28}px)` }}>
        {[
          {
            label: 'city_512 · q=45',
            src: 'bench/city_512.png',
            sello: '39.74 KB · 28.9 dB',
            webp: 'WebP: 39.47 KB · 29.8 dB',
            color: '#38BDF8',
          },
          {
            label: 'macaw_512 · q=45',
            src: 'bench/macaw_512.png',
            sello: '41.89 KB · 29.7 dB',
            webp: 'WebP: 43.60 KB · 30.2 dB',
            color: '#F43F5E',
          },
        ].map((c) => (
          <div
            key={c.label}
            style={{
              backgroundColor: 'rgba(24,24,27,0.96)',
              border: `2px solid ${c.color}88`,
              borderRadius: 24,
              padding: 18,
              display: 'flex',
              flexDirection: 'column',
              gap: 14,
            }}
          >
            <div style={{ width: '100%', aspectRatio: '1 / 1', borderRadius: 16, overflow: 'hidden' }}>
              <Img src={staticFile(c.src)} style={{ width: '100%', height: '100%', objectFit: 'cover', transform: `scale(${z})` }} />
            </div>
            <span style={{ fontFamily: '"JetBrains Mono", monospace', fontSize: 22, fontWeight: 800, color: '#FAFAFA' }}>
              {c.label}
            </span>
            <span style={{ fontFamily: '"JetBrains Mono", monospace', fontSize: 18, color: '#FF6B1A', fontWeight: 700 }}>
              Sello v1: {c.sello}
            </span>
            <span style={{ fontFamily: '"JetBrains Mono", monospace', fontSize: 17, color: '#A1A1AA' }}>
              {c.webp}
            </span>
          </div>
        ))}
      </div>

      <div
        style={{
          opacity: Math.max(0, inB),
          transform: `translateY(${(1 - inB) * 28}px)`,
          background: 'linear-gradient(90deg, rgba(255,107,26,0.22), rgba(34,211,238,0.18))',
          border: '2px solid rgba(255,107,26,0.75)',
          borderRadius: 22,
          padding: '24px 28px',
          display: 'flex',
          alignItems: 'center',
          justifyContent: 'space-between',
          gap: 18,
        }}
      >
        <div>
          <div style={{ fontSize: 34, fontWeight: 800, color: '#FAFAFA' }}>1º AV1 · 2º WebP · 3º Sello v1</div>
          <div style={{ fontFamily: '"JetBrains Mono", monospace', fontSize: 21, color: '#FED7AA', marginTop: 6 }}>
            MIT / Apache-2.0 · Parte 2: cómo mejorarlo
          </div>
        </div>
        <span style={{ fontFamily: '"JetBrains Mono", monospace', fontSize: 30, fontWeight: 900, color: '#FF6B1A' }}>
          PARTE 2 →
        </span>
      </div>
    </div>
  );
};
