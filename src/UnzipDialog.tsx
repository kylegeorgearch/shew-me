import { useState } from 'react';
import type { Folder } from './api';
import { FolderTree } from './FolderTree';
import { plural } from './format';
import { Modal } from './Modal';
import { BIN } from './platform';

export interface UnzipChoices {
  folder: Folder;
  newFolder: string | null;
  deleteZip: boolean;
}

interface UnzipProps {
  /** Such as "Roses.zip". */
  zipName: string;
  /** How many things in it were chosen. None means everything. */
  chosenCount: number;
  places: Folder[];
  /** The folder the zip file is in, and everything above it. */
  trail: Folder[];
  onUnzip: (choices: UnzipChoices) => void;
  onCancel: () => void;
}

/** Asks where to put what's in a zip file. */
export function UnzipDialog(props: UnzipProps) {
  const { zipName, chosenCount, places, trail, onUnzip, onCancel } = props;
  const isAll = chosenCount === 0;
  const [folder, setFolder] = useState(trail.at(-1));
  const [hasNewFolder, setNewFolder] = useState(isAll);
  const [deleteZip, setDeleteZip] = useState(false);
  const name = zipName.replace(/\.[^.]+$/, '');
  const what = isAll ? `“${zipName}”` : plural(chosenCount, 'item');
  return (
    <Modal title={`Unzip ${what} to…`} onCancel={onCancel}>
      <div className="picker">
        <FolderTree
          places={places}
          trail={trail}
          chosen={folder?.path}
          refreshes={0}
          onOpen={(_path, opened) => setFolder(opened)}
        />
      </div>
      <p className="picker-note">{folder?.path ?? 'Choose a folder.'}</p>
      <label className="option">
        <input
          type="checkbox"
          checked={hasNewFolder}
          onChange={(event) => setNewFolder(event.target.checked)}
        />
        Put everything in a new folder called “{name}”
      </label>
      {isAll && (
        <label className="option">
          <input
            type="checkbox"
            checked={deleteZip}
            onChange={(event) => setDeleteZip(event.target.checked)}
          />
          Move the zip file to the {BIN} afterwards
        </label>
      )}
      <div className="choices side-by-side">
        <button type="button" onClick={onCancel}>
          Cancel
        </button>
        <button
          type="button"
          className="main"
          disabled={!folder}
          onClick={() =>
            folder &&
            onUnzip({
              folder,
              newFolder: hasNewFolder ? name : null,
              deleteZip,
            })
          }
        >
          Unzip here
        </button>
      </div>
    </Modal>
  );
}
