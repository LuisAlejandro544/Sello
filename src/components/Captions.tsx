// Subtítulos cinéticos estilo karaoke (palabra activa resaltada) en zona segura inferior de TikTok.
import React from 'react';
import { interpolate, spring, useCurrentFrame, useVideoConfig } from 'remotion';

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

  const span = Math.max(1, active.to - active.from);
  const local = frame - active.from;
  const pop = spring({
    frame: local,
    fps,
    config: { damping: 13, stiffness: 280, mass: 0.65 },
  });
  const accent = active.color ?? '#FF6B1A';
  const words = active.text.split(' ');
  const activeWordIdx = Math.min(
    words.length - 1,
    Math.floor(interpolate(local, [0, span * 0.88], [0, words.length], { extrapolateRight: 'clamp' }))
  );
  const hlTokens = new Set((active.highlight ?? '').toLowerCase().split(/\s+/).map((t) => t.replace(/[.,:!?¡¿]/g, '')).filter(Boolean));

  return (
    <div
      style={{
        position: 'absolute',
        left: 56,
        right: 84,
        bottom: 146,
        display: 'flex',
        justifyContent: 'center',
      }}
    >
      <div
        style={{
          transform: `translateY(${(1 - pop) * 24}px) scale(${0.9 + pop * 0.1})`,
          opacity: Math.min(1, pop * 1.5),
          backgroundColor: 'rgba(9,9,11,0.95)',
          border: `3px solid ${accent}CC`,
          borderRadius: 22,
          padding: '18px 28px',
          textAlign: 'center',
          maxWidth: 910,
          display: 'flex',
          flexWrap: 'wrap',
          justifyContent: 'center',
          gap: '6px 11px',
        }}
      >
        {words.map((word, idx) => {
          const isReached = idx <= activeWordIdx;
          const isCurrent = idx === activeWordIdx;
          const cleanWord = word.replace(/[.,:!?¡¿]/g, '').toLowerCase();
          const isKey = hlTokens.has(cleanWord);
          return (
            <span
              key={idx}
              style={{
                fontSize: 39,
                fontWeight: isKey || isCurrent ? 800 : 700,
                lineHeight: 1.18,
                color: isKey ? accent : isReached ? '#FFFFFF' : 'rgba(255,255,255,0.42)',
                backgroundColor: isKey && isReached ? `${accent}26` : 'transparent',
                borderRadius: 8,
                padding: isKey ? '0px 7px' : '0px 1px',
                transform: isCurrent ? 'scale(1.07)' : 'scale(1)',
                display: 'inline-block',
              }}
            >
              {word}
            </span>
          );
        })}
      </div>
    </div>
  );
};
