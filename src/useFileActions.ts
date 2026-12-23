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
  const [done, setDone] = useState<Move[][]>([]);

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
      if (result.moved.length > 0) setDone([...done, result.moved]);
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
      const report = await api.undoMove(last);
      // Keep any that failed, so they can be tried again.
      const failed = new Set(report.failed.map((item) => item.path));
      const left = last.filter((item) => failed.has(item.to));
      setDone([...done.slice(0, -1), ...(left.length > 0 ? [left] : [])]);
      const count = plural(report.moved.length, 'design');
      finish(report, `Undone: ${count} put back.`);
    });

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
  };
}

function explain(failed: Failure[]) {
  const first = failed[0];
  if (!first) return '';
  const count = plural(failed.length, 'design');
  return `${count} couldn’t be moved. ${fileName(first.path)}: ${first.message}.`;
}
