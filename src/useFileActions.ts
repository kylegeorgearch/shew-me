import { useState } from 'react';
import {
  api,
  type Failure,
  type Folder,
  type Move,
  type OnClash,
  type Report,
} from './api';
import { fileName, plural } from './format';

interface Cut {
  paths: string[];
  /** The folder they were cut from. */
  from: string;
}

interface Clash {
  paths: string[];
  folder: Folder;
  names: string[];
}

interface Done {
  kind: 'moved' | 'renamed';
  moves: Move[];
}

/**
 * Changes to files, and what to tell the user about them. `onChanged` is given
 * the new paths of any files that moved.
 */
export function useFileActions(onChanged: (paths: string[]) => void) {
  const [cut, setCut] = useState<Cut>();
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

  const finish = (report: Report, success: string) => {
    setNotice(
      [report.moved.length > 0 && success, explain(report.failed)]
        .filter(Boolean)
        .join(' '),
    );
    onChanged(report.moved.map((item) => item.to));
  };

  const move = (paths: string[], folder: Folder, onClash?: OnClash) =>
    run(async () => {
      setClash(undefined);
      setNotice('Moving…');
      const result = await api.moveDesigns(paths, folder.path, onClash);
      if (result.result === 'clash') {
        setNotice(undefined);
        setClash({ paths, folder, names: result.names });
        return;
      }
      setCut(undefined);
      if (result.moved.length > 0) {
        setDone([...done, { kind: 'moved', moves: result.moved }]);
      }
      const count = plural(result.moved.length, 'design');
      finish(result, `Moved ${count} to “${folder.name}”.`);
      if (result.moved.length + result.failed.length === 0) {
        setNotice('Nothing was moved.');
      }
    });

  const undo = () =>
    run(async () => {
      const last = done.at(-1);
      if (!last) return;
      const report = await api.undoMove(last.moves);
      // Keep any that failed, so they can be tried again.
      const failed = new Set(report.failed.map((item) => item.path));
      const moves = last.moves.filter((item) => failed.has(item.to));
      const rest = done.slice(0, -1);
      setDone(moves.length > 0 ? [...rest, { ...last, moves }] : rest);
      const count = plural(report.moved.length, 'design');
      const success =
        last.kind === 'renamed'
          ? `Undone: the name is “${fileName(last.moves[0]!.from)}” again.`
          : `Undone: ${count} put back.`;
      finish(report, success);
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
    cut,
    clash,
    notice,
    isBusy,
    canUndo: done.length > 0 && !isBusy,
    cutDesigns: (paths: string[], from: string) => {
      setCut({ paths, from });
      setNotice(
        `${plural(paths.length, 'design')} ready to move. Open a folder and choose Paste.`,
      );
    },
    cancelCut: () => {
      if (cut) setNotice(undefined);
      setCut(undefined);
    },
    cancelClash: () => setClash(undefined),
    move,
    undo,
    createFolder,
    rename,
  };
}

function explain(failed: Failure[]) {
  const first = failed[0];
  if (!first) return '';
  const count = plural(failed.length, 'item');
  return `${count} couldn’t be moved. ${fileName(first.path)}: ${first.message}.`;
}
