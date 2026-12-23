import { useEffect, useRef } from 'react';
import { fileName, plural } from './format';
import type { Chosen } from './items';
import { Modal } from './Modal';
import { NameList } from './NameList';
import { BIN } from './platform';

interface DeleteProps {
  chosen: Chosen;
  hasFolders: boolean;
  /** Matching designs that wouldn't have a single copy left. */
  lastCopies: number;
  onDelete: () => void;
  onCancel: () => void;
}

export function DeleteDialog(props: DeleteProps) {
  const { chosen, hasFolders, lastCopies, onDelete, onCancel } = props;
  const { paths, noun } = chosen;
  const button = useRef<HTMLButtonElement>(null);
  // So Enter confirms, as it does elsewhere on the computer.
  useEffect(() => button.current!.focus(), []);
  return (
    <Modal title={`Delete ${plural(paths.length, noun)}?`} onCancel={onCancel}>
      <NameList names={paths.map(fileName)} />
      {hasFolders && (
        <p>
          <strong>Everything inside a folder will be deleted too</strong>,
          including any files that aren’t shown here.
        </p>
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
        <button type="button" className="main" ref={button} onClick={onDelete}>
          Delete
        </button>
      </div>
    </Modal>
  );
}
