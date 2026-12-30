// Escena 2 (3.4s – 7.8s, 132 frames): Por qué NO se usaron memes en las pruebas principales.
import React from 'react';
import { Img, interpolate, spring, staticFile, useCurrentFrame, useVideoConfig } from 'remotion';

export const Scene2NoMemes: React.FC = () => {
  const frame = useCurrentFrame();
  const { fps } = useVideoConfig();

  const cardIn = spring({ frame, fps, config: { damping: 14, stiffness: 210 } });
  const stampDrop = spring({ frame: frame - 30, fps, config: { damping: 10, stiffness: 300, mass: 0.9 } });
  const infoIn = spring({ frame: frame - 52, fps, config: { damping: 14, stiffness: 190 } });
  const noteIn = spring({ frame: frame - 82, fps, config: { damping: 14, stiffness: 200 } });

  const shake =
    frame >= 31 && frame <= 38
      ? Math.sin(frame * 4.2) * interpolate(frame, [31, 38], [10, 0])
      : 0;

  return (
    <div style={{ width: '100%', height: '100%', display: 'flex', flexDirection: 'column', justifyContent: 'center', gap: 36, transform: `translateX(${shake}px)` }}>
      <div>
        <div
          style={{
            fontFamily: '"JetBrains Mono", monospace',
            fontSize: 28,
            fontWeight: 700,
            color: '#EF4444',
            letterSpacing: 1.5,
            marginBottom: 10,
          }}
        >
          // ACLARACIÓN HONESTA
        </div>
        <div style={{ fontSize: 66, fontWeight: 800, lineHeight: 1.04, letterSpacing: -1.6 }}>
          ¿Por qué NO usamos <span style={{ color: '#EF4444' }}>memes</span>?
        </div>
      </div>

      <div
        style={{
          position: 'relative',
          transform: `scale(${0.9 + cardIn * 0.1})`,
          opacity: cardIn,
          backgroundColor: '#18181B',
          border: '3px solid rgba(239,68,68,0.75)',
          borderRadius: 28,
          padding: 24,
          display: 'flex',
          gap: 26,
          alignItems: 'center',
          overflow: 'hidden',
        }}
      >
        <div
          style={{
            position: 'relative',
            width: 270,
            height: 270,
            borderRadius: 20,
            overflow: 'hidden',
            flexShrink: 0,
            border: '2px solid rgba(255,255,255,0.14)',
          }}
        >
          {/* Imagen real degradada previamente con FFmpeg (sin blur costoso en render) */}
          <Img
            src={staticFile('cat_meme_bad.jpg')}
            style={{ width: '100%', height: '100%', objectFit: 'cover', imageRendering: 'pixelated' }}
          />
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
              backgroundColor: 'rgba(0,0,0,0.86)',
              color: '#FCA5A5',
              borderRadius: 8,
              padding: '4px 6px',
            }}
          >
            JPEG ×4 recomprimido
          </div>
        </div>

        <div style={{ display: 'flex', flexDirection: 'column', gap: 14 }}>
          <span style={{ fontSize: 36, fontWeight: 800, color: '#FAFAFA', lineHeight: 1.15 }}>
            Mala calidad de origen
          </span>
          <span style={{ fontSize: 28, color: '#A1A1AA', lineHeight: 1.32 }}>
            Resolución baja, ruido, bordes sucios y compresión previa.
          </span>
        </div>

        {frame >= 30 && (
          <div
            style={{
              position: 'absolute',
              top: 108,
              left: 14,
              transform: `rotate(-14deg) scale(${interpolate(stampDrop, [0, 1], [2.1, 1])})`,
              opacity: Math.min(1, stampDrop * 1.5),
              border: '5px solid #FF2D55',
              color: '#FF2D55',
              backgroundColor: 'rgba(9,9,11,0.92)',
              borderRadius: 12,
              padding: '6px 16px',
              fontSize: 29,
              fontWeight: 900,
              letterSpacing: 1.8,
            }}
          >
            DESCARTADO
          </div>
        )}
      </div>

      <div
        style={{
          opacity: Math.max(0, infoIn),
          transform: `translateY(${(1 - infoIn) * 32}px)`,
          backgroundColor: 'rgba(24,24,27,0.94)',
          borderLeft: '8px solid #22D3EE',
          borderRadius: 20,
          padding: '26px 32px',
          fontSize: 34,
          fontWeight: 600,
          lineHeight: 1.32,
          color: '#E4E4E7',
        }}
      >
        Medir un códec con una imagen ya destruida produce{' '}
        <span style={{ color: '#22D3EE', fontWeight: 800 }}>datos falsos</span>.
      </div>

      <div
        style={{
          opacity: Math.max(0, noteIn),
          transform: `translateY(${(1 - noteIn) * 24}px)`,
          backgroundColor: 'rgba(255,255,255,0.06)',
          border: '1px solid rgba(255,255,255,0.16)',
          borderRadius: 18,
          padding: '20px 26px',
          display: 'flex',
          alignItems: 'center',
          justifyContent: 'space-between',
          gap: 18,
        }}
      >
        <span style={{ fontFamily: '"JetBrains Mono", monospace', fontSize: 23, color: '#FBBF24', fontWeight: 700 }}>
          NOTA: 1 prueba histórica
        </span>
        <span style={{ fontFamily: '"JetBrains Mono", monospace', fontSize: 23, color: '#D4D4D8' }}>
          "OSTIAS" · 228×221
        </span>
      </div>
    </div>
  );
};
