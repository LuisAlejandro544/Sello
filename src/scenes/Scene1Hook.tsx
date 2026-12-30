// Escena 1: Gancho de curiosidad honesto ("¿Crear mi propio formato en Rust?"), sin clickbait.
import React from 'react';
import { Easing, Img, interpolate, spring, staticFile, useCurrentFrame, useVideoConfig } from 'remotion';

interface SceneProps {
  duration: number;
}

export const Scene1Hook: React.FC<SceneProps> = ({ duration }) => {
  const frame = useCurrentFrame();
  const { fps } = useVideoConfig();

  const tagIn = spring({ frame, fps, config: { damping: 14, stiffness: 250 } });
  const titleIn = spring({ frame: frame - 4, fps, config: { damping: 12, stiffness: 220, mass: 0.78 } });
  const cardIn = spring({ frame: frame - 14, fps, config: { damping: 13, stiffness: 210 } });
  const badgePop = spring({ frame: frame - Math.round(duration * 0.48), fps, config: { damping: 11, stiffness: 260 } });

  const countStart = Math.round(duration * 0.22);
  const countEnd = Math.round(duration * 0.62);
  const countProgress = interpolate(frame, [countStart, countEnd], [0, 1], {
    extrapolateLeft: 'clamp',
    extrapolateRight: 'clamp',
  });
  const eased = Easing.out(Easing.cubic)(countProgress);
  const currentKb = (129.84 - eased * (129.84 - 14.81)).toFixed(1);
  const spinDeg = frame * 1.4;
  const imgZoom = interpolate(frame, [0, duration], [1.0, 1.2], { extrapolateRight: 'clamp' });
  const floatY = Math.sin(frame * 0.1) * 7;

  return (
    <div style={{ width: '100%', height: '100%', display: 'flex', flexDirection: 'column', justifyContent: 'center', gap: 30 }}>
      {/* Etiqueta honesta de experimento */}
      <div
        style={{
          alignSelf: 'flex-start',
          opacity: tagIn,
          transform: `translateY(${(1 - tagIn) * -18}px)`,
          fontFamily: '"JetBrains Mono", monospace',
          fontSize: 25,
          fontWeight: 800,
          color: '#22D3EE',
          backgroundColor: 'rgba(34,211,238,0.14)',
          border: '2px solid rgba(34,211,238,0.65)',
          borderRadius: 12,
          padding: '8px 20px',
          letterSpacing: 1.5,
        }}
      >
        // EXPERIMENTO · DÍA 01 EN RUST
      </div>

      {/* Pregunta gancho (atrae curiosidad sin prometer de más) */}
      <div
        style={{
          transform: `scale(${0.88 + titleIn * 0.12}) translateY(${(1 - titleIn) * 28}px)`,
          opacity: titleIn,
        }}
      >
        <div
          style={{
            fontSize: 78,
            fontWeight: 900,
            lineHeight: 1.0,
            letterSpacing: -2.2,
            color: '#FAFAFA',
          }}
        >
          ¿Crear mi propio
          <br />
          formato de{' '}
          <span
            style={{
              color: '#FF6B1A',
              backgroundColor: 'rgba(255,107,26,0.16)',
              borderRadius: 16,
              padding: '2px 14px',
            }}
          >
            stickers
          </span>
          ?
        </div>
        <div
          style={{
            marginTop: 22,
            fontSize: 34,
            fontWeight: 600,
            color: '#D4D4D8',
            lineHeight: 1.28,
          }}
        >
          Sigue siendo prototipo, pero en <span style={{ color: '#22D3EE', fontWeight: 800 }}>CLI</span> ya pasó esto:
        </div>
      </div>

      {/* Tarjeta hero con sticker animado girando suavemente + contador en vivo */}
      <div
        style={{
          transform: `scale(${0.9 + cardIn * 0.1}) translateY(${(1 - cardIn) * 32}px)`,
          opacity: Math.max(0, cardIn),
          backgroundColor: 'rgba(24,24,27,0.96)',
          border: `3px solid ${countProgress > 0.7 ? '#34D399' : '#FF6B1A'}`,
          borderRadius: 30,
          padding: '28px 30px',
          display: 'flex',
          alignItems: 'center',
          gap: 28,
        }}
      >
        {/* Recorte circular con aro punteado giratorio */}
        <div style={{ position: 'relative', width: 204, height: 204, flexShrink: 0, display: 'flex', alignItems: 'center', justifyContent: 'center' }}>
          <div
            style={{
              position: 'absolute',
              inset: 0,
              borderRadius: '50%',
              border: '3px dashed rgba(52,211,153,0.75)',
              transform: `rotate(${spinDeg}deg)`,
            }}
          />
          <div
            style={{
              width: 172,
              height: 172,
              borderRadius: 26,
              overflow: 'hidden',
              backgroundImage:
                'linear-gradient(45deg, #27272A 25%, transparent 25%), linear-gradient(-45deg, #27272A 25%, transparent 25%), linear-gradient(45deg, transparent 75%, #27272A 75%), linear-gradient(-45deg, transparent 75%, #27272A 75%)',
              backgroundSize: '22px 22px',
              backgroundPosition: '0 0, 0 11px, 11px -11px, -11px 0px',
              backgroundColor: '#18181B',
              display: 'flex',
              alignItems: 'center',
              justifyContent: 'center',
              transform: `translateY(${floatY}px)`,
              border: '2px solid #34D399',
            }}
          >
            <div style={{ width: 136, height: 136, borderRadius: '50%', overflow: 'hidden', border: '3px solid #34D399' }}>
              <Img src={staticFile('cat_preview.jpg')} style={{ width: '100%', height: '100%', objectFit: 'cover', transform: `scale(${imgZoom})` }} />
            </div>
          </div>
        </div>

        <div style={{ flex: 1, minWidth: 0 }}>
          <div style={{ fontFamily: '"JetBrains Mono", monospace', fontSize: 22, color: '#A1A1AA', fontWeight: 700, marginBottom: 6 }}>
            cat_alpha_512 · CLI q=45
          </div>
          <div style={{ display: 'flex', alignItems: 'baseline', gap: 12 }}>
            <span
              style={{
                fontFamily: '"JetBrains Mono", monospace',
                fontSize: 80,
                fontWeight: 900,
                letterSpacing: -2.6,
                color: countProgress > 0.7 ? '#34D399' : '#FAFAFA',
                lineHeight: 1,
              }}
            >
              {currentKb}
            </span>
            <span style={{ fontFamily: '"JetBrains Mono", monospace', fontSize: 32, fontWeight: 700, color: '#A1A1AA' }}>KB</span>
          </div>
          <div style={{ marginTop: 14, height: 20, borderRadius: 99, backgroundColor: 'rgba(255,255,255,0.08)', overflow: 'hidden' }}>
            <div
              style={{
                height: '100%',
                width: `${100 - eased * 88.6}%`,
                borderRadius: 99,
                background: countProgress > 0.7 ? 'linear-gradient(90deg, #10B981, #34D399)' : 'linear-gradient(90deg, #EF4444, #FF6B1A)',
              }}
            />
          </div>
          <div style={{ marginTop: 12, display: 'flex', alignItems: 'center', justifyContent: 'space-between', gap: 8 }}>
            <span style={{ fontFamily: '"JetBrains Mono", monospace', fontSize: 19, color: '#D4D4D8' }}>
              GIF 129.8 → <span style={{ color: '#FF6B1A', fontWeight: 800 }}>Sello v1</span>
            </span>
            {frame >= Math.round(duration * 0.48) && (
              <span
                style={{
                  transform: `scale(${interpolate(badgePop, [0, 1], [1.45, 1])})`,
                  fontFamily: '"JetBrains Mono", monospace',
                  fontSize: 22,
                  fontWeight: 900,
                  color: '#052E16',
                  backgroundColor: '#34D399',
                  borderRadius: 10,
                  padding: '4px 12px',
                }}
              >
                8.8×
              </span>
            )}
          </div>
        </div>
      </div>

      {/* Aviso de transparencia */}
      <div
        style={{
          fontFamily: '"JetBrains Mono", monospace',
          fontSize: 22,
          color: '#A1A1AA',
          textAlign: 'center',
        }}
      >
        100% código propio en Rust · Sin WebP/VP9 por dentro
      </div>
    </div>
  );
};
