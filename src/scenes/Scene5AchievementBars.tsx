// Escena 5: Carrera de barras portrait_512 (q=45) donde Sello v1 vence a WebP, JPEG y GIF.
import React from 'react';
import { Img, interpolate, spring, staticFile, useCurrentFrame, useVideoConfig } from 'remotion';
import { PORTRAIT_Q45_BARS } from '../data/benchmarks';

interface SceneProps {
  duration: number;
}

export const Scene5AchievementBars: React.FC<SceneProps> = ({ duration }) => {
  const frame = useCurrentFrame();
  const { fps } = useVideoConfig();

  const stampPop = spring({ frame: frame - 90, fps, config: { damping: 10, stiffness: 250, mass: 0.85 } });
  const zoomPulse = interpolate(frame, [0, duration], [1.0, 1.045], { extrapolateRight: 'clamp' });
  const maxKb = 185.52;

  return (
    <div
      style={{
        width: '100%',
        height: '100%',
        display: 'flex',
        flexDirection: 'column',
        justifyContent: 'center',
        gap: 28,
        transform: `scale(${zoomPulse})`,
      }}
    >
      <div style={{ display: 'flex', alignItems: 'center', gap: 22 }}>
        <div
          style={{
            width: 112,
            height: 112,
            borderRadius: 22,
            overflow: 'hidden',
            border: '3px solid #FF6B1A',
            flexShrink: 0,
          }}
        >
          <Img src={staticFile('bench/portrait_512.png')} style={{ width: '100%', height: '100%', objectFit: 'cover' }} />
        </div>
        <div>
          <div
            style={{
              fontFamily: '"JetBrains Mono", monospace',
              fontSize: 24,
              fontWeight: 700,
              color: '#34D399',
              marginBottom: 6,
            }}
          >
            RESULTADO CLI · portrait_512
          </div>
          <div style={{ fontSize: 58, fontWeight: 800, lineHeight: 1.04, letterSpacing: -1.4 }}>
            <span style={{ color: '#FF6B1A' }}>Sello v1</span> contra todos
          </div>
        </div>
      </div>

      <div
        style={{
          backgroundColor: 'rgba(24,24,27,0.96)',
          border: '2px solid rgba(255,255,255,0.14)',
          borderRadius: 28,
          padding: '28px 30px',
          display: 'flex',
          flexDirection: 'column',
          gap: 24,
        }}
      >
        {PORTRAIT_Q45_BARS.map((bar, idx) => {
          const grow = spring({
            frame: frame - (10 + idx * 16),
            fps,
            config: { damping: 14, stiffness: 170 },
          });
          const targetPct = Math.max(14, Math.sqrt(bar.kb / maxKb) * 100);
          const barWidth = targetPct * Math.max(0, grow);

          return (
            <div key={bar.name} style={{ display: 'flex', flexDirection: 'column', gap: 8 }}>
              <div style={{ display: 'flex', justifyContent: 'space-between', alignItems: 'baseline' }}>
                <div style={{ display: 'flex', alignItems: 'center', gap: 12 }}>
                  <span style={{ fontSize: 32, fontWeight: 800, color: bar.isWinner ? '#FF6B1A' : '#FAFAFA' }}>
                    {bar.name}
                  </span>
                  <span style={{ fontFamily: '"JetBrains Mono", monospace', fontSize: 22, color: '#A1A1AA' }}>
                    {bar.tag} · {bar.psnr}
                  </span>
                </div>
                <span
                  style={{
                    fontFamily: '"JetBrains Mono", monospace',
                    fontSize: 34,
                    fontWeight: 800,
                    color: bar.isWinner ? '#34D399' : '#E4E4E7',
                  }}
                >
                  {bar.kb.toFixed(2)} KB
                </span>
              </div>

              <div style={{ height: 38, borderRadius: 12, backgroundColor: 'rgba(255,255,255,0.08)', overflow: 'hidden' }}>
                <div
                  style={{
                    height: '100%',
                    width: `${barWidth}%`,
                    borderRadius: 12,
                    background: bar.isWinner ? 'linear-gradient(90deg, #FF6B1A, #FBBF24)' : bar.color,
                  }}
                />
              </div>
            </div>
          );
        })}

        <div style={{ fontFamily: '"JetBrains Mono", monospace', fontSize: 18, color: '#71717A', textAlign: 'right' }}>
          * Escala visual √ proporcional · valores exactos en KB
        </div>

        {frame >= 90 && (
          <div
            style={{
              display: 'flex',
              alignItems: 'center',
              justifyContent: 'space-between',
              backgroundColor: 'rgba(16,185,129,0.16)',
              border: '2px solid #10B981',
              borderRadius: 18,
              padding: '16px 24px',
              transform: `scale(${interpolate(stampPop, [0, 1], [1.14, 1])})`,
              opacity: Math.min(1, stampPop * 1.5),
            }}
          >
            <span style={{ fontSize: 28, fontWeight: 800, color: '#D1FAE5' }}>
              Sello v1 gana a WebP y JPEG
            </span>
            <span
              style={{
                fontFamily: '"JetBrains Mono", monospace',
                fontSize: 30,
                fontWeight: 900,
                color: '#052E16',
                backgroundColor: '#34D399',
                borderRadius: 12,
                padding: '6px 16px',
              }}
            >
              −17.5%
            </span>
          </div>
        )}
      </div>

      <div style={{ display: 'flex', gap: 14, flexWrap: 'wrap' }}>
        {['100% ENTEROS', 'DECODE ~12 ms', '204 KB WASM'].map((chip) => (
          <div
            key={chip}
            style={{
              fontFamily: '"JetBrains Mono", monospace',
              fontSize: 22,
              fontWeight: 700,
              color: '#22D3EE',
              backgroundColor: 'rgba(34,211,238,0.14)',
              border: '1px solid rgba(34,211,238,0.5)',
              borderRadius: 12,
              padding: '10px 18px',
            }}
          >
            {chip}
          </div>
        ))}
      </div>
    </div>
  );
};
