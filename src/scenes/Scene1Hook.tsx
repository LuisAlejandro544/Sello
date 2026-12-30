// Escena 1 (0.0s – 3.4s, 102 frames): Hook explosivo de 3 capas para retención en TikTok.
import React from 'react';
import { interpolate, spring, useCurrentFrame, useVideoConfig } from 'remotion';

export const Scene1Hook: React.FC = () => {
  const frame = useCurrentFrame();
  const { fps } = useVideoConfig();

  const punchIn = spring({
    frame,
    fps,
    config: { damping: 12, stiffness: 220, mass: 0.8 },
  });

  const slashProgress = interpolate(frame, [18, 28], [0, 1], {
    extrapolateLeft: 'clamp',
    extrapolateRight: 'clamp',
  });
  const shake =
    frame >= 20 && frame <= 30
      ? Math.sin(frame * 3.8) * interpolate(frame, [20, 30], [16, 0])
      : 0;

  const countProgress = interpolate(frame, [34, 78], [0, 1], {
    extrapolateLeft: 'clamp',
    extrapolateRight: 'clamp',
  });
  const easedCount = 1 - Math.pow(1 - countProgress, 3);
  const currentKb = (129.84 - (129.84 - 14.81) * easedCount).toFixed(1);

  const terminalChars = Math.floor(
    interpolate(frame, [0, 36], [0, 29], {
      extrapolateLeft: 'clamp',
      extrapolateRight: 'clamp',
    })
  );
  const cmdText = '$ sello bench --cli --v4'.slice(0, terminalChars);
  const showCard = spring({
    frame: frame - 30,
    fps,
    config: { damping: 13, stiffness: 210 },
  });

  return (
    <div style={{ width: '100%', height: '100%', display: 'flex', flexDirection: 'column', justifyContent: 'center', gap: 40, transform: `translateX(${shake}px)` }}>
      <div
        style={{
          alignSelf: 'flex-start',
          backgroundColor: '#18181B',
          border: '2px solid rgba(34,211,238,0.55)',
          borderRadius: 18,
          padding: '16px 26px',
        }}
      >
        <span
          style={{
            fontFamily: '"JetBrains Mono", monospace',
            fontSize: 30,
            fontWeight: 700,
            color: '#22D3EE',
          }}
        >
          {cmdText}
          <span style={{ opacity: frame % 12 < 6 ? 1 : 0 }}>█</span>
        </span>
      </div>

      <div style={{ transform: `scale(${0.86 + punchIn * 0.14})`, transformOrigin: 'left center' }}>
        <div
          style={{
            fontSize: 104,
            fontWeight: 800,
            lineHeight: 0.98,
            letterSpacing: -2.2,
            color: '#F4F4F5',
            textTransform: 'uppercase',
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

        <div
          style={{
            marginTop: 22,
            fontSize: 48,
            fontWeight: 700,
            lineHeight: 1.18,
            color: '#D4D4D8',
          }}
        >
          Mi formato propio en <span style={{ color: '#FF6B1A' }}>Rust</span> lo aplasta hasta{' '}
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
          marginTop: 18,
          opacity: Math.max(0, showCard),
          transform: `translateY(${(1 - showCard) * 44}px) scale(${0.93 + showCard * 0.07})`,
          backgroundColor: 'rgba(24,24,27,0.96)',
          border: '3px solid rgba(255,107,26,0.75)',
          borderRadius: 28,
          padding: '32px 36px',
        }}
      >
        <div
          style={{
            display: 'flex',
            justifyContent: 'space-between',
            alignItems: 'center',
            marginBottom: 18,
          }}
        >
          <span
            style={{
              fontFamily: '"JetBrains Mono", monospace',
              fontSize: 26,
              color: '#A1A1AA',
              fontWeight: 700,
            }}
          >
            cat_alpha_512 · q=45
          </span>
          <span
            style={{
              fontFamily: '"JetBrains Mono", monospace',
              fontSize: 24,
              fontWeight: 700,
              color: '#34D399',
              backgroundColor: 'rgba(52,211,153,0.16)',
              borderRadius: 10,
              padding: '6px 14px',
            }}
          >
            512×512 PNG
          </span>
        </div>

        <div style={{ display: 'flex', alignItems: 'baseline', gap: 22 }}>
          <span
            style={{
              fontFamily: '"JetBrains Mono", monospace',
              fontSize: 98,
              fontWeight: 800,
              letterSpacing: -3,
              color: countProgress > 0.72 ? '#34D399' : '#FAFAFA',
              lineHeight: 1,
            }}
          >
            {currentKb}
          </span>
          <span
            style={{
              fontFamily: '"JetBrains Mono", monospace',
              fontSize: 42,
              fontWeight: 700,
              color: '#A1A1AA',
            }}
          >
            KB
          </span>
        </div>

        <div
          style={{
            marginTop: 22,
            height: 22,
            borderRadius: 99,
            backgroundColor: 'rgba(255,255,255,0.08)',
            overflow: 'hidden',
          }}
        >
          <div
            style={{
              height: '100%',
              width: `${100 - easedCount * 88.6}%`,
              borderRadius: 99,
              background:
                countProgress > 0.72
                  ? 'linear-gradient(90deg, #10B981, #34D399)'
                  : 'linear-gradient(90deg, #EF4444, #FF6B1A)',
            }}
          />
        </div>

        <div
          style={{
            marginTop: 14,
            display: 'flex',
            justifyContent: 'space-between',
            fontFamily: '"JetBrains Mono", monospace',
            fontSize: 24,
            color: '#A1A1AA',
          }}
        >
          <span>GIF 256: 129.84 KB</span>
          <span style={{ color: '#FF6B1A', fontWeight: 700 }}>Sello v4: 14.81 KB</span>
        </div>
      </div>
    </div>
  );
};
