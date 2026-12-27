import { useState } from 'react';
import { api, type DesignFile } from './api';

/** Drawing every possible size would mean waiting each time it changes. */
const SIDES = [900, 1400, 2000];

/** How big a picture to draw, so that it's sharp when shown this big. */
export function sideFor(shown: number) {
  const needed = shown * window.devicePixelRatio;
  return SIDES.find((side) => side >= needed) ?? SIDES.at(-1)!;
}

interface PictureProps {
  design: DesignFile;
  /** The length of its longest side, in pixels. */
  side: number;
  alt: string;
}

/**
 * A picture of a design, bigger than its thumbnail. Give each design its own
 * `key`, so the last one isn't left on screen.
 */
export function Picture({ design, side, alt }: PictureProps) {
  const source = api.picture(design, side);
  const [loaded, setLoaded] = useState<string>();
  // Something else is ready sooner, so show it in the meantime.
  const meantime = loaded ?? api.thumbnail(design);
  return (
    <img
      key={source}
      src={source}
      alt={alt}
      draggable={false}
      style={{
        backgroundImage: loaded === source ? 'none' : `url("${meantime}")`,
      }}
      onLoad={() => setLoaded(source)}
    />
  );
}
