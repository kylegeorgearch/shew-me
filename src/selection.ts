export interface Selection {
  paths: ReadonlySet<string>;
  /** Where the arrow keys move from. */
  focus?: string;
  /** Where a range selected with Shift starts. */
  anchor?: string;
}

export interface SelectOptions {
  /** Add or remove just this one, as with Ctrl. */
  toggle?: boolean;
  /** Select everything from the last one clicked, as with Shift. */
  extend?: boolean;
}

export const NOTHING_SELECTED: Selection = { paths: new Set() };

/** `order` is every path in the grid, as shown. */
export function select(
  old: Selection,
  order: string[],
  path: string,
  { toggle = false, extend = false }: SelectOptions = {},
): Selection {
  const start = old.anchor === undefined ? -1 : order.indexOf(old.anchor);
  if (extend && start >= 0) {
    const end = order.indexOf(path);
    const range = order.slice(Math.min(start, end), Math.max(start, end) + 1);
    return { paths: new Set(range), focus: path, anchor: old.anchor };
  }
  const paths = new Set(toggle ? old.paths : []);
  if (toggle && paths.has(path)) paths.delete(path);
  else paths.add(path);
  return { paths, focus: path, anchor: path };
}
