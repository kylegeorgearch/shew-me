import type { Summary } from './api';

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

/** Such as "64 × 120 mm". */
export function designSize({ width, height }: Summary) {
  return `${Math.round(width / 10)} × ${Math.round(height / 10)} mm`;
}

/** A round number of millimetres, such as "100 cm". */
export function designLength(millimetres: number) {
  return `${millimetres / 10} cm`;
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
  'jpg jpeg png gif bmp webp heic tif tiff svg': 'Picture',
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
