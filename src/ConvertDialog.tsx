import { useState } from 'react';
import type { DesignFile, Folder, Outcome } from './api';
import { ConvertNote } from './ConvertNote';
import { FolderNameField } from './FolderNameField';
import { FolderPicker } from './FolderPicker';
import type { Chosen } from './items';
import type { Settings } from './settings';
import { useNameCheck } from './useNameCheck';

interface ConvertProps {
  chosen: Chosen;
  designs: DesignFile[];
  /** Nothing can be moved out of a zip file. */
  isInZip: boolean;
  /** What to start with. */
  settings: Settings;
  outcomes: ReadonlyMap<string, Outcome>;
  places: Folder[];
  trail: Folder[];
  /** `originals` is the name of the folder to move them into, if any. */
  onConvert: (folder: Folder, originals: string | null) => void;
  onCancel: () => void;
}

/** Asks where to save converted designs, and what to do with the originals. */
export function ConvertDialog(props: ConvertProps) {
  const { designs, isInZip, settings, onConvert } = props;
  const [isMoving, setMoving] = useState(settings.moveOriginals && !isInZip);
  const [name, setName] = useState(settings.originalsFolder);
  const { problem, isAllowed } = useNameCheck(name);
  const originals = isMoving ? name.trim() : null;
  return (
    <FolderPicker
      kind="convert"
      chosen={props.chosen}
      places={props.places}
      trail={props.trail}
      isReady={!isMoving || isAllowed}
      options={
        isInZip ? (
          <p>
            These designs are inside a zip file, so the originals can’t be moved
            into a folder.
          </p>
        ) : (
          <>
            <label className="option">
              <input
                type="checkbox"
                checked={isMoving}
                onChange={(event) => setMoving(event.target.checked)}
              />
              Move the originals into a folder afterwards
            </label>
            {isMoving && (
              <FolderNameField
                label="Folder name"
                name={name}
                problem={problem}
                onChange={setName}
              />
            )}
          </>
        )
      }
      onChoose={(folder) => onConvert(folder, originals)}
      onCancel={props.onCancel}
    >
      <ConvertNote
        designs={designs}
        outcomes={props.outcomes}
        originals={originals}
      />
    </FolderPicker>
  );
}
