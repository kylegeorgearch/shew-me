import { useState } from 'react';
import {
  api,
  type ClutterKind,
  type ExtractRequest,
  type Failure,
  type Folder,
  type Move,
  type OnClash,
  type Progress,
  type Report,
  type TransferKind,
  type TransferResult,
} from './api';
import { fileName, fileSize, plural } from './format';
import type { Chosen } from './items';
import { BIN, PASTE_KEYS } from './platform';

/** Folders and designs to be pasted, after cutting or copying with the keyboard. */
interface Clipboard {
  kind: TransferKind;
  chosen: Chosen;
  /** The folder they were in. */
  from: string;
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

type Done = Changed | Deleted | Made;

/**
 * Changes to files, and what to tell the user about them. `onChanged` is given
 * the new paths of any files that changed.
 */
export function useFileActions(onChanged: (paths: string[]) => void) {
  const [clipboard, setClipboard] = useState<Clipboard>();
  const [clash, setClash] = useState<Clash>();
  const [notice, setNotice] = useState<string>();
  const [isBusy, setBusy] = useState(false);
  /** Only while files are being changed. */
  const [progress, setProgress] = useState<Progress>();
  const [isCancelling, setCancelling] = useState(false);
  /** Everything that can be undone, latest last. */
  const [done, setDone] = useState<Done[]>([]);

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
  const finish = (report: Report, success: string | false, failure: string) => {
    setNotice(
      [
        report.cancelled && 'Cancelled.',
        success,
        explain(report.failed, failure),
      ]
        .filter(Boolean)
        .join(' '),
    );
    onChanged(report.moved.map((item) => item.to));
  };

  const transfer = (
    kind: TransferKind,
    chosen: Chosen,
    folder: Folder,
    onClash?: OnClash,
  ) =>
    run(async () => {
      setClash(undefined);
      setNotice(kind === 'copy' ? 'Copying…' : 'Moving…');
      const result = await follow(
        api.transfer(kind, chosen.paths, folder.path, onClash),
      );
      if (result.result === 'clash') {
        setNotice(undefined);
        setClash({
          kind,
          folder,
          names: result.names,
          retry: (choice) => void transfer(kind, chosen, folder, choice),
        });
        return;
      }
      // Copied items can be pasted again. Moved ones have gone.
      if (kind === 'move') setClipboard(undefined);
      const past = kind === 'copy' ? 'copied' : 'moved';
      if (result.moved.length > 0) {
        setDone([
          ...done,
          { kind: past, moves: result.moved, noun: chosen.noun },
        ]);
      }
      const count = plural(result.moved.length, chosen.noun);
      const verb = kind === 'copy' ? 'Copied' : 'Moved';
      const success = `${verb} ${count} to “${folder.name}”.`;
      finish(result, result.moved.length > 0 && success, past);
      if (result.moved.length + result.failed.length === 0) {
        const start = result.cancelled ? 'Cancelled. ' : '';
        setNotice(`${start}Nothing was ${past}.`);
      }
    });

  /** `onUnzipped` is called if anything was unzipped. */
  const unzip = async (
    request: ExtractRequest,
    folder: Folder,
    onUnzipped: () => void,
    onClash?: OnClash,
  ): Promise<void> =>
    run(async () => {
      setClash(undefined);
      setNotice('Unzipping…');
      const name = fileName(request.zip);
      let result: TransferResult;
      try {
        result = await follow(api.extract(request, onClash));
      } catch (error) {
        setNotice(
          `“${name}” couldn’t be unzipped: ${String(error).replace(/\.$/, '')}.`,
        );
        return;
      }
      if (result.result === 'clash') {
        setNotice(undefined);
        setClash({
          kind: 'unzip',
          folder,
          names: result.names,
          retry: (choice) => void unzip(request, folder, onUnzipped, choice),
        });
        return;
      }
      const paths = result.moved.map((item) => item.to);
      if (paths.length > 0) {
        // Undoing starts with the zip file, or everything would be in the bin.
        const isDeleted =
          request.deleteZip &&
          onClash !== 'skip' &&
          !result.cancelled &&
          result.failed.length === 0;
        setDone([
          ...done,
          { kind: 'made', moves: result.moved, what: 'what was unzipped is' },
          ...(isDeleted
            ? [{ kind: 'deleted' as const, noun: 'zip file' as const }]
            : []),
        ]);
        onUnzipped();
      }
      finish(
        result,
        paths.length > 0 && `Unzipped “${name}” to “${folder.name}”.`,
        paths.length > 0 && request.deleteZip ? 'deleted' : 'unzipped',
      );
      if (paths.length + result.failed.length === 0) {
        const start = result.cancelled ? 'Cancelled. ' : '';
        setNotice(`${start}Nothing was unzipped.`);
      }
    });

  const convert = async (
    designs: string[],
    folder: Folder,
    onClash?: OnClash,
  ): Promise<void> =>
    run(async () => {
      setClash(undefined);
      setNotice('Converting…');
      const result = await follow(api.convert(designs, folder.path, onClash));
      if (result.result === 'clash') {
        setNotice(undefined);
        setClash({
          kind: 'convert',
          folder,
          names: result.names,
          retry: (choice) => void convert(designs, folder, choice),
        });
        return;
      }
      const paths = result.moved.map((item) => item.to);
      if (paths.length > 0) {
        const what =
          paths.length === 1 ? 'the PES file is' : 'the PES files are';
        setDone([...done, { kind: 'made', moves: result.moved, what }]);
      }
      const count = plural(paths.length, 'PES file');
      finish(
        result,
        paths.length > 0 && `Saved ${count} in “${folder.name}”.`,
        'converted',
      );
      if (paths.length + result.failed.length === 0) {
        const start = result.cancelled ? 'Cancelled. ' : '';
        setNotice(`${start}Nothing was converted.`);
      }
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
        setNotice('Undoing…');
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
      const isCopy = last.kind === 'copied';
      setNotice('Undoing…');
      const report = await follow(
        isCopy ? api.undoCopy(last.moves) : api.undoMove(last.moves),
      );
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
      setNotice('Deleting…');
      const result = await follow(api.delete(paths));
      const { deleted, failed, cancelled } = result;
      const count = deleted.length;
      if (count > 0) setDone([...done, { kind: 'deleted', noun }]);
      const success = `Moved ${plural(count, noun)} to the ${BIN}.`;
      finish({ moved: [], failed, cancelled }, count > 0 && success, 'deleted');
    });

  /** `onLeft` is given whatever is still there. */
  const cleanUp = (
    kinds: string[],
    keep: string[],
    onLeft: (left: ClutterKind[]) => void,
  ) =>
    run(async () => {
      setNotice('Cleaning up…');
      const result = await follow(api.cleanUp(kinds, keep));
      const { count, bytes, failed, cancelled, left } = result;
      if (count > 0) setDone([...done, { kind: 'deleted', noun: 'item' }]);
      const success = `Moved ${plural(count, 'item')} (${fileSize(bytes)}) to the ${BIN}.`;
      finish({ moved: [], failed, cancelled }, count > 0 && success, 'removed');
      onLeft(left);
    });

  const openDesign = async (path: string) => {
    const name = fileName(path);
    setNotice(`Opening “${name}”…`);
    try {
      await api.openDesign(path);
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
    onChanged([renamed.to]);
  };

  return {
    clipboard,
    clash,
    notice,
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
    pickUp: (kind: TransferKind, chosen: Chosen, from: string) => {
      setClipboard({ kind, chosen, from });
      const count = plural(chosen.paths.length, chosen.noun);
      setNotice(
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
    cleanUp,
    openDesign,
    createFolder,
    rename,
  };
}

function explain(failed: Failure[], action: string) {
  const first = failed[0];
  if (!first) return '';
  const count = plural(failed.length, 'item');
  return `${count} couldn’t be ${action}. ${fileName(first.path)}: ${first.message}.`;
}
