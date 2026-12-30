// Escena 5: Carrera animada de barras en portrait_512 q=45 con conteo en vivo y estallido de chispas.
import React from 'react';
import { Img, interpolate, spring, staticFile, useCurrentFrame, useVideoConfig } from 'remotion';
import { PORTRAIT_Q45_BARS } from '../data/benchmarks';

interface SceneProps {
  duration: number;
}

const SPARKS = Array.from({ length: 12 }, (_, i) => ({
  angle: (i / 12) * Math.PI * 2,
  dist: 70 + (i % 3) * 32,
  color: i % 2 === 0 ? '#34D399' : '#FF6B1A',
}));

export const Scene5AchievementBars: React.FC<SceneProps> = ({ duration }) => {
  const frame = useCurrentFrame();
  const { fps } = useVideoConfig();

  const maxKb = 185.52;
  const winAt = Math.round(duration * 0.44);
  const stampPop = spring({ frame: frame - winAt, fps, config: { damping: 11, stiffness: 260 } });
  const thumbZoom = interpolate(frame, [0, duration], [1.0, 1.24], { extrapolateRight: 'clamp' });
  const burstProgress = frame >= winAt ? interpolate(frame, [winAt, winAt + 22], [0, 1], { extrapolateRight: 'clamp' }) : 0;

  return (
    <div style={{ width: '100%', height: '100%', display: 'flex', flexDirection: 'column', justifyContent: 'center', gap: 28 }}>
      <div style={{ display: 'flex', alignItems: 'center', gap: 24 }}>
        <div
          style={{
            width: 144,
            height: 144,
            borderRadius: 24,
            overflow: 'hidden',
            border: '3px solid #FB7185',
            flexShrink: 0,
          }}
        >
          <Img
            src={staticFile('bench/portrait_512.png')}
            style={{ width: '100%', height: '100%', objectFit: 'cover', transform: `scale(${thumbZoom})` }}
          />
        </div>
        <div>
          <div
            style={{
              fontFamily: '"JetBrains Mono", monospace',
              fontSize: 23,
              fontWeight: 700,
              color: '#34D399',
              marginBottom: 6,
            }}
          >
            CLI q=45 · portrait_512
          </div>
          <div style={{ fontSize: 58, fontWeight: 900, lineHeight: 1.03, letterSpacing: -1.6 }}>
            <span style={{ color: '#FF6B1A' }}>Sello v1</span> contra todos
          </div>
        </div>
      </div>

      <div
        style={{
          position: 'relative',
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
            frame: frame - (4 + idx * 10),
            fps,
            config: { damping: 14, stiffness: 200 },
          });
          const clampedGrow = Math.max(0, Math.min(1.02, grow));
          const targetPct = Math.max(14, Math.sqrt(bar.kb / maxKb) * 100);
          const barWidth = targetPct * Math.min(1, clampedGrow);
          const displayKb = (bar.kb * Math.min(1, Math.max(0, grow))).toFixed(2);
          return (
            <div key={bar.name} style={{ display: 'flex', flexDirection: 'column', gap: 8 }}>
              <div style={{ display: 'flex', justifyContent: 'space-between', alignItems: 'baseline' }}>
                <div style={{ display: 'flex', alignItems: 'center', gap: 12 }}>
                  <span style={{ fontSize: 32, fontWeight: 800, color: bar.isWinner ? '#FF6B1A' : '#FAFAFA' }}>
                    {bar.name}
                  </span>
                  <span style={{ fontFamily: '"JetBrains Mono", monospace', fontSize: 21, color: '#A1A1AA' }}>
                    {bar.tag} · {bar.psnr}
                  </span>
                </div>
                <span
                  style={{
                    fontFamily: '"JetBrains Mono", monospace',
                    fontSize: 34,
                    fontWeight: 900,
                    color: bar.isWinner ? '#34D399' : '#E4E4E7',
                  }}
                >
                  {displayKb} KB
                </span>
              </div>
              <div style={{ height: 38, borderRadius: 12, backgroundColor: 'rgba(255,255,255,0.08)', overflow: 'hidden', position: 'relative' }}>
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

        {frame >= winAt && (
          <div style={{ position: 'relative' }}>
            {/* Chispas de celebración deterministas */}
            {burstProgress > 0 && burstProgress < 1 && SPARKS.map((sp, i) => (
              <div
                key={i}
                style={{
                  position: 'absolute',
                  right: 84,
                  top: 32,
                  width: 11,
                  height: 11,
                  borderRadius: '50%',
                  backgroundColor: sp.color,
                  opacity: 1 - burstProgress,
                  transform: `translate(${Math.cos(sp.angle) * sp.dist * burstProgress}px, ${Math.sin(sp.angle) * sp.dist * burstProgress}px) scale(${1 - burstProgress * 0.5})`,
                  pointerEvents: 'none',
                }}
              />
            ))}
            <div
              style={{
                display: 'flex',
                alignItems: 'center',
                justifyContent: 'space-between',
                backgroundColor: 'rgba(16,185,129,0.18)',
                border: '2px solid #10B981',
                borderRadius: 18,
                padding: '16px 24px',
                transform: `scale(${interpolate(stampPop, [0, 1], [1.18, 1])})`,
                opacity: Math.min(1, stampPop * 1.6),
              }}
            >
              <span style={{ fontSize: 28, fontWeight: 800, color: '#D1FAE5' }}>
                Sello v1 supera a WebP y JPEG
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
