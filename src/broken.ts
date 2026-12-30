import type { Outcome } from './api';

/** Why a design can't be trusted. */
export type Fault = 'unreadable' | 'tooBig' | 'cutShort';

/** `maxSize` is in millimetres, or 0 for no limit. */
export function findFault(
  outcome: Outcome | null,
  maxSize: number,
): Fault | undefined {
  if (!outcome) return undefined;
  if (outcome.status === 'failed') return 'unreadable';
  const { width, height, truncated } = outcome.summary;
  // Designs are measured in tenths of a millimetre.
  if (maxSize > 0 && Math.max(width, height) > maxSize * 10) return 'tooBig';
  return truncated ? 'cutShort' : undefined;
}
