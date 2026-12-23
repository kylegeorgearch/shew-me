import { useState } from 'react';
import {
  api,
  type Failure,
  type Folder,
  type Move,
  type OnClash,
  type Report,
  type TransferKind,
} from './api';
import { fileName, plural } from './format';
import { BIN, PASTE_KEYS } from './platform';

/** Designs to be pasted, after cutting or copying with the keyboard. */
interface Clipboard {
  kind: TransferKind;
  paths: string[];
  /** The folder they were in. */
  from: string;
}

interface Clash {
  kind: TransferKind;
  paths: string[];
  folder: Folder;
  names: string[];
}

interface Changed {
  kind: 'copied' | 'moved' | 'renamed';
  moves: Move[];
}

/** Only the user can undo this, so undo has to say so. */
interface Deleted {
  kind: 'deleted';
}

type Done = Changed | Deleted;

/**
 * Changes to files, and what to tell the user about them. `onChanged` is given
 * the new paths of any files that changed.
 */
export function useFileActions(onChanged: (paths: string[]) => void) {
  const [clipboard, setClipboard] = useState<Clipboard>();
  const [clash, setClash] = useState<Clash>();
  const [notice, setNotice] = useState<string>();
  const [isBusy, setBusy] = useState(false);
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

  /** `success` is false if nothing worked. */
  const finish = (report: Report, success: string | false, failure: string) => {
    setNotice(
      [success, explain(report.failed, failure)].filter(Boolean).join(' '),
    );
    onChanged(report.moved.map((item) => item.to));
  };

  const transfer = (
    kind: TransferKind,
    paths: string[],
    folder: Folder,
    onClash?: OnClash,
  ) =>
    run(async () => {
      setClash(undefined);
      setNotice(kind === 'copy' ? 'Copying…' : 'Moving…');
      const result = await api.transferDesigns(
        kind,
        paths,
        folder.path,
        onClash,
      );
      if (result.result === 'clash') {
        setNotice(undefined);
        setClash({ kind, paths, folder, names: result.names });
        return;
      }
      // Copied designs can be pasted again. Moved ones have gone.
      if (kind === 'move') setClipboard(undefined);
      const past = kind === 'copy' ? 'copied' : 'moved';
      if (result.moved.length > 0) {
        setDone([...done, { kind: past, moves: result.moved }]);
      }
      const count = plural(result.moved.length, 'design');
      const verb = kind === 'copy' ? 'Copied' : 'Moved';
      const success = `${verb} ${count} to “${folder.name}”.`;
      finish(result, result.moved.length > 0 && success, past);
      if (result.moved.length + result.failed.length === 0) {
        setNotice(`Nothing was ${past}.`);
      }
    });

  const undo = () =>
    run(async () => {
      const last = done.at(-1);
      if (!last) return;
      if (last.kind === 'deleted') {
        // Don't undo whatever came before instead, unless they ask again.
        setDone(done.slice(0, -1));
        setNotice(`To get deleted designs back, restore them from the ${BIN}.`);
        return;
      }
      const report =
        last.kind === 'copied'
          ? await api.undoCopy(last.moves)
          : await api.undoMove(last.moves);
      // Keep any that failed, so they can be tried again.
      const failed = new Set(report.failed.map((item) => item.path));
      const moves = last.moves.filter((item) => failed.has(item.to));
      const rest = done.slice(0, -1);
      setDone(moves.length > 0 ? [...rest, { ...last, moves }] : rest);
      const count = report.moved.length;
      const success = {
        copied: `Undone: ${plural(count, 'copy', 'copies')} removed.`,
        moved: `Undone: ${plural(count, 'design')} put back.`,
        renamed: `Undone: the name is “${fileName(last.moves[0]!.from)}” again.`,
      }[last.kind];
      finish(
        report,
        count > 0 && success,
        last.kind === 'copied' ? 'removed' : 'put back',
      );
    });

  const deleteDesigns = (paths: string[]) =>
    run(async () => {
      setNotice('Deleting…');
      const failed = await api.deleteDesigns(paths);
      const count = paths.length - failed.length;
      if (count > 0) setDone([...done, { kind: 'deleted' }]);
      const success = `Moved ${plural(count, 'design')} to the ${BIN}.`;
      finish({ moved: [], failed }, count > 0 && success, 'deleted');
    });

  // These two reject with a message, for the dialog that asked for the name.
  const createFolder = async (parent: string, name: string) => {
    const path = await api.createFolder(parent, name);
    setNotice(`Created the folder “${fileName(path)}”.`);
    onChanged([path]);
  };

  const rename = async (path: string, name: string) => {
    const renamed = await api.rename(path, name);
    if (renamed.from === renamed.to) return;
    setDone([...done, { kind: 'renamed', moves: [renamed] }]);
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
    canUndo: done.length > 0 && !isBusy,
    /** Remembers designs until they are pasted. */
    pickUp: (kind: TransferKind, paths: string[], from: string) => {
      setClipboard({ kind, paths, from });
      const count = plural(paths.length, 'design');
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
    undo,
    deleteDesigns,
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
