import { useState } from 'react';
import { readNumber, saveNumber } from './stored';
import { useShortcuts } from './useShortcuts';

const KEY = 'pictureHeight';

const USUAL = 168;

/** How tall the pictures in the tiles can be. */
const HEIGHTS = [112, 140, USUAL, 220, 290, 380];

/** How big the tiles are, which is remembered for next time. */
export function useZoom() {
  const [step, setStep] = useState(() => {
    const saved = HEIGHTS.indexOf(readNumber(KEY, USUAL));
    return saved < 0 ? HEIGHTS.indexOf(USUAL) : saved;
  });
  const go = (to: number) => {
    const height = HEIGHTS[to];
    if (height === undefined) return;
    setStep(to);
    saveNumber(KEY, height);
  };
  const zoomIn = () => go(step + 1);
  const zoomOut = () => go(step - 1);
  useShortcuts({
    // With and without Shift, which "+" needs on most keyboards.
    'Ctrl++': zoomIn,
    'Ctrl+=': zoomIn,
    'Ctrl+-': zoomOut,
    'Ctrl+0': () => go(HEIGHTS.indexOf(USUAL)),
  });
  const height = HEIGHTS[step]!;
  return {
    height,
    /** Thumbnails are drawn to look right at the usual size. */
    isBigger: height > USUAL,
    zoomIn: step < HEIGHTS.length - 1 ? zoomIn : undefined,
    zoomOut: step > 0 ? zoomOut : undefined,
  };
}

export type Zoom = ReturnType<typeof useZoom>;
