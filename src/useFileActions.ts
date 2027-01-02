import { useCallback, useState } from 'react';
import {
  api,
  type ClutterKind,
  type Conversion,
  type ExtractRequest,
  type Failure,
  type Folder,
  type Move,
  type OnClash,
  type Progress,
  type Report,
  type SetToZip,
  type TransferKind,
  type TransferResult,
  type ZippedSet,
} from './api';
import { fileName, fileSize, plural } from './format';
import type { Chosen } from './items';
import { BIN, PASTE_KEYS } from './platform';

/** Folders and designs to be pasted, after cutting or copying with the keyboard. */
interface Clipboard {
  kind: TransferKind;
  chosen: Chosen;
  /** The folder they were in. Missing if they came from many. */
  from: string | undefined;
}

interface Clash {
  kind: TransferKind | 'unzip' | 'convert';
  folder: Folder;
  names: string[];
  /** Tries again, now that the user has decided. */
  retry: (choice: OnClash) => void;
}

interface Changed {
  kind: 'copied' | 'moved' | 'renamed';
  moves: Move[];
  noun: Chosen['noun'];
}

/** Only the user can undo this, so undo has to say so. */
interface Deleted {
  kind: 'deleted';
  noun: Chosen['noun'] | 'zip file';
}

/** New files, whose originals are still there. */
interface Made {
  kind: 'made';
  moves: Move[];
  /** Such as "what was unzipped is". */
  what: string;
}

/** New files, whose originals were then moved into a folder. */
interface Converted {
  kind: 'converted';
  moves: Move[];
  originals: Move[];
  /** Made for the originals. */
  newFolders: string[];
}

/** Matching designs, which are now in zip files. */
interface Zipped {
  kind: 'zipped';
  sets: ZippedSet[];
  /** Made for the zip files. */
  newFolder: string | null;
}

interface Notice {
  text: string;
  /** Still matters after going to another folder, as it isn't over yet. */
  lasts: boolean;
}

type Done = Changed | Deleted | Made | Converted | Zipped;

type Clashing = Extract<TransferResult, { result: 'clash' }>;

/** Something that makes files in a folder. */
interface Job<R extends Report> {
  kind: Clash['kind'];
  folder: Folder;
  /** Such as "Copying…". */
  starting: string;
  start: (onClash?: OnClash) => Promise<Clashing | (R & { result: 'done' })>;
  /** What to say if it couldn't start, before the reason. */
  failure?: string;
  /** What there is to undo, latest last. */
  toUndo: (report: R, onClash?: OnClash) => Done[];
  onFinish?: (report: R) => void;
  success: (count: number, report: R) => string;
  /** Such as "copied". */
  past: string;
  /** Used instead for whatever failed. */
  failedTo?: (report: R) => string;
  /** Anything else that went wrong. */
  alsoFailed?: (report: R) => string;
}

/**
 * Changes to files, and what to tell the user about them. `onChanged` is given
 * the new paths of any files that changed, and `onDeleted` is given whatever
 * went to the bin. `onMoved` is given anything that isn't where it was.
 */
