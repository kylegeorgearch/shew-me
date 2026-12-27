import { useState } from 'react';
import { api, type DesignFile } from './api';

/** Drawing every possible size would mean waiting each time it changes. */
const SIDES = [900, 1400, 2000];

/** Smaller, as there are many of these at once. */
const TILE_SIDES = [512, 900];

/** How big a picture to draw, so that it's sharp when shown this big. */
export const sideFor = (shown: number) => enough(SIDES, shown);

export const tileSideFor = (shown: number) => enough(TILE_SIDES, shown);

function enough(sides: number[], shown: number) {
  const needed = shown * window.devicePixelRatio;
  return sides.find((side) => side >= needed) ?? sides.at(-1)!;
}

interface PictureProps {
  design: DesignFile;
  /** The length of its longest side, in pixels. Missing for the thumbnail. */
  side: number | undefined;
  alt: string;
}

/**
 * A picture of a design. Give each design its own `key`, so the last one isn't
 * left on screen.
 */
export function Picture({ design, side, alt }: PictureProps) {
  const thumbnail = api.thumbnail(design);
  const source = side === undefined ? thumbnail : api.picture(design, side);
  const [loaded, setLoaded] = useState<string>();
  // Something else is ready sooner, so show it in the meantime.
  const meantime = loaded ?? thumbnail;
  return (
    <img
      key={source}
      src={source}
      alt={alt}
      draggable={false}
      style={{
        backgroundImage:
          loaded === source || meantime === source
            ? 'none'
            : `url("${meantime}")`,
      }}
      onLoad={() => setLoaded(source)}
    />
  );
}
