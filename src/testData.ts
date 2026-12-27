import type { DesignFile, Folder, Outcome, Places, Summary } from './api';

export function design(path: string, outcome: Outcome | null): DesignFile {
  return {
    name: path.split('/').at(-1)!,
    path,
    size: 1000,
    modified: 1,
    colours: '',
    outcome,
  };
}

export function ready(changes: Partial<Summary> = {}): Outcome {
  return {
    status: 'ready',
    summary: {
      format: 'PES 2',
      name: null,
      width: 641,
      height: 1200,
      stitches: 100,
      jumps: 2,
      trims: 1,
      threadChanges: 1,
      colours: [
        { hex: '#ff0000', name: 'Red', brand: 'Brother', code: '5' },
        { hex: '#000000', name: 'Black', brand: 'Brother', code: '20' },
      ],
      hasColours: true,
      coloursFrom: null,
      truncated: false,
      ...changes,
    },
  };
}

/** What the app says when every drive has answered. */
export function places(...folders: Folder[]): Places {
  return { folders, isLooking: false };
}