export function useFileActions(
  onChanged: (paths: string[]) => void,
  onDeleted: (paths: string[]) => void,
  onMoved: (moves: Move[]) => void,
) {
  const [clipboard, setClipboard] = useState<Clipboard>();
  const [clash, setClash] = useState<Clash>();
  const [notice, showNotice] = useState<Notice>();
  const [isBusy, setBusy] = useState(false);
  /** Only while files are being changed. */
  const [progress, setProgress] = useState<Progress>();
  const [isCancelling, setCancelling] = useState(false);
  /** Everything that can be undone, latest last. */
  const [done, setDone] = useState<Done[]>([]);

  const setNotice = (text: string | undefined) =>
    showNotice(text === undefined ? undefined : { text, lasts: false });
  const setLastingNotice = (text: string) => showNotice({ text, lasts: true });
  /** Clears anything that's only about where the user was. */
  const leave = useCallback(
    () => showNotice((old) => (old?.lasts ? old : undefined)),
    [],
  );

  /** One thing at a time, so that undo always makes sense. */
  const run = async (action: () => Promise<void>) => {
    if (isBusy) return;
    setBusy(true);
    try {
      await action();
    } catch (error) {
      setNotice(`Something went wrong: ${String(error)}`);
    } finally {
      setBusy(false);
    }
  };

  /** Shows how a copy or move is getting on, unless it's over quickly. */
  const follow = async <T>(work: Promise<T>) => {
    let isOver = false;
    const timer = setInterval(async () => {
      const latest = await api.progress();
      if (!isOver) setProgress(latest);
    }, 250);
    try {
      return await work;
    } finally {
      isOver = true;
      clearInterval(timer);
      setProgress(undefined);
      setCancelling(false);
    }
  };

  /** `success` is false if nothing worked. */
  const finish = (
    report: Report,
    success: string | false,
    failure: string,
    alsoFailed?: string,
  ) => {
    setNotice(
      [
        report.cancelled && 'Cancelled.',
        success,
        explain(report.failed, failure),
        alsoFailed,
      ]
        .filter(Boolean)
        .join(' '),
    );
    onChanged(report.moved.map((item) => item.to));
  };

  /**
   * Starts something that makes files in a folder. If any names are taken, it
   * asks what to do, then starts again.
   */
  const make = <R extends Report = Report>(
    job: Job<R>,
    onClash?: OnClash,
  ): Promise<void> =>
    run(async () => {
      setClash(undefined);
      setLastingNotice(job.starting);
      let result: Clashing | (R & { result: 'done' });
      try {
        result = await follow(job.start(onClash));
      } catch (error) {
        if (!job.failure) throw error;
        setNotice(`${job.failure}: ${String(error).replace(/\.$/, '')}.`);
        return;
      }
      if (result.result === 'clash') {
        setNotice(undefined);
        setClash({
          kind: job.kind,
          folder: job.folder,
          names: result.names,
          retry: (choice) => void make(job, choice),
        });
        return;
      }
      const { moved, failed, cancelled } = result;
      if (moved.length > 0) {
        setDone([...done, ...job.toUndo(result, onClash)]);
      }
      job.onFinish?.(result);
      finish(
        result,
        moved.length > 0 && job.success(moved.length, result),
        job.failedTo?.(result) ?? job.past,
        job.alsoFailed?.(result),
      );
      if (moved.length + failed.length === 0) {
        const start = cancelled ? 'Cancelled. ' : '';
        setNotice(`${start}Nothing was ${job.past}.`);
      }
    });

  const transfer = (kind: TransferKind, chosen: Chosen, folder: Folder) => {
    const isCopy = kind === 'copy';
    const past = isCopy ? 'copied' : 'moved';
    return make({
      kind,
      folder,
      starting: isCopy ? 'Copying…' : 'Moving…',
      start: (onClash) =>
        api.transfer(kind, chosen.paths, folder.path, onClash),
      toUndo: ({ moved }) => [{ kind: past, moves: moved, noun: chosen.noun }],
      // Copied items can be pasted again. Moved ones have gone.
      onFinish: ({ moved }) => {
        if (isCopy) return;
        setClipboard(undefined);
        onMoved(moved);
      },
      success: (_count, { moved }) => {
        // Counts a colour list that was chosen as well as its design.
        const went = new Set(
          moved
            .flatMap((item) => [item, ...(item.with ?? [])])
            .map((item) => item.from),
        );
        const count = chosen.paths.filter((path) => went.has(path)).length;
        return `${isCopy ? 'Copied' : 'Moved'} ${plural(count, chosen.noun)} to “${folder.name}”.`;
      },
      past,
    });
  };

  /** `onUnzipped` is called if anything was unzipped. */
  const unzip = (
    request: ExtractRequest,
    folder: Folder,
    onUnzipped: () => void,
  ) => {
    const name = fileName(request.zip);
    return make({
      kind: 'unzip',
      folder,
      starting: 'Unzipping…',
      start: (onClash) => api.extract(request, onClash),
      failure: `“${name}” couldn’t be unzipped`,
      toUndo: ({ moved, failed, cancelled }, onClash) => {
        const made: Made = {
          kind: 'made',
          moves: moved,
          what: 'what was unzipped is',
        };
        // Undoing starts with the zip file, or everything would be in the bin.
        const isDeleted =
          request.deleteZip &&
          onClash !== 'skip' &&
          !cancelled &&
          failed.length === 0;
        return isDeleted
          ? [made, { kind: 'deleted', noun: 'zip file' }]
          : [made];
      },
      onFinish: ({ moved }) => {
        if (moved.length > 0) onUnzipped();
      },
      success: () => `Unzipped “${name}” to “${folder.name}”.`,
      past: 'unzipped',
      // The zip file is only deleted once everything else has worked.
      failedTo: ({ failed }) =>
        failed.some((item) => item.path === request.zip)
          ? 'deleted'
          : 'unzipped',
    });
  };

  /** `originals` is the name of the folder to move them into, if any. */
  const convert = (
    designs: string[],
    folder: Folder,
    originals: string | null,
  ) =>
    make<Conversion>({
      kind: 'convert',
      folder,
      starting: 'Converting…',
      start: (onClash) => api.convert(designs, folder.path, originals, onClash),
      failure: 'The designs couldn’t be converted',
      toUndo: ({ moved, originals: old, newFolders }) => [
        old.moved.length > 0
          ? {
              kind: 'converted',
              moves: moved,
              originals: old.moved,
              newFolders,
            }
          : { kind: 'made', moves: moved, what: pesFilesAre(moved.length) },
      ],
      success: (count, { originals: old }) => {
        const saved = `Saved ${plural(count, 'PES file')} in “${folder.name}”`;
        const movedCount = old.moved.length;
        if (movedCount === 0) return `${saved}.`;
        const isAll = movedCount === count;
        const what = isAll
          ? `the old file${count === 1 ? '' : 's'}`
          : plural(movedCount, 'old file');
        return `${saved}, and moved ${what} to “${originals}”.`;
      },
      past: 'converted',
      alsoFailed: ({ originals: old }) =>
        [
          old.cancelled && 'The rest of the old files are where they were.',
          explain(old.failed, 'moved'),
        ]
          .filter(Boolean)
          .join(' '),
    });

  const undo = () =>
    run(async () => {
      const last = done.at(-1);
      if (!last) return;
      if (last.kind === 'deleted') {
        // Don't undo whatever came before instead, unless they ask again.
        setDone(done.slice(0, -1));
        setNotice(
          `To get deleted ${last.noun}s back, restore them from the ${BIN}.`,
        );
        return;
      }
      if (last.kind === 'made') {
        setLastingNotice('Undoing…');
        const { deleted, failed, cancelled } = await follow(
          api.undoNew(last.moves),
        );
        // Keep any it didn't get to. Any that failed may have gone already, and
        // would stop anything older being undone.
        const tried = new Set([...deleted, ...failed.map((item) => item.path)]);
        const moves = last.moves.filter((item) => !tried.has(item.to));
        const rest = done.slice(0, -1);
        setDone(moves.length > 0 ? [...rest, { ...last, moves }] : rest);
        finish(
          { moved: [], failed, cancelled },
          deleted.length > 0 && `Undone: ${last.what} now in the ${BIN}.`,
          'removed',
        );
        return;
      }
      if (last.kind === 'converted') {
        setLastingNotice('Undoing…');
        const { moves: made, originals, newFolders } = last;
        const { putBack, removed } = await follow(
          api.undoConversion(made, originals, newFolders),
        );
        // Keep any originals that aren't back, and the new files made from them.
        const back = new Set(putBack.moved.map((item) => item.from));
        const tried = new Set([
          ...removed.deleted,
          ...removed.failed.map((item) => item.path),
        ]);
        const left = {
          ...last,
          moves: made.filter((item) => !tried.has(item.to)),
          originals: originals.filter((item) => !back.has(item.to)),
        };
        const isOver = left.moves.length + left.originals.length === 0;
        setDone([...done.slice(0, -1), ...(isOver ? [] : [left])]);
        const count = removed.deleted.length;
        const success = [
          back.size > 0 && `${plural(back.size, 'original')} put back`,
          count > 0 && `${pesFilesAre(count)} now in the ${BIN}`,
        ].filter(Boolean);
        finish(
          {
            moved: putBack.moved,
            failed: removed.failed,
            cancelled: putBack.cancelled || removed.cancelled,
          },
          success.length > 0 && `Undone: ${success.join(', and ')}.`,
          'removed',
          explain(putBack.failed, 'put back'),
        );
        return;
      }
      if (last.kind === 'zipped') {
        setLastingNotice('Undoing…');
        const { putBack, failed, cancelled, left } = await follow(
          api.undoZipExtras(last.sets, last.newFolder),
        );
        const rest = done.slice(0, -1);
        setDone(left.length > 0 ? [...rest, { ...last, sets: left }] : rest);
        finish(
          { moved: [], failed, cancelled },
          putBack.length > 0 &&
            `Undone: ${plural(putBack.length, 'design')} put back.`,
          'put back',
        );
        return;
      }
      const isCopy = last.kind === 'copied';
      setLastingNotice('Undoing…');
      const report = await follow(
        isCopy ? api.undoCopy(last.moves) : api.undoMove(last.moves),
      );
      if (!isCopy) onMoved(report.moved);
      // Keep any that failed or were cancelled, so they can be tried again.
      const undone = new Set(report.moved.map((item) => item.from));
      const moves = last.moves.filter((item) => !undone.has(item.to));
      const rest = done.slice(0, -1);
      setDone(moves.length > 0 ? [...rest, { ...last, moves }] : rest);
      const count = report.moved.length;
      const success = {
        copied: `Undone: ${plural(count, 'copy', 'copies')} removed.`,
        moved: `Undone: ${plural(count, last.noun)} put back.`,
        renamed: `Undone: the name is “${fileName(last.moves[0]!.from)}” again.`,
      }[last.kind];
      finish(report, count > 0 && success, isCopy ? 'removed' : 'put back');
    });

  const deleteChosen = ({ paths, noun }: Chosen) =>
    run(async () => {
      setLastingNotice('Deleting…');
      const result = await follow(api.delete(paths));
      const { deleted, failed, cancelled } = result;
      const count = deleted.length;
      if (count > 0) setDone([...done, { kind: 'deleted', noun }]);
      onDeleted(deleted);
      const success = `Moved ${plural(count, noun)} to the ${BIN}.`;
      finish({ moved: [], failed, cancelled }, count > 0 && success, 'deleted');
    });

  /** Zips up designs that match, one zip file for each set. */
  const zipSets = (sets: SetToZip[], folder: Folder) =>
    run(async () => {
      setLastingNotice('Zipping…');
      const { zipped, newFolder, failed, cancelled } = await follow(
        api.zipExtras(folder.path, sets),
      );
      if (zipped.length > 0) {
        setDone([...done, { kind: 'zipped', sets: zipped, newFolder }]);
      }
      const count = zipped.flatMap((set) => set.designs).length;
      const success = `Put ${plural(count, 'design')} into ${plural(zipped.length, 'zip file')} in “duplicates”.`;
      finish({ moved: [], failed, cancelled }, count > 0 && success, 'zipped');
    });

  /** `onLeft` is given whatever is still there. */
  const cleanUp = (
    kinds: string[],
    keep: string[],
    onLeft: (left: ClutterKind[]) => void,
  ) =>
    run(async () => {
      setLastingNotice('Cleaning up…');
      const result = await follow(api.cleanUp(kinds, keep));
      const { count, bytes, failed, cancelled, left } = result;
      if (count > 0) setDone([...done, { kind: 'deleted', noun: 'item' }]);
      const success = `Moved ${plural(count, 'item')} (${fileSize(bytes)}) to the ${BIN}.`;
      finish({ moved: [], failed, cancelled }, count > 0 && success, 'removed');
      onLeft(left);
    });

  const openFile = async (path: string) => {
    const name = fileName(path);
    setNotice(`Opening “${name}”…`);
    try {
      await api.openFile(path);
    } catch (error) {
      setNotice(`“${name}” couldn’t be opened: ${String(error)}.`);
    }
  };

  // These two reject with a message, for the dialog that asked for the name.
  const createFolder = async (parent: string, name: string) => {
    const path = await api.createFolder(parent, name);
    setNotice(`Created the folder “${fileName(path)}”.`);
    onChanged([path]);
  };

  const rename = async (path: string, name: string) => {
    const renamed = await api.rename(path, name);
    if (renamed.from === renamed.to) return;
    setDone([...done, { kind: 'renamed', moves: [renamed], noun: 'item' }]);
    setNotice(
      `Renamed “${fileName(renamed.from)}” to “${fileName(renamed.to)}”.`,
    );
    onMoved([renamed]);
    onChanged([renamed.to]);
  };

  return {
    clipboard,
    clash,
    notice: notice?.text,
    leave,
    isBusy,
    progress,
    isCancelling,
    /** Stops the current copy or move. */
    cancel: () => {
      setCancelling(true);
      void api.cancel();
    },
    canUndo: done.length > 0 && !isBusy,
    /** Remembers folders and designs until they are pasted. */
    pickUp: (kind: TransferKind, chosen: Chosen, from: string | undefined) => {
      setClipboard({ kind, chosen, from });
      const count = plural(chosen.paths.length, chosen.noun);
      setLastingNotice(
        `${count} ready to ${kind}. Open a folder and press ${PASTE_KEYS}.`,
      );
    },
    putDown: () => {
      if (clipboard) setNotice(undefined);
      setClipboard(undefined);
    },
    cancelClash: () => setClash(undefined),
    transfer,
    unzip,
    convert,
    undo,
    deleteChosen,
    zipSets,
    cleanUp,
    openFile,
    createFolder,
    rename,
  };
}

export type FileActions = ReturnType<typeof useFileActions>;

/** Used in the middle of a sentence. */
function pesFilesAre(count: number) {
  return count === 1 ? 'the PES file is' : 'the PES files are';
}

function explain(failed: Failure[], action: string) {
  const first = failed[0];
  if (!first) return '';
  const count = plural(failed.length, 'item');
  return `${count} couldn’t be ${action}. ${fileName(first.path)}: ${first.message}.`;
}
