import { useEffect, useState } from 'react';
import { readNumber, saveNumber } from './stored';

const KEY = 'detailsWidth';

const USUAL = 340;

/** Any narrower, and names and numbers don't fit. */
export const SMALLEST = 280;

/** The folder tree, and enough room for one column of designs. */
const REST_OF_WINDOW = 260 + 240;

/** How wide the details pane is, which is remembered for next time. */
export function useDetailsWidth() {
  const [wanted, setWanted] = useState(() => readNumber(KEY, USUAL));
  const [settled, setSettled] = useState(wanted);
  const [windowWidth, setWindowWidth] = useState(window.innerWidth);
  useEffect(() => {
    const onResize = () => setWindowWidth(window.innerWidth);
    window.addEventListener('resize', onResize);
    return () => window.removeEventListener('resize', onResize);
  }, []);

  const largest = Math.max(SMALLEST, windowWidth - REST_OF_WINDOW);
  // Making the window bigger again brings back what was wanted.
  const limit = (width: number) => Math.min(largest, Math.max(SMALLEST, width));
  const settle = (width: number) => {
    setWanted(width);
    setSettled(width);
    saveNumber(KEY, width);
  };
  return {
    width: limit(wanted),
    /** Doesn't change until the user lets go. */
    settled: limit(settled),
    largest,
    resize: setWanted,
    settle,
    reset: () => settle(USUAL),
  };
}
