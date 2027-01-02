// Made from the Rust types by src-tauri/src/types.rs. Don't edit this.

export type CleanReport = { count: number, bytes: number, failed: Array<Failure>, cancelled: boolean, 
/**
 * What's still there.
 */
left: Array<ClutterKind>, };

export type ClutterFile = { path: string, size: number, };

/**
 * One kind of file, such as every PDF.
 */
export type ClutterKind = { 
/**
 * A file extension, or one of a few special names.
 */
kind: string, group: Group, count: number, bytes: number, };

export type ClutterProgress = { folders: number, files: number, 
/**
 * Folders that couldn't be opened.
 */
unopened: number, 
/**
 * Folders left alone because a program is installed there.
 */
programs: number, 
/**
 * The folder being looked through turned out to have nothing useful in it.
 * It's never listed, as it's the one that's open.
 */
isEmpty: boolean, };

export type ClutterReport = { 
/**
 * It was stopped before it had looked everywhere, so nothing is listed.
 */
stopped: boolean, kinds: Array<ClutterKind>, 
/**
 * The size of the drive, which limits the size of its Recycle Bin.
 */
driveBytes: number | null, };

export type Colour = { 
/**
 * Such as "#ff0000".
 */
hex: string, name: string | null, brand: string | null, code: string | null, };

export type Conversion = { 
/**
 * What happened to the originals of those copies.
 */
originals: MoveReport, 
/**
 * Folders that weren't there before.
 */
newFolders: Array<string>, 
/**
 * Where each file came from and ended up.
 */
moved: Array<Move>, failed: Array<Failure>, 
/**
 * The user stopped it. Anything in neither list hasn't been touched.
 */
cancelled: boolean, };

export type ConversionUndone = { 
/**
 * The originals.
 */
putBack: MoveReport, 
/**
 * The copies.
 */
removed: DeleteReport, };

export type ConvertResult = { "result": "clash", names: Array<string>, } | { "result": "done" } & Conversion;

export type DeleteReport = { deleted: Array<string>, 
/**
 * Can include a colour list whose design did go.
 */
failed: Array<Failure>, 
/**
 * The user stopped it. Anything in neither list hasn't been touched.
 */
cancelled: boolean, };

export type DesignFile = { name: string, path: string, size: number, 
/**
 * In milliseconds since 1970, or 0 if it isn't known.
 */
modified: number, 
/**
 * Changes when the design's colour lists do.
 */
colours: string, 
/**
 * Missing until the design has been read.
 */
outcome: Outcome | null, };

export type DesignRead = { path: string, outcome: Outcome, };

export type DuplicatesProgress = { looked: ScanProgress, 
/**
 * Pictures of designs made so far, after looking everywhere.
 */
pictures: number, 
/**
 * How many there will be. Zero until it's known.
 */
totalPictures: number, };

export type DuplicatesReport = { 
/**
 * It was stopped before the end, so nothing was compared.
 */
stopped: boolean, sets: Array<Array<DesignFile>>, totals: Totals, };

export type ExtractRequest = { zip: string, 
/**
 * Paths inside the zip file. Empty for everything.
 */
chosen: Array<string>, folder: string, 
/**
 * Puts everything in a new folder with this name.
 */
newFolder: string | null, 
/**
 * Moves the zip file to the Recycle Bin, if everything was unpacked.
 */
deleteZip: boolean, };

export type Failure = { path: string, message: string, };

export type Folder = { name: string, path: string, };

export type FolderCount = { designs: number, 
/**
 * Zip files, which could have designs in them. They aren't opened.
 */
archives: number, 
/**
 * Folders that couldn't be opened.
 */
unopened: number, };

/**
 * How careful to be about removing something.
 */
export type Group = "safe" | "maybeWanted" | "program" | "unknown";

export type Move = { from: string, to: string, 
/**
 * Files that go along with a design, such as a list of its colours.
 */
with?: Array<Move>, };

export type MoveReport = { 
/**
 * Where each file came from and ended up.
 */
moved: Array<Move>, failed: Array<Failure>, 
/**
 * The user stopped it. Anything in neither list hasn't been touched.
 */
cancelled: boolean, };

export type MoveResult = { "result": "clash", names: Array<string>, } | { "result": "done" } & MoveReport;

/**
 * What to do when there is already a file with the same name.
 */
