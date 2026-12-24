import { useState } from 'react';
import type { Folder } from './api';
import { ChooseFolder } from './ChooseFolder';
import { plural, withoutExtension } from './format';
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
  const { zipName, chosenCount, onUnzip } = props;
  const isAll = chosenCount === 0;
  const [hasNewFolder, setNewFolder] = useState(isAll);
  const [deleteZip, setDeleteZip] = useState(false);
  const name = withoutExtension(zipName);
  const what = isAll ? `“${zipName}”` : plural(chosenCount, 'item');
  return (
    <ChooseFolder
      title={`Unzip ${what} to…`}
      action="Unzip here"
      places={props.places}
      trail={props.trail}
      options={
        <>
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
        </>
      }
      onChoose={(folder) =>
        onUnzip({ folder, newFolder: hasNewFolder ? name : null, deleteZip })
      }
      onCancel={props.onCancel}
    />
  );
}
