// Escena 4: Zoom cinematográfico tipo visor de cámara sobre las 4 fotos reales de Wikimedia Commons.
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

  const cardPop = spring({ frame: localFrame, fps, config: { damping: 12, stiffness: 250, mass: 0.72 } });
  const zoom = interpolate(localFrame, [0, segLen], [1.08, 1.38], { extrapolateRight: 'clamp' });
  const panX = interpolate(localFrame, [0, segLen], [activeIdx % 2 === 0 ? -18 : 18, activeIdx % 2 === 0 ? 18 : -18], {
    extrapolateRight: 'clamp',
  });
  const segPct = interpolate(localFrame, [0, segLen], [0, 100], { extrapolateRight: 'clamp' });

  const corner = (pos: React.CSSProperties, bdr: React.CSSProperties) => (
    <div style={{ position: 'absolute', width: 38, height: 38, ...pos, ...bdr, borderColor: item.accent }} />
  );

  return (
    <div style={{ width: '100%', height: '100%', display: 'flex', flexDirection: 'column', justifyContent: 'center', gap: 26 }}>
      <div style={{ display: 'flex', justifyContent: 'space-between', alignItems: 'flex-end' }}>
        <div>
          <div
            style={{
              fontFamily: '"JetBrains Mono", monospace',
              fontSize: 25,
              fontWeight: 700,
              color: item.accent,
              marginBottom: 6,
              letterSpacing: 1.2,
            }}
          >
            ZOOM REAL · FOTO {activeIdx + 1}/4
          </div>
          <div style={{ fontSize: 58, fontWeight: 900, lineHeight: 1.03, letterSpacing: -1.6 }}>
            {item.label}
          </div>
        </div>
        <div
          style={{
            fontFamily: '"JetBrains Mono", monospace',
            fontSize: 28,
            fontWeight: 800,
            color: '#09090B',
            backgroundColor: item.accent,
            borderRadius: 12,
            padding: '6px 14px',
          }}
        >
          {zoom.toFixed(2)}×
        </div>
      </div>

      {/* Marco principal cuadrado con zoom suave y esquinas de visor */}
      <div
        style={{
          position: 'relative',
          width: '100%',
          aspectRatio: '1 / 1',
          borderRadius: 34,
          overflow: 'hidden',
          border: `4px solid ${item.accent}`,
          transform: `scale(${0.92 + cardPop * 0.08})`,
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
        {corner({ top: 18, left: 18 }, { borderTop: '5px solid', borderLeft: '5px solid', borderTopLeftRadius: 12 })}
        {corner({ top: 18, right: 18 }, { borderTop: '5px solid', borderRight: '5px solid', borderTopRightRadius: 12 })}
        {corner({ bottom: 112, left: 18 }, { borderBottom: '5px solid', borderLeft: '5px solid', borderBottomLeftRadius: 12 })}
        {corner({ bottom: 112, right: 18 }, { borderBottom: '5px solid', borderRight: '5px solid', borderBottomRightRadius: 12 })}

        <div
          style={{
            position: 'absolute',
            top: 28,
            left: 34,
            backgroundColor: 'rgba(9,9,11,0.88)',
            border: `2px solid ${item.accent}`,
            borderRadius: 14,
            padding: '9px 18px',
            fontFamily: '"JetBrains Mono", monospace',
            fontSize: 22,
            fontWeight: 800,
            color: '#FAFAFA',
          }}
        >
          Original {item.origRes} → 512×512 PNG
        </div>

        <div
          style={{
            position: 'absolute',
            bottom: 24,
            left: 24,
            right: 24,
            backgroundColor: 'rgba(9,9,11,0.9)',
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

      {/* Barras de progreso llenándose en vivo */}
      <div style={{ display: 'flex', gap: 14 }}>
        {SHOWCASE_REAL_PHOTOS.map((ph, i) => (
          <div key={ph.id} style={{ height: 10, flex: 1, borderRadius: 99, backgroundColor: 'rgba(255,255,255,0.16)', overflow: 'hidden' }}>
            <div
              style={{
                height: '100%',
                width: i < activeIdx ? '100%' : i === activeIdx ? `${segPct}%` : '0%',
                backgroundColor: ph.accent,
                borderRadius: 99,
              }}
            />
          </div>
        ))}
      </div>
    </div>
  );
};
