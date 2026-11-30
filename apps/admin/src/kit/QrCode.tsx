import { useMemo } from 'react';
import QRCode from 'qrcode';
import styles from './QrCode.module.css';

export interface QrCodeProps {
  text: string;
  /** Accessible description of the image. */
  label: string;
}

/** Encodes `text` locally and returns the dark modules as one SVG path. */
export function qrMatrix(text: string): { size: number; path: string } {
  const { modules } = QRCode.create(text, { errorCorrectionLevel: 'M' });
  let path = '';
  for (let y = 0; y < modules.size; y += 1) {
    for (let x = 0; x < modules.size; x += 1) {
      if (modules.get(y, x)) path += `M${x} ${y}h1v1h-1z`;
    }
  }
  return { size: modules.size, path };
}

/** A QR code drawn as one SVG path. A QR needs dark modules on a light ground in both themes, so the colors are fixed (in QrCode.module.css). */
export function QrCode({ text, label }: QrCodeProps) {
  const { size, path } = useMemo(() => qrMatrix(text), [text]);
  return (
    <svg role="img" aria-label={label} className={styles.qr} viewBox={`-2 -2 ${size + 4} ${size + 4}`} shapeRendering="crispEdges">
      <rect x={-2} y={-2} width={size + 4} height={size + 4} className={styles.ground} />
      <path d={path} className={styles.modules} />
    </svg>
  );
}