export type OnClash = "refuse" | "skip" | "keepBoth";

export type OpenFolder = { path: string, 
/**
 * This folder and everything above it, from the top down.
 */
trail: Array<Folder>, folders: Array<Folder>, 
/**
 * Zip files, which can be opened too.
 */
archives: Array<Folder>, 
/**
 * Files that aren't designs. Missing unless they were asked for.
 */
others?: Array<OtherFile>, designs: Array<DesignFile>, 
/**
 * The zip file this is, or is inside. Nothing in one can change.
 */
archive: string | null, };

export type OtherFile = { name: string, path: string, size: number, };

/**
 * What came of reading a design.
 */
export type Outcome = { "status": "ready", summary: Summary, } | { "status": "failed", message: string, };

/**
 * Where the folder tree starts.
 */
export type Places = { folders: Array<Folder>, 
/**
 * Some haven't answered yet, so there may be more.
 */
isLooking: boolean, };

export type Progress = { 
/**
 * Files finished so far.
 */
done: number, 
/**
 * Zero until it's known, or if the job is too quick to need counting.
 */
total: number, };

/**
 * What to look for. Anything left out doesn't matter.
 */
export type Query = { 
/**
 * Every word has to be in the design's name, or in the name of a folder
 * it's in, as designs are often just numbered.
 */
words: string, minStitches?: number, maxStitches?: number, minColours?: number, maxColours?: number, 
/**
 * The width and height of a hoop in millimetres. Designs can be turned to
 * fit.
 */
hoop?: [number, number], 
/**
 * The longest a side can be, in millimetres. Anything bigger is broken.
 */
maxSize?: number, 
/**
 * Finds designs that are broken, whatever is in them.
 */
brokenOnly?: boolean, };

/**
 * Which thumbnails go when there are too many. They're drawn again when needed.
 */
export type RemoveFirst = "leastRecentlyViewed" | "oldest";

/**
 * What has to match for two designs to count as the same.
 */
export type Sameness = "colours" | "stitching" | { "looks": { stitchesApart: number, } };

export type ScanProgress = { folders: number, designs: number, 
/**
 * Folders that couldn't be opened.
 */
unopened: number, };

export type SearchFound = { designs: Array<DesignFile>, progress: ScanProgress, };

export type SearchReport = { 
/**
 * There were too many, so it stopped looking.
 */
hasMore: boolean, };

/**
 * Matching designs, and which of them to zip.
 */
export type SetToZip = { 
/**
 * Those that stay where they are. Can be empty.
 */
kept: Array<string>, designs: Array<string>, };

export type Summary = { format: string, name: string | null, 
/**
 * Tenths of a millimetre.
 */
width: number, 
/**
 * Tenths of a millimetre.
 */
height: number, stitches: number, jumps: number, trims: number, threadChanges: number, colours: Array<Colour>, 
/**
 * False when the colours are only stand-ins, because the file has none.
 */
hasColours: boolean, 
/**
 * The name of the colour list used, if the colours came from one.
 */
coloursFrom: string | null, 
/**
 * Part of the design is missing from the file.
 */
truncated: boolean, };

/**
 * Counts everything, even if there were too many to return.
 */
export type Totals = { sets: number, 
/**
 * How many could go, leaving one of each.
 */
extra: number, extraBytes: number, };

export type TransferKind = "copy" | "move";

export type ZipReport = { zipped: Array<ZippedSet>, 
/**
 * The folder for the zip files, if it wasn't there before.
 */
newFolder: string | null, failed: Array<Failure>, 
/**
 * The user stopped it. The rest of the sets haven't been touched.
 */
cancelled: boolean, };

/**
 * A file that is now in a zip file instead.
 */
export type ZippedFile = { from: string, 
/**
 * Its path in the zip file.
 */
inside: string, 
/**
 * Milliseconds since 1970.
 */
modified: number, };

/**
 * Matching designs that are now in a zip file.
 */
export type ZippedSet = { zip: string, designs: Array<ZippedFile>, 
/**
 * Colour lists that went with them.
 */
lists: Array<ZippedFile>, };

export type ZipsUndone = { 
/**
 * Designs that are back where they were.
 */
putBack: Array<string>, failed: Array<Failure>, cancelled: boolean, 
/**
 * What can still be undone.
 */
left: Array<ZippedSet>, };
