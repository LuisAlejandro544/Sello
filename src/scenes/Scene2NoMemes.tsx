// Escena 2: Por qué descartamos memes de internet (impacto con onda expansiva + scanline + nota honesta).
import React from 'react';
import { Img, interpolate, spring, staticFile, useCurrentFrame, useVideoConfig } from 'remotion';

interface SceneProps {
  duration: number;
}

export const Scene2NoMemes: React.FC<SceneProps> = ({ duration }) => {
  const frame = useCurrentFrame();
  const { fps } = useVideoConfig();

  const stampAt = Math.round(duration * 0.24);
  const infoAt = Math.round(duration * 0.44);
  const noteAt = Math.round(duration * 0.66);

  const cardIn = spring({ frame, fps, config: { damping: 13, stiffness: 220 } });
  const stampDrop = spring({ frame: frame - stampAt, fps, config: { damping: 9, stiffness: 290, mass: 0.85 } });
  const infoIn = spring({ frame: frame - infoAt, fps, config: { damping: 14, stiffness: 210 } });
  const noteIn = spring({ frame: frame - noteAt, fps, config: { damping: 14, stiffness: 210 } });

  const badZoom = interpolate(frame, [0, duration], [1.0, 1.28], { extrapolateRight: 'clamp' });
  const shake = frame >= stampAt && frame <= stampAt + 8 ? Math.sin((frame - stampAt) * 4.5) * interpolate(frame, [stampAt, stampAt + 8], [13, 0]) : 0;
  const ringScale = frame >= stampAt ? interpolate(frame, [stampAt, stampAt + 18], [0.4, 2.1], { extrapolateRight: 'clamp' }) : 0;
  const ringOpacity = frame >= stampAt ? interpolate(frame, [stampAt, stampAt + 18], [0.75, 0], { extrapolateRight: 'clamp' }) : 0;
  const scanY = (frame * 6) % 280;

  return (
    <div
      style={{
        width: '100%',
        height: '100%',
        display: 'flex',
        flexDirection: 'column',
        justifyContent: 'center',
        gap: 32,
        transform: `translateX(${shake}px)`,
      }}
    >
      <div>
        <div
          style={{
            fontFamily: '"JetBrains Mono", monospace',
            fontSize: 26,
            fontWeight: 700,
            color: '#EF4444',
            letterSpacing: 1.5,
            marginBottom: 8,
          }}
        >
          // REGLA #1 DEL BENCHMARK
        </div>
        <div style={{ fontSize: 68, fontWeight: 900, lineHeight: 1.03, letterSpacing: -1.8 }}>
          ¿Por qué NO usamos <span style={{ color: '#EF4444' }}>memes</span>?
        </div>
      </div>

      <div
        style={{
          position: 'relative',
          transform: `scale(${0.9 + cardIn * 0.1})`,
          opacity: cardIn,
          backgroundColor: '#18181B',
          border: '3px solid rgba(239,68,68,0.8)',
          borderRadius: 28,
          padding: 26,
          display: 'flex',
          gap: 28,
          alignItems: 'center',
          overflow: 'hidden',
        }}
      >
        {/* Onda expansiva al sellar DESCARTADO */}
        {ringOpacity > 0 && (
          <div
            style={{
              position: 'absolute',
              left: 76,
              top: 76,
              width: 180,
              height: 180,
              borderRadius: '50%',
              border: '6px solid #FF2D55',
              opacity: ringOpacity,
              transform: `scale(${ringScale})`,
              pointerEvents: 'none',
            }}
          />
        )}

        <div
          style={{
            position: 'relative',
            width: 276,
            height: 276,
            borderRadius: 22,
            overflow: 'hidden',
            flexShrink: 0,
            border: '2px solid rgba(255,255,255,0.18)',
          }}
        >
          <Img
            src={staticFile('cat_meme_bad.jpg')}
            style={{
              width: '100%',
              height: '100%',
              objectFit: 'cover',
              imageRendering: 'pixelated',
              transform: `scale(${badZoom})`,
            }}
          />
          {/* Línea de escaneo animada */}
          <div
            style={{
              position: 'absolute',
              left: 0,
              right: 0,
              top: scanY,
              height: 4,
              backgroundColor: 'rgba(239,68,68,0.75)',
            }}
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
              backgroundColor: 'rgba(0,0,0,0.88)',
              color: '#FCA5A5',
              borderRadius: 8,
              padding: '5px 8px',
            }}
          >
            JPEG ×4 recomprimido
          </div>
          {frame >= stampAt && (
            <div
              style={{
                position: 'absolute',
                top: 104,
                left: 10,
                right: 10,
                textAlign: 'center',
                transform: `rotate(-14deg) scale(${interpolate(stampDrop, [0, 1], [2.4, 1])})`,
                opacity: Math.min(1, stampDrop * 1.5),
                border: '5px solid #FF2D55',
                color: '#FF2D55',
                backgroundColor: 'rgba(9,9,11,0.92)',
                borderRadius: 12,
                padding: '6px 10px',
                fontSize: 28,
                fontWeight: 900,
                letterSpacing: 1.6,
              }}
            >
              DESCARTADO
            </div>
          )}
        </div>

        <div style={{ display: 'flex', flexDirection: 'column', gap: 14 }}>
          <span style={{ fontSize: 38, fontWeight: 800, color: '#FAFAFA', lineHeight: 1.15 }}>
            Ya vienen destruidos
          </span>
          <span style={{ fontSize: 28, color: '#A1A1AA', lineHeight: 1.3 }}>
            Baja resolución, ruido y compresión repetida de redes.
          </span>
        </div>
      </div>

      <div
        style={{
          opacity: Math.max(0, infoIn),
          transform: `translateY(${(1 - infoIn) * 28}px)`,
          backgroundColor: 'rgba(24,24,27,0.94)',
          borderLeft: '8px solid #22D3EE',
          borderRadius: 20,
          padding: '24px 30px',
          fontSize: 34,
          fontWeight: 600,
          lineHeight: 1.3,
          color: '#E4E4E7',
        }}
      >
        Medir un códec con una imagen rota da <span style={{ color: '#22D3EE', fontWeight: 800 }}>datos falsos</span>.
      </div>

      <div
        style={{
          opacity: Math.max(0, noteIn),
          transform: `translateY(${(1 - noteIn) * 24}px)`,
          backgroundColor: 'rgba(255,255,255,0.06)',
          border: '1px solid rgba(255,255,255,0.16)',
          borderRadius: 18,
          padding: '18px 24px',
          display: 'flex',
          alignItems: 'center',
          justifyContent: 'space-between',
          gap: 16,
        }}
      >
        <span style={{ fontFamily: '"JetBrains Mono", monospace', fontSize: 22, color: '#FBBF24', fontWeight: 700 }}>
          NOTA: 1 prueba histórica
        </span>
        <span style={{ fontFamily: '"JetBrains Mono", monospace', fontSize: 22, color: '#D4D4D8' }}>
          "OSTIAS" · 228×221
        </span>
      </div>
    </div>
  );
};
