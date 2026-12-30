// Escena 1: Hook explosivo con Sello v1, tachado GIF, zoom sutil en recorte alfa y contador real.
import React from 'react';
import { Img, interpolate, spring, staticFile, useCurrentFrame, useVideoConfig } from 'remotion';

interface SceneProps {
  duration: number;
}

export const Scene1Hook: React.FC<SceneProps> = ({ duration }) => {
  const frame = useCurrentFrame();
  const { fps } = useVideoConfig();

  const punchIn = spring({ frame, fps, config: { damping: 12, stiffness: 210, mass: 0.85 } });
  const slashProgress = interpolate(frame, [20, 32], [0, 1], { extrapolateLeft: 'clamp', extrapolateRight: 'clamp' });
  const shake = frame >= 24 && frame <= 34 ? Math.sin(frame * 3.8) * interpolate(frame, [24, 34], [14, 0]) : 0;

  const showCard = spring({ frame: frame - 36, fps, config: { damping: 13, stiffness: 185 } });
  const countProgress = interpolate(frame, [50, Math.min(duration - 35, 145)], [0, 1], {
    extrapolateLeft: 'clamp',
    extrapolateRight: 'clamp',
  });
  const easedCount = 1 - Math.pow(1 - countProgress, 3);
  const currentKb = (129.84 - (129.84 - 14.81) * easedCount).toFixed(1);

  // Zoom suave tipo cámara sobre la tarjeta principal durante toda la escena
  const camZoom = interpolate(frame, [0, duration], [1.0, 1.06], { extrapolateRight: 'clamp' });
  const cmdText = '$ sello bench --cli --v1'.slice(
    0,
    Math.floor(interpolate(frame, [0, 42], [0, 26], { extrapolateRight: 'clamp' }))
  );

  return (
    <div
      style={{
        width: '100%',
        height: '100%',
        display: 'flex',
        flexDirection: 'column',
        justifyContent: 'center',
        gap: 36,
        transform: `scale(${camZoom}) translateX(${shake}px)`,
      }}
    >
      <div
        style={{
          alignSelf: 'flex-start',
          backgroundColor: '#18181B',
          border: '2px solid rgba(34,211,238,0.55)',
          borderRadius: 18,
          padding: '14px 26px',
        }}
      >
        <span style={{ fontFamily: '"JetBrains Mono", monospace', fontSize: 28, fontWeight: 700, color: '#22D3EE' }}>
          {cmdText}
          <span style={{ opacity: frame % 16 < 8 ? 1 : 0 }}>█</span>
        </span>
      </div>

      <div style={{ transform: `scale(${0.88 + punchIn * 0.12})`, transformOrigin: 'left center' }}>
        <div
          style={{
            fontSize: 102,
            fontWeight: 800,
            lineHeight: 0.96,
            letterSpacing: -2.5,
            color: '#FAFAFA',
          }}
        >
          DEJA DE
          <br />
          USAR{' '}
          <span style={{ position: 'relative', display: 'inline-block', color: '#EF4444' }}>
            GIF
            <span
              style={{
                position: 'absolute',
                left: -10,
                right: -10,
                top: '50%',
                height: 16,
                backgroundColor: '#FF2D55',
                borderRadius: 99,
                transform: `rotate(-8deg) scaleX(${slashProgress})`,
                transformOrigin: 'left center',
              }}
            />
          </span>
        </div>

        <div style={{ marginTop: 22, fontSize: 45, fontWeight: 700, lineHeight: 1.18, color: '#D4D4D8' }}>
          <span style={{ color: '#FF6B1A' }}>Sello v1</span> en Rust lo aplasta hasta{' '}
          <span
            style={{
              color: '#09090B',
              backgroundColor: '#FF6B1A',
              padding: '4px 14px',
              borderRadius: 12,
              fontWeight: 800,
            }}
          >
            8.8×
          </span>
        </div>
      </div>

      <div
        style={{
          opacity: Math.max(0, showCard),
          transform: `translateY(${(1 - showCard) * 40}px) scale(${0.93 + showCard * 0.07})`,
          backgroundColor: 'rgba(24,24,27,0.96)',
          border: '3px solid rgba(255,107,26,0.75)',
          borderRadius: 28,
          padding: '28px 32px',
          display: 'flex',
          gap: 26,
          alignItems: 'center',
        }}
      >
        {/* Recorte alfa real con ligero zoom */}
        <div
          style={{
            width: 170,
            height: 170,
            borderRadius: 24,
            overflow: 'hidden',
            flexShrink: 0,
            backgroundImage:
              'linear-gradient(45deg, #27272A 25%, transparent 25%), linear-gradient(-45deg, #27272A 25%, transparent 25%), linear-gradient(45deg, transparent 75%, #27272A 75%), linear-gradient(-45deg, transparent 75%, #27272A 75%)',
            backgroundSize: '24px 24px',
            backgroundPosition: '0 0, 0 12px, 12px -12px, -12px 0px',
            backgroundColor: '#18181B',
            display: 'flex',
            alignItems: 'center',
            justifyContent: 'center',
            border: '2px solid #34D399',
          }}
        >
          <div
            style={{
              width: 138,
              height: 138,
              borderRadius: '50%',
              overflow: 'hidden',
              border: '3px solid #34D399',
              transform: `scale(${interpolate(frame, [36, duration], [1.0, 1.16], { extrapolateLeft: 'clamp', extrapolateRight: 'clamp' })})`,
            }}
          >
            <Img src={staticFile('cat_preview.jpg')} style={{ width: '100%', height: '100%', objectFit: 'cover' }} />
          </div>
        </div>

        <div style={{ flex: 1, minWidth: 0 }}>
          <div style={{ fontFamily: '"JetBrains Mono", monospace', fontSize: 22, color: '#A1A1AA', fontWeight: 700, marginBottom: 8 }}>
            cat_alpha_512 · CLI q=45
          </div>
          <div style={{ display: 'flex', alignItems: 'baseline', gap: 14 }}>
            <span
              style={{
                fontFamily: '"JetBrains Mono", monospace',
                fontSize: 78,
                fontWeight: 800,
                letterSpacing: -2.5,
                color: countProgress > 0.7 ? '#34D399' : '#FAFAFA',
                lineHeight: 1,
              }}
            >
              {currentKb}
            </span>
            <span style={{ fontFamily: '"JetBrains Mono", monospace', fontSize: 34, fontWeight: 700, color: '#A1A1AA' }}>
              KB
            </span>
          </div>
          <div style={{ marginTop: 16, height: 18, borderRadius: 99, backgroundColor: 'rgba(255,255,255,0.08)', overflow: 'hidden' }}>
            <div
              style={{
                height: '100%',
                width: `${100 - easedCount * 88.6}%`,
                borderRadius: 99,
                background:
                  countProgress > 0.7
                    ? 'linear-gradient(90deg, #10B981, #34D399)'
                    : 'linear-gradient(90deg, #EF4444, #FF6B1A)',
              }}
            />
          </div>
          <div style={{ marginTop: 10, fontFamily: '"JetBrains Mono", monospace', fontSize: 20, color: '#D4D4D8' }}>
            GIF 129.8 KB → <span style={{ color: '#FF6B1A', fontWeight: 800 }}>Sello v1 14.8 KB</span>
          </div>
        </div>
      </div>
    </div>
  );
};
