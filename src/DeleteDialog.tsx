import { useEffect, useRef } from 'react';
import { fileName, plural } from './format';
import type { Chosen } from './items';
import { Modal } from './Modal';
import { NameList } from './NameList';
import { BIN } from './platform';
import { useFolderCount } from './useFolderCount';

/** What else there is to know about whatever would be deleted. */
export interface Deleting {
  chosen: Chosen;
  /** The folders among them, which may have designs inside. */
  folders: string[];
  /** How many of them are designs. */
  designs: number;
  /** How many of them are zip files. */
  zips: number;
  /** Matching designs that wouldn't have a single copy left. */
  lastCopies: number;
}

interface DeleteProps extends Deleting {
  onDelete: () => void;
  onCancel: () => void;
}

export function DeleteDialog(props: DeleteProps) {
  const { chosen, folders, lastCopies, onDelete, onCancel } = props;
  const { paths, noun } = chosen;
  const counted = useFolderCount(folders);
  const hasFolders = folders.length > 0;
  const isCounting = hasFolders && counted.status === 'counting';
  const button = useRef<HTMLButtonElement>(null);
  // So Enter confirms, as it does elsewhere on the computer.
  useEffect(() => {
    if (!isCounting) button.current!.focus();
  }, [isCounting]);
  const designs = props.designs + counted.designs;
  const zips = props.zips + counted.archives;
  return (
    <Modal title={`Delete ${plural(paths.length, noun)}?`} onCancel={onCancel}>
      <NameList names={paths.map(fileName)} />
      {hasFolders && (
        <>
          <p aria-live="polite">
            {isCounting &&
              `Counting the designs… ${designs.toLocaleString('en-GB')} so far.`}
            {counted.status === 'failed' &&
              'The designs inside couldn’t be counted.'}
            {counted.status === 'done' && (
              <strong>
                {designs === 0
                  ? 'No designs will be deleted.'
                  : `${plural(designs, 'design')} will be deleted.`}
              </strong>
            )}
            {counted.status === 'done' &&
              zips > 0 &&
              ` ${plural(zips, 'zip file')} will go too, and may have designs inside.`}
            {counted.status === 'done' &&
              counted.unopened > 0 &&
              ` ${plural(counted.unopened, 'folder')} couldn’t be opened, so there may be more.`}
          </p>
          <p>
            Everything inside a folder will be deleted too, including any files
            that aren’t shown here.
          </p>
        </>
      )}
      {lastCopies > 0 && (
        <p>
          <strong>
            You have selected every copy of {plural(lastCopies, 'design')}.
          </strong>{' '}
          To keep one of each, go back and choose “Select all but one of each”.
        </p>
      )}
      <p>
        You can get deleted {noun}s back from the {BIN}.
      </p>
      <div className="choices side-by-side">
        <button type="button" onClick={onCancel}>
          Cancel
        </button>
        <button
          type="button"
          className="main"
          ref={button}
          disabled={isCounting}
          onClick={onDelete}
        >
          Delete
        </button>
      </div>
    </Modal>
  );
}
