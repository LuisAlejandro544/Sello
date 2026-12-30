// Subtítulos cinéticos grandes para TikTok (zona segura inferior, alto contraste).
import React from 'react';
import { spring, useCurrentFrame, useVideoConfig } from 'remotion';

interface CaptionsProps {
  lines: Array<{
    from: number;
    to: number;
    text: string;
    highlight?: string;
    color?: string;
  }>;
}

export const Captions: React.FC<CaptionsProps> = ({ lines }) => {
  const frame = useCurrentFrame();
  const { fps } = useVideoConfig();

  const active = lines.find((l) => frame >= l.from && frame < l.to);
  if (!active) return null;

  const pop = spring({
    frame: frame - active.from,
    fps,
    config: { damping: 14, stiffness: 260, mass: 0.7 },
  });

  const accent = active.color ?? '#FF6B1A';
  const parts = active.highlight ? active.text.split(active.highlight) : [active.text];

  return (
    <div
      style={{
        position: 'absolute',
        left: 56,
        right: 84,
        bottom: 148,
        display: 'flex',
        justifyContent: 'center',
      }}
    >
      <div
        style={{
          transform: `translateY(${(1 - pop) * 26}px) scale(${0.92 + pop * 0.08})`,
          opacity: Math.min(1, pop * 1.4),
          backgroundColor: 'rgba(9,9,11,0.94)',
          border: `3px solid ${accent}BB`,
          borderRadius: 22,
          padding: '18px 28px',
          textAlign: 'center',
          maxWidth: 900,
        }}
      >
        <span
          style={{
            fontSize: 38,
            fontWeight: 700,
            lineHeight: 1.2,
            letterSpacing: -0.5,
            color: '#FFFFFF',
          }}
        >
          {active.highlight && parts.length === 2 ? (
            <>
              {parts[0]}
              <span
                style={{
                  color: accent,
                  backgroundColor: `${accent}26`,
                  borderRadius: 10,
                  padding: '2px 10px',
                  fontWeight: 800,
                }}
              >
                {active.highlight}
              </span>
              {parts[1]}
            </>
          ) : (
            active.text
          )}
        </span>
      </div>
    </div>
  );
};
