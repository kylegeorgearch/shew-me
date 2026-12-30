import type { Summary } from './api';
import type { Units } from './settings';

export function plural(count: number, one: string, many = `${one}s`) {
  return `${count.toLocaleString('en-GB')} ${count === 1 ? one : many}`;
}

/** Such as "108 KB". */
export function fileSize(bytes: number) {
  const kilobytes = bytes / 1024;
  if (kilobytes < 1000) return `${Math.ceil(kilobytes)} KB`;
  const megabytes = kilobytes / 1024;
  return megabytes < 1000
    ? `${megabytes.toFixed(1)} MB`
    : `${(megabytes / 1024).toFixed(1)} GB`;
}

/** How many tenths of a millimetre, and how many decimal places are useful. */
const UNITS: Record<Units, { tenths: number; places: number }> = {
  mm: { tenths: 10, places: 0 },
  cm: { tenths: 100, places: 1 },
  in: { tenths: 254, places: 2 },
};

/** Such as "64 × 120 mm". */
export function designSize({ width, height }: Summary, units: Units) {
  const { tenths, places } = UNITS[units];
  const [w, h] = [width, height].map((side) => (side / tenths).toFixed(places));
  return `${w} × ${h} ${units}`;
}

/** One side of a design as exactly as is useful, such as "64.1 mm". */
export function exactLength(length: number, units: Units) {
  const { tenths, places } = UNITS[units];
  // A hundredth of an inch is already about as small as a design can say.
  const exact = units === 'in' ? places : places + 1;
  return `${(length / tenths).toFixed(exact)} ${units}`;
}

/** A round number of millimetres, such as "100 cm" or "39.4 in". */
export function roundLength(millimetres: number, units: Units) {
  const length = (millimetres * 10) / UNITS[units].tenths;
  // Leaves out a zero after the point.
  return `${Number(length.toFixed(1))} ${units}`;
}

/** The folder that a file or folder is in. */
export function parentPath(path: string) {
  const parent = path.replace(/[\\/][^\\/]*$/, '');
  // The top of a drive keeps its slash.
  if (/^[a-z]:$/i.test(parent)) return `${parent}\\`;
  return parent || '/';
}

/** The last part of a path. */
export function fileName(path: string) {
  return path.split(/[\\/]/).at(-1)!;
}

/** "Rose.pes" becomes "Rose". */
export function withoutExtension(name: string) {
  return name.replace(/\.[^.]+$/, '');
}

/** What a search has got through. */
export function checked(
  count: number,
  one: string,
  looked: { folders: number },
) {
  return `${plural(count, one)} in ${plural(looked.folders, 'folder')}`;
}

/** Says so if any folders couldn't be looked in. */
export function unopened(looked: { unopened: number }) {
  return (
    looked.unopened > 0 &&
    `${plural(looked.unopened, 'folder')} couldn’t be opened.`
  );
}

const KINDS: Record<string, string> = {
  pdf: 'PDF document',
  'doc docx odt rtf wps wri': 'Document',
  txt: 'Text file',
  'xls xlsx csv': 'Spreadsheet',
  'jpg jpeg png gif bmp webp heic tif tiff svg wcn dgt': 'Picture',
  'avi m4v mov mp4 mpg wmv': 'Video',
  'rgb edr inf col': 'Colour list',
};

/** What a file that isn't a design is, going by its name. */
export function fileKind(name: string) {
  const extension = /[^.]\.([^.]+)$/.exec(name)?.[1];
  if (!extension) return 'File';
  const wanted = extension.toLowerCase();
  const known = Object.keys(KINDS).find((all) =>
    all.split(' ').includes(wanted),
  );
  return known ? KINDS[known]! : `${extension.toUpperCase()} file`;
}
