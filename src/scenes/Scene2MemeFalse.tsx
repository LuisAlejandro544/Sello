// Escena 2: Primer meme real probado por el usuario ("OSTIAS" 228×221 JPEG) y por qué daba resultados falsos.
import React from 'react';
import { Img, interpolate, spring, staticFile, useCurrentFrame, useVideoConfig } from 'remotion';
import bench from '../data/real_bench.json';

interface SceneProps {
  duration: number;
}

export const Scene2MemeFalse: React.FC<SceneProps> = ({ duration }) => {
  const frame = useCurrentFrame();
  const { fps } = useVideoConfig();

  const stampAt = Math.round(duration * 0.24);
  const dataAt = Math.round(duration * 0.44);
  const cardIn = spring({ frame, fps, config: { damping: 13, stiffness: 220 } });
  const stampDrop = spring({ frame: frame - stampAt, fps, config: { damping: 9, stiffness: 290, mass: 0.85 } });
  const dataIn = spring({ frame: frame - dataAt, fps, config: { damping: 14, stiffness: 210 } });

  const zoom = interpolate(frame, [0, duration], [1.0, 1.24], { extrapolateRight: 'clamp' });
  const shake = frame >= stampAt && frame <= stampAt + 8 ? Math.sin((frame - stampAt) * 4.5) * interpolate(frame, [stampAt, stampAt + 8], [13, 0]) : 0;
  const ringScale = frame >= stampAt ? interpolate(frame, [stampAt, stampAt + 18], [0.4, 2.2], { extrapolateRight: 'clamp' }) : 0;
  const ringOpacity = frame >= stampAt ? interpolate(frame, [stampAt, stampAt + 18], [0.75, 0], { extrapolateRight: 'clamp' }) : 0;
  const scanY = (frame * 6) % 290;
  const m = bench.meme;

  return (
    <div style={{ width: '100%', height: '100%', display: 'flex', flexDirection: 'column', justifyContent: 'center', gap: 30, transform: `translateX(${shake}px)` }}>
      <div>
        <div style={{ fontFamily: '"JetBrains Mono", monospace', fontSize: 25, fontWeight: 700, color: '#EF4444', letterSpacing: 1.4, marginBottom: 8 }}>
          // PRIMERA PRUEBA REAL (DESCARTADA)
        </div>
        <div style={{ fontSize: 64, fontWeight: 900, lineHeight: 1.03, letterSpacing: -1.7 }}>
          Esto daba <span style={{ color: '#EF4444' }}>datos falsos</span>
        </div>
      </div>

      <div
        style={{
          position: 'relative',
          transform: `scale(${0.9 + cardIn * 0.1})`,
          opacity: cardIn,
          backgroundColor: '#18181B',
          border: '3px solid rgba(239,68,68,0.85)',
          borderRadius: 28,
          padding: 24,
          display: 'flex',
          gap: 26,
          alignItems: 'center',
          overflow: 'hidden',
        }}
      >
        {ringOpacity > 0 && (
          <div
            style={{
              position: 'absolute',
              left: 72,
              top: 72,
              width: 185,
              height: 185,
              borderRadius: '50%',
              border: '6px solid #FF2D55',
              opacity: ringOpacity,
              transform: `scale(${ringScale})`,
              pointerEvents: 'none',
            }}
          />
        )}

        <div style={{ position: 'relative', width: 290, height: 290, borderRadius: 22, overflow: 'hidden', flexShrink: 0, border: '2px solid rgba(255,255,255,0.2)' }}>
          <Img
            src={staticFile(m.srcRel)}
            style={{ width: '100%', height: '100%', objectFit: 'cover', transform: `scale(${zoom})` }}
          />
          <div style={{ position: 'absolute', left: 0, right: 0, top: scanY, height: 4, backgroundColor: 'rgba(239,68,68,0.8)' }} />
          <div
            style={{
              position: 'absolute',
              bottom: 10,
              left: 10,
              right: 10,
              textAlign: 'center',
              fontFamily: '"JetBrains Mono", monospace',
              fontSize: 18,
              fontWeight: 700,
              backgroundColor: 'rgba(0,0,0,0.88)',
              color: '#FCA5A5',
              borderRadius: 8,
              padding: '5px 8px',
            }}
          >
            {m.dims} · JPEG {m.origKb.toFixed(2)} KB
          </div>
          {frame >= stampAt && (
            <div
              style={{
                position: 'absolute',
                top: 106,
                left: 8,
                right: 8,
                textAlign: 'center',
                transform: `rotate(-13deg) scale(${interpolate(stampDrop, [0, 1], [2.4, 1])})`,
                opacity: Math.min(1, stampDrop * 1.5),
                border: '5px solid #FF2D55',
                color: '#FF2D55',
                backgroundColor: 'rgba(9,9,11,0.92)',
                borderRadius: 12,
                padding: '6px 8px',
                fontSize: 24,
                fontWeight: 900,
                letterSpacing: 1.3,
              }}
            >
              NO SIRVE
            </div>
          )}
        </div>

        <div style={{ display: 'flex', flexDirection: 'column', gap: 14 }}>
          <span style={{ fontSize: 38, fontWeight: 900, color: '#FAFAFA', lineHeight: 1.12 }}>
            Meme "OSTIAS"
          </span>
          <span style={{ fontSize: 27, color: '#D4D4D8', lineHeight: 1.3 }}>
            Primera imagen probada en Sello. Resolución mínima y ya destruida en JPEG.
          </span>
          <span style={{ fontFamily: '"JetBrains Mono", monospace', fontSize: 21, color: '#FCA5A5', fontWeight: 700 }}>
            Menos de 1/4 del área de 512×512
          </span>
        </div>
      </div>

      {/* Resultado real de la CLI sobre ese mismo meme */}
      <div
        style={{
          opacity: Math.max(0, dataIn),
          transform: `translateY(${(1 - dataIn) * 28}px)`,
          backgroundColor: 'rgba(24,24,27,0.95)',
          borderLeft: '8px solid #F59E0B',
          borderRadius: 20,
          padding: '22px 26px',
          display: 'flex',
          flexDirection: 'column',
          gap: 10,
        }}
      >
        <div style={{ fontFamily: '"JetBrains Mono", monospace', fontSize: 20, color: '#FBBF24', fontWeight: 800 }}>
          Benchmark real sobre ese meme (q=45):
        </div>
        <div style={{ display: 'flex', justifyContent: 'space-between', fontFamily: '"JetBrains Mono", monospace', fontSize: 25, fontWeight: 800 }}>
          <span style={{ color: '#D4D4D8' }}>Orig {m.origKb.toFixed(1)}K</span>
          <span style={{ color: '#FF6B1A' }}>Sello {m.selloKb.toFixed(2)}K</span>
          <span style={{ color: '#94A3B8' }}>WebP {m.webpKb.toFixed(2)}K</span>
          <span style={{ color: '#34D399' }}>{m.decodeMs.toFixed(1)}ms</span>
        </div>
        <div style={{ fontSize: 24, color: '#A1A1AA' }}>
          Por eso cambiamos a <span style={{ color: '#22D3EE', fontWeight: 800 }}>8 imágenes PNG limpias</span> en 512×512.
        </div>
      </div>
    </div>
  );
};
