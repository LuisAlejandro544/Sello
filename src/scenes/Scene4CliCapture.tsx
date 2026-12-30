// Escena 4: "Y no lo digo yo, lo dice la CLI" + captura real PNG de la salida de consola del runner.
import React from 'react';
import { Img, interpolate, spring, staticFile, useCurrentFrame, useVideoConfig } from 'remotion';
import bench from '../data/real_bench.json';

interface SceneProps {
  duration: number;
}

export const Scene4CliCapture: React.FC<SceneProps> = ({ duration }) => {
  const frame = useCurrentFrame();
  const { fps } = useVideoConfig();

  const headIn = spring({ frame, fps, config: { damping: 13, stiffness: 230 } });
  const termIn = spring({ frame: frame - 8, fps, config: { damping: 14, stiffness: 200 } });
  const chipIn = spring({ frame: frame - Math.round(duration * 0.46), fps, config: { damping: 12, stiffness: 240 } });

  const zoom = interpolate(frame, [0, duration], [1.0, 1.11], { extrapolateRight: 'clamp' });
  const panY = interpolate(frame, [0, duration], [12, -26], { extrapolateRight: 'clamp' });

  return (
    <div style={{ width: '100%', height: '100%', display: 'flex', flexDirection: 'column', justifyContent: 'center', gap: 24 }}>
      <div style={{ opacity: headIn, transform: `translateY(${(1 - headIn) * -18}px)` }}>
        <div style={{ fontFamily: '"JetBrains Mono", monospace', fontSize: 23, fontWeight: 800, color: '#34D399', letterSpacing: 1.4, marginBottom: 6 }}>
          // CAPTURA REAL DE TERMINAL · {bench.cliVersion.toUpperCase()}
        </div>
        <div style={{ fontSize: 56, fontWeight: 900, lineHeight: 1.04, letterSpacing: -1.6 }}>
          Y no lo digo yo,
          <br />
          <span style={{ color: '#22D3EE' }}>lo dice la CLI</span>
        </div>
      </div>

      {/* Captura PNG real generada directamente desde stdout de GitHub Actions */}
      <div
        style={{
          transform: `scale(${0.92 + termIn * 0.08})`,
          opacity: Math.max(0, termIn),
          borderRadius: 24,
          overflow: 'hidden',
          border: '3px solid rgba(52,211,153,0.85)',
          backgroundColor: '#0A0C10',
          boxShadow: '0 24px 60px rgba(0,0,0,0.65)',
        }}
      >
        <Img
          src={staticFile('bench/cli_capture.png')}
          style={{
            width: '100%',
            height: 'auto',
            display: 'block',
            transform: `scale(${zoom}) translateY(${panY}px)`,
          }}
        />
      </div>

      {/* Resumen de tiempos reales de ejecución */}
      <div
        style={{
          opacity: Math.max(0, chipIn),
          transform: `translateY(${(1 - chipIn) * 20}px)`,
          display: 'grid',
          gridTemplateColumns: '1fr 1fr 1fr',
          gap: 14,
        }}
      >
        {[
          { k: 'ENCODE PROM.', v: `${bench.summary.avgEncMs.toFixed(0)} ms`, c: '#FF6B1A' },
          { k: 'DECODE PROM.', v: `${bench.summary.avgDecMs.toFixed(1)} ms`, c: '#34D399' },
          { k: 'GANA A WEBP', v: `${bench.summary.winsVsWebp}/8 imgs`, c: '#22D3EE' },
        ].map((st) => (
          <div
            key={st.k}
            style={{
              backgroundColor: 'rgba(24,24,27,0.96)',
              border: `2px solid ${st.c}99`,
              borderRadius: 18,
              padding: '14px 16px',
              textAlign: 'center',
            }}
          >
            <div style={{ fontFamily: '"JetBrains Mono", monospace', fontSize: 16, color: '#A1A1AA', fontWeight: 700 }}>{st.k}</div>
            <div style={{ fontFamily: '"JetBrains Mono", monospace', fontSize: 30, color: st.c, fontWeight: 900, marginTop: 4 }}>{st.v}</div>
          </div>
        ))}
      </div>
    </div>
  );
};
