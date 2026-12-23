import { useEffect, useRef } from 'react';
import { fileName, plural } from './format';
import { Modal } from './Modal';
import { NameList } from './NameList';
import { BIN } from './platform';

interface DeleteProps {
  paths: string[];
  onDelete: () => void;
  onCancel: () => void;
}

export function DeleteDialog({ paths, onDelete, onCancel }: DeleteProps) {
  const button = useRef<HTMLButtonElement>(null);
  // So Enter confirms, as it does elsewhere on the computer.
  useEffect(() => button.current!.focus(), []);
  return (
    <Modal
      title={`Delete ${plural(paths.length, 'design')}?`}
      onCancel={onCancel}
    >
      <NameList names={paths.map(fileName)} />
      <p>You can get deleted designs back from the {BIN}.</p>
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
