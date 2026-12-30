// Escena 4: Zoom cinematográfico tipo Ken Burns sobre las 4 fotos reales de Wikimedia Commons.
import React from 'react';
import { Img, interpolate, spring, staticFile, useCurrentFrame, useVideoConfig } from 'remotion';
import { SHOWCASE_REAL_PHOTOS } from '../data/benchmarks';

interface SceneProps {
  duration: number;
}

export const Scene4PhotoZoomShowcase: React.FC<SceneProps> = ({ duration }) => {
  const frame = useCurrentFrame();
  const { fps } = useVideoConfig();

  const segLen = Math.max(1, Math.floor(duration / SHOWCASE_REAL_PHOTOS.length));
  const activeIdx = Math.min(SHOWCASE_REAL_PHOTOS.length - 1, Math.floor(frame / segLen));
  const localFrame = frame - activeIdx * segLen;
  const item = SHOWCASE_REAL_PHOTOS[activeIdx];

  const cardPop = spring({ frame: localFrame, fps, config: { damping: 14, stiffness: 220, mass: 0.8 } });
  const zoom = interpolate(localFrame, [0, segLen], [1.08, 1.32], { extrapolateRight: 'clamp' });
  const panX = interpolate(localFrame, [0, segLen], [activeIdx % 2 === 0 ? -18 : 18, activeIdx % 2 === 0 ? 18 : -18], {
    extrapolateRight: 'clamp',
  });

  return (
    <div style={{ width: '100%', height: '100%', display: 'flex', flexDirection: 'column', justifyContent: 'center', gap: 28 }}>
      <div>
        <div
          style={{
            fontFamily: '"JetBrains Mono", monospace',
            fontSize: 25,
            fontWeight: 700,
            color: item.accent,
            marginBottom: 8,
            letterSpacing: 1.2,
          }}
        >
          ZOOM REAL · FOTO {activeIdx + 1}/4
        </div>
        <div style={{ fontSize: 58, fontWeight: 800, lineHeight: 1.04, letterSpacing: -1.5 }}>
          {item.label}
        </div>
      </div>

      {/* Marco principal cuadrado con zoom real suave */}
      <div
        style={{
          position: 'relative',
          width: '100%',
          aspectRatio: '1 / 1',
          borderRadius: 34,
          overflow: 'hidden',
          border: `4px solid ${item.accent}`,
          transform: `scale(${0.93 + cardPop * 0.07})`,
          backgroundColor: '#18181B',
        }}
      >
        <Img
          src={staticFile(item.src ?? 'bench/portrait_512.png')}
          style={{
            width: '100%',
            height: '100%',
            objectFit: 'cover',
            transform: `scale(${zoom}) translateX(${panX}px)`,
          }}
        />

        {/* Etiqueta superior con resolución original */}
        <div
          style={{
            position: 'absolute',
            top: 24,
            left: 24,
            backgroundColor: 'rgba(9,9,11,0.86)',
            border: `2px solid ${item.accent}`,
            borderRadius: 14,
            padding: '10px 18px',
            fontFamily: '"JetBrains Mono", monospace',
            fontSize: 23,
            fontWeight: 800,
            color: '#FAFAFA',
          }}
        >
          Original {item.origRes} → 512×512 PNG
        </div>

        {/* Etiqueta inferior con descripción + licencia */}
        <div
          style={{
            position: 'absolute',
            bottom: 24,
            left: 24,
            right: 24,
            backgroundColor: 'rgba(9,9,11,0.88)',
            borderRadius: 18,
            padding: '16px 22px',
            display: 'flex',
            justifyContent: 'space-between',
            alignItems: 'center',
            gap: 16,
          }}
        >
          <span style={{ fontSize: 28, fontWeight: 700, color: '#FAFAFA' }}>{item.detail}</span>
          <span
            style={{
              fontFamily: '"JetBrains Mono", monospace',
              fontSize: 20,
              fontWeight: 700,
              color: item.accent,
              backgroundColor: `${item.accent}22`,
              borderRadius: 10,
              padding: '6px 12px',
              whiteSpace: 'nowrap',
            }}
          >
            {item.license}
          </span>
        </div>
      </div>

      {/* Indicador de progreso de las 4 fotos */}
      <div style={{ display: 'flex', gap: 14, justifyContent: 'center' }}>
        {SHOWCASE_REAL_PHOTOS.map((ph, i) => (
          <div
            key={ph.id}
            style={{
              height: 10,
              flex: 1,
              borderRadius: 99,
              backgroundColor: i === activeIdx ? ph.accent : 'rgba(255,255,255,0.16)',
            }}
          />
        ))}
      </div>
    </div>
  );
};
