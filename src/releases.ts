declare const BUILT_FROM: string;

/** What this was built from. Filled in by `vite.config.ts`. */
export const COMMIT = BUILT_FROM;

interface Release {
  version: string;
  changes: string[];
}

/** What's in each version, newest first, in words anyone can follow. */
export const RELEASES: [Release, ...Release[]] = [
  {
    version: '0.2.0',
    changes: [
      'Messages such as “Moved 3 designs” go away when you open another folder',
      'Hover over a design to see which folder it’s in',
      'Scroll the list of folders sideways to read long names',
      'Rename and delete folders from the list on the left. It says how many designs would be deleted',
      'Clean up finds more empty folders, including those left empty by cleaning up',
    ],
  },
  {
    version: '0.1.0',
    changes: [
      'See folders of designs as pictures, with their size, colours and number of stitches',
      'Read PES, DST, HUS, VIP, VP3, JEF, EXP, XXX, SEW and other types of design',
      'Copy, move, rename and delete designs and folders, and undo mistakes',
      'Open a design in your embroidery program',
      'Search by name, stitches, colours or hoop size',
      'Find duplicates, including designs that only look the same, then zip, move or delete them',
      'Look inside zip files, and unzip all or some of what’s in them',
      'Convert designs to PES',
      'Clean up files that aren’t designs',
      'Spot designs that are broken or far too big',
    ],
  },
];
