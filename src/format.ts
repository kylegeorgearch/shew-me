import type { Summary } from './api';

export function plural(count: number, one: string, many = `${one}s`) {
  return `${count.toLocaleString('en-GB')} ${count === 1 ? one : many}`;
}

/** Such as "64 × 120 mm". */
export function designSize({ width, height }: Summary) {
  return `${Math.round(width / 10)} × ${Math.round(height / 10)} mm`;
}
