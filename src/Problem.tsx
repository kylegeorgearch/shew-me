import { useEffect, useState, type ReactNode } from 'react';
import { api, type Folder } from './api';

interface ProblemProps {
  /** The folder that can't be opened. */
  path: string;
  /** Changes when a drive is plugged in or unplugged. */
  places: Folder[];
  onOpen: (path: string) => void;
  children: ReactNode;
}

/**
 * Says why a folder can't be opened. A drive can come back with a different
 * letter, so if the same folder is on another drive, it offers to open that.
 */
export function Problem({ path, places, onOpen, children }: ProblemProps) {
  const [found, setFound] = useState<Folder[]>([]);
  useEffect(() => {
    let isStale = false;
    api.findElsewhere(path).then(
      (folders) => {
        if (!isStale) setFound(folders);
      },
      () => {},
    );
    return () => {
      isStale = true;
    };
    // oxlint-disable-next-line react/exhaustive-effect-dependencies -- look again when drives change
  }, [path, places]);

  return (
    <div className="problem" role="alert">
      <p>{children}</p>
      {found.map((folder) => (
        <p key={folder.path}>
          There’s a folder with the same name on “{folder.name}”.{' '}
          <button type="button" onClick={() => onOpen(folder.path)}>
            Open it
          </button>
        </p>
      ))}
    </div>
  );
}
