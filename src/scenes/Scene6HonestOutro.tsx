// Escena 6: Honestidad técnica (dónde pierde) + pregunta directa para impulsar comentarios y Parte 2.
import React from 'react';
import { Img, interpolate, spring, staticFile, useCurrentFrame, useVideoConfig } from 'remotion';

interface SceneProps {
  duration: number;
}

export const Scene6HonestOutro: React.FC<SceneProps> = ({ duration }) => {
  const frame = useCurrentFrame();
  const { fps } = useVideoConfig();

  const inA = spring({ frame, fps, config: { damping: 13, stiffness: 220 } });
  const inB = spring({ frame: frame - Math.round(duration * 0.28), fps, config: { damping: 12, stiffness: 230 } });
  const z = interpolate(frame, [0, duration], [1.04, 1.2], { extrapolateRight: 'clamp' });
  const ctaBounce = Math.sin(frame * 0.22) * 5;

  return (
    <div style={{ width: '100%', height: '100%', display: 'flex', flexDirection: 'column', justifyContent: 'center', gap: 30 }}>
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
          // SIGUE EN EXPERIMENTO
        </div>
        <div style={{ fontSize: 64, fontWeight: 900, lineHeight: 1.03, letterSpacing: -1.8 }}>
          ¿Dónde todavía <span style={{ color: '#F59E0B' }}>PIERDE</span>?
        </div>
      </div>

      <div style={{ display: 'grid', gridTemplateColumns: '1fr 1fr', gap: 22, opacity: inA, transform: `translateY(${(1 - inA) * 26}px)` }}>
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
              border: `2px solid ${c.color}99`,
              borderRadius: 24,
              padding: 18,
              display: 'flex',
              flexDirection: 'column',
              gap: 12,
            }}
          >
            <div style={{ width: '100%', aspectRatio: '1 / 1', borderRadius: 16, overflow: 'hidden' }}>
              <Img src={staticFile(c.src)} style={{ width: '100%', height: '100%', objectFit: 'cover', transform: `scale(${z})` }} />
            </div>
            <span style={{ fontFamily: '"JetBrains Mono", monospace', fontSize: 21, fontWeight: 800, color: '#FAFAFA' }}>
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

      {/* CTA interactivo para retención y comentarios */}
      <div
        style={{
          opacity: Math.max(0, inB),
          transform: `translateY(${(1 - inB) * 28}px)`,
          background: 'linear-gradient(90deg, rgba(255,107,26,0.26), rgba(34,211,238,0.22))',
          border: '3px solid rgba(255,107,26,0.85)',
          borderRadius: 24,
          padding: '24px 28px',
          display: 'flex',
          alignItems: 'center',
          justifyContent: 'space-between',
          gap: 18,
        }}
      >
        <div>
          <div style={{ fontSize: 33, fontWeight: 900, color: '#FAFAFA', lineHeight: 1.15 }}>
            ¿Con qué imagen probamos?
          </div>
          <div style={{ fontFamily: '"JetBrains Mono", monospace', fontSize: 20, color: '#FED7AA', marginTop: 8 }}>
            1º AV1 · 2º WebP · 3º Sello v1 (MIT/Apache-2.0)
          </div>
        </div>
        <div
          style={{
            transform: `translateY(${ctaBounce}px)`,
            fontFamily: '"JetBrains Mono", monospace',
            fontSize: 25,
            fontWeight: 900,
            color: '#09090B',
            backgroundColor: '#FF6B1A',
            borderRadius: 14,
            padding: '12px 18px',
            whiteSpace: 'nowrap',
          }}
        >
          COMENTA ↓
        </div>
      </div>
    </div>
  );
};
