// Escena 6: Balance honesto + aviso claro de que aún NO está para uso público, pero se seguirá mejorando.
import React from 'react';
import { Img, interpolate, spring, staticFile, useCurrentFrame, useVideoConfig } from 'remotion';
import bench from '../data/real_bench.json';

interface SceneProps {
  duration: number;
}

export const Scene6HonestOutro: React.FC<SceneProps> = ({ duration }) => {
  const frame = useCurrentFrame();
  const { fps } = useVideoConfig();

  const inA = spring({ frame, fps, config: { damping: 13, stiffness: 220 } });
  const inB = spring({ frame: frame - Math.round(duration * 0.25), fps, config: { damping: 12, stiffness: 230 } });
  const z = interpolate(frame, [0, duration], [1.04, 1.2], { extrapolateRight: 'clamp' });
  const ctaBounce = Math.sin(frame * 0.22) * 5;

  const best = bench.summary.bestVsWebp;
  const worst = bench.summary.worstVsWebp;
  const bestItem = bench.results.find((r) => r.label === best.label) ?? bench.results[4];
  const worstItem = bench.results.find((r) => r.label === worst.label) ?? bench.results[2];

  return (
    <div style={{ width: '100%', height: '100%', display: 'flex', flexDirection: 'column', justifyContent: 'center', gap: 28 }}>
      <div>
        <div style={{ fontFamily: '"JetBrains Mono", monospace', fontSize: 24, fontWeight: 800, color: '#F59E0B', marginBottom: 8, letterSpacing: 1.2 }}>
          // AVISO DE ESTADO REAL
        </div>
        <div style={{ fontSize: 60, fontWeight: 900, lineHeight: 1.04, letterSpacing: -1.6 }}>
          Aún <span style={{ color: '#F59E0B' }}>NO está listo</span>
          <br />
          para uso público
        </div>
      </div>

      {/* Mejor y peor resultado REAL frente a WebP */}
      <div style={{ display: 'grid', gridTemplateColumns: '1fr 1fr', gap: 20, opacity: inA, transform: `translateY(${(1 - inA) * 26}px)` }}>
        {[
          { tag: 'MEJOR vs WebP', item: bestItem, color: '#34D399' },
          { tag: 'AÚN PIERDE AQUÍ', item: worstItem, color: '#F59E0B' },
        ].map(({ tag, item, color }) => (
          <div
            key={tag}
            style={{
              backgroundColor: 'rgba(24,24,27,0.96)',
              border: `2px solid ${color}AA`,
              borderRadius: 24,
              padding: 18,
              display: 'flex',
              flexDirection: 'column',
              gap: 10,
            }}
          >
            <div style={{ fontFamily: '"JetBrains Mono", monospace', fontSize: 17, fontWeight: 900, color }}>{tag}</div>
            <div style={{ width: '100%', aspectRatio: '1 / 1', borderRadius: 16, overflow: 'hidden', backgroundColor: '#18181B' }}>
              <Img src={staticFile(item.srcRel)} style={{ width: '100%', height: '100%', objectFit: 'cover', transform: `scale(${z})` }} />
            </div>
            <span style={{ fontFamily: '"JetBrains Mono", monospace', fontSize: 20, fontWeight: 800, color: '#FAFAFA' }}>{item.label}</span>
            <span style={{ fontFamily: '"JetBrains Mono", monospace', fontSize: 18, color, fontWeight: 800 }}>
              {item.selloKb.toFixed(2)}K vs {item.webpKb.toFixed(2)}K ({item.deltaWebpPct > 0 ? '+' : ''}{item.deltaWebpPct.toFixed(1)}%)
            </span>
          </div>
        ))}
      </div>

      <div
        style={{
          opacity: Math.max(0, inB),
          transform: `translateY(${(1 - inB) * 28}px)`,
          background: 'linear-gradient(90deg, rgba(255,107,26,0.24), rgba(34,211,238,0.20))',
          border: '3px solid rgba(255,107,26,0.85)',
          borderRadius: 24,
          padding: '22px 26px',
          display: 'flex',
          alignItems: 'center',
          justifyContent: 'space-between',
          gap: 16,
        }}
      >
        <div>
          <div style={{ fontSize: 31, fontWeight: 900, color: '#FAFAFA', lineHeight: 1.15 }}>
            Se seguirá mejorando
          </div>
          <div style={{ fontFamily: '"JetBrains Mono", monospace', fontSize: 19, color: '#FED7AA', marginTop: 6 }}>
            Código abierto MIT/Apache-2.0 · ¿Qué imagen probamos?
          </div>
        </div>
        <div
          style={{
            transform: `translateY(${ctaBounce}px)`,
            fontFamily: '"JetBrains Mono", monospace',
            fontSize: 24,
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
