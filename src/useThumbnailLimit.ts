import { useEffect, useRef } from 'react';
import { api } from './api';
import type { Settings } from './settings';

/** Lets the first folder appear before using the disk. */
const AFTER_OPENING_MS = 10_000;

/** Someone going through the choices may not have finished. */
const AFTER_CHANGING_MS = 2000;

export const bytesIn = (megabytes: number) => megabytes * 1024 * 1024;

/** Keeps thumbnails within the limit, when the app opens and it changes. */
export function useThumbnailLimit({ thumbnailLimit, removeFirst }: Settings) {
  const opened = useRef({ thumbnailLimit, removeFirst });
  useEffect(() => {
    const isUnchanged =
      opened.current.thumbnailLimit === thumbnailLimit &&
      opened.current.removeFirst === removeFirst;
    const timer = setTimeout(
      () => void api.trimThumbnails(bytesIn(thumbnailLimit), removeFirst),
      isUnchanged ? AFTER_OPENING_MS : AFTER_CHANGING_MS,
    );
    return () => clearTimeout(timer);
  }, [thumbnailLimit, removeFirst, opened]);
}
