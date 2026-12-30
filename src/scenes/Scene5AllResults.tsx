// Escena 5: Resultados reales de LAS 8 imágenes del video (2 tandas de 4) + tiempos encode/decode.
import React from 'react';
import { Img, interpolate, spring, staticFile, useCurrentFrame, useVideoConfig } from 'remotion';
import bench from '../data/real_bench.json';

interface SceneProps {
  duration: number;
}

export const Scene5AllResults: React.FC<SceneProps> = ({ duration }) => {
  const frame = useCurrentFrame();
  const { fps } = useVideoConfig();

  const half = Math.max(1, Math.floor(duration / 2));
  const page = frame < half ? 0 : 1;
  const localFrame = frame - page * half;
  const slice = bench.results.slice(page * 4, page * 4 + 4);
  const headIn = spring({ frame: localFrame, fps, config: { damping: 14, stiffness: 230 } });

  return (
    <div style={{ width: '100%', height: '100%', display: 'flex', flexDirection: 'column', justifyContent: 'center', gap: 22 }}>
      <div style={{ display: 'flex', justifyContent: 'space-between', alignItems: 'flex-end', opacity: headIn }}>
        <div>
          <div style={{ fontFamily: '"JetBrains Mono", monospace', fontSize: 22, fontWeight: 800, color: '#34D399', marginBottom: 6 }}>
            BENCHMARK REAL · q=45 · {page === 0 ? 'BATERÍA 1 (1–4)' : 'BATERÍA 2 (5–8)'}
          </div>
          <div style={{ fontSize: 54, fontWeight: 900, lineHeight: 1.04, letterSpacing: -1.5 }}>
            Todas las <span style={{ color: '#FF6B1A' }}>8 pruebas</span>
          </div>
        </div>
        <div style={{ fontFamily: '"JetBrains Mono", monospace', fontSize: 24, fontWeight: 900, color: '#09090B', backgroundColor: '#22D3EE', borderRadius: 10, padding: '6px 14px' }}>
          {page + 1}/2
        </div>
      </div>

      {/* 4 tarjetas con miniatura + KB reales + tiempos reales */}
      <div style={{ display: 'flex', flexDirection: 'column', gap: 16 }}>
        {slice.map((r, i) => {
          const pop = spring({ frame: localFrame - (4 + i * 7), fps, config: { damping: 13, stiffness: 240 } });
          const wins = r.deltaWebpPct <= 0;
          const barMax = Math.max(r.selloKb, r.webpKb, 1);
          const sPct = Math.min(100, (r.selloKb / barMax) * 100) * Math.max(0, Math.min(1, pop));
          const wPct = Math.min(100, (r.webpKb / barMax) * 100) * Math.max(0, Math.min(1, pop));
          const z = interpolate(localFrame, [0, half], [1.0, 1.15], { extrapolateRight: 'clamp' });

          return (
            <div
              key={r.id}
              style={{
                opacity: Math.max(0, pop),
                transform: `translateX(${(1 - pop) * 38}px)`,
                backgroundColor: 'rgba(24,24,27,0.96)',
                border: `2px solid ${wins ? 'rgba(52,211,153,0.75)' : 'rgba(245,158,11,0.65)'}`,
                borderRadius: 22,
                padding: '16px 20px',
                display: 'flex',
                alignItems: 'center',
                gap: 18,
              }}
            >
              <div style={{ width: 108, height: 108, borderRadius: 16, overflow: 'hidden', border: `2px solid ${r.accent}`, flexShrink: 0, backgroundColor: '#18181B' }}>
                <Img src={staticFile(r.srcRel)} style={{ width: '100%', height: '100%', objectFit: 'cover', transform: `scale(${z})` }} />
              </div>

              <div style={{ flex: 1, minWidth: 0, display: 'flex', flexDirection: 'column', gap: 7 }}>
                <div style={{ display: 'flex', justifyContent: 'space-between', alignItems: 'center', gap: 10 }}>
                  <span style={{ fontFamily: '"JetBrains Mono", monospace', fontSize: 23, fontWeight: 900, color: '#FAFAFA' }}>{r.label}</span>
                  <span
                    style={{
                      fontFamily: '"JetBrains Mono", monospace',
                      fontSize: 20,
                      fontWeight: 900,
                      color: wins ? '#052E16' : '#451A03',
                      backgroundColor: wins ? '#34D399' : '#FBBF24',
                      borderRadius: 8,
                      padding: '3px 10px',
                    }}
                  >
                    {r.deltaWebpPct > 0 ? '+' : ''}{r.deltaWebpPct.toFixed(1)}% vs WP
                  </span>
                </div>

                {/* Mini barras comparativas Sello vs WebP */}
                <div style={{ display: 'flex', flexDirection: 'column', gap: 5 }}>
                  <div style={{ display: 'flex', alignItems: 'center', gap: 10 }}>
                    <span style={{ fontFamily: '"JetBrains Mono", monospace', fontSize: 17, color: '#FF6B1A', width: 58, fontWeight: 800 }}>Sello</span>
                    <div style={{ flex: 1, height: 13, borderRadius: 99, backgroundColor: 'rgba(255,255,255,0.08)', overflow: 'hidden' }}>
                      <div style={{ height: '100%', width: `${sPct}%`, borderRadius: 99, background: 'linear-gradient(90deg, #FF6B1A, #FBBF24)' }} />
                    </div>
                    <span style={{ fontFamily: '"JetBrains Mono", monospace', fontSize: 18, color: '#FAFAFA', width: 104, textAlign: 'right', fontWeight: 800 }}>
                      {r.selloKb.toFixed(2)} KB
                    </span>
                  </div>
                  <div style={{ display: 'flex', alignItems: 'center', gap: 10 }}>
                    <span style={{ fontFamily: '"JetBrains Mono", monospace', fontSize: 17, color: '#94A3B8', width: 58, fontWeight: 700 }}>WebP</span>
                    <div style={{ flex: 1, height: 13, borderRadius: 99, backgroundColor: 'rgba(255,255,255,0.08)', overflow: 'hidden' }}>
                      <div style={{ height: '100%', width: `${wPct}%`, borderRadius: 99, backgroundColor: '#94A3B8' }} />
                    </div>
                    <span style={{ fontFamily: '"JetBrains Mono", monospace', fontSize: 18, color: '#A1A1AA', width: 104, textAlign: 'right', fontWeight: 700 }}>
                      {r.webpKb.toFixed(2)} KB
                    </span>
                  </div>
                </div>

                {/* Tiempos reales y comparativa GIF */}
                <div style={{ display: 'flex', justifyContent: 'space-between', fontFamily: '"JetBrains Mono", monospace', fontSize: 16, color: '#A1A1AA' }}>
                  <span>Enc <strong style={{ color: '#E4E4E7' }}>{r.encodeMs.toFixed(0)}ms</strong> · Dec <strong style={{ color: '#34D399' }}>{r.decodeMs.toFixed(1)}ms</strong></span>
                  <span>GIF {r.gifKb.toFixed(0)} KB ({r.vsGifX.toFixed(1)}×)</span>
                </div>
              </div>
            </div>
          );
        })}
      </div>

      {/* Total acumulado de las 8 imágenes */}
      <div
        style={{
          backgroundColor: 'rgba(255,107,26,0.14)',
          border: '2px solid rgba(255,107,26,0.6)',
          borderRadius: 18,
          padding: '14px 22px',
          display: 'flex',
          justifyContent: 'space-between',
          fontFamily: '"JetBrains Mono", monospace',
          fontSize: 20,
          fontWeight: 800,
        }}
      >
        <span style={{ color: '#FED7AA' }}>TOTAL 8 IMGS:</span>
        <span style={{ color: '#FF6B1A' }}>Sello {bench.summary.totalSelloKb.toFixed(1)}K</span>
        <span style={{ color: '#CBD5E1' }}>WebP {bench.summary.totalWebpKb.toFixed(1)}K</span>
        <span style={{ color: '#FCA5A5' }}>GIF {bench.summary.totalGifKb.toFixed(0)}K</span>
      </div>
    </div>
  );
};
