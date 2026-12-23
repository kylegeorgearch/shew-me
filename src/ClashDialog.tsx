import type { OnClash, TransferKind } from './api';
import { plural } from './format';
import { Modal } from './Modal';
import { NameList } from './NameList';

interface ClashProps {
  kind: TransferKind | 'unzip' | 'convert';
  names: string[];
  folderName: string;
  onChoose: (choice: OnClash) => void;
  onCancel: () => void;
}

/** Asks what to do about folders and designs whose names are already taken. */
export function ClashDialog(props: ClashProps) {
  const { kind, names, folderName, onChoose, onCancel } = props;
  return (
    <Modal title="Some names are already used" onCancel={onCancel}>
      <p>
        “{folderName}” already has {plural(names.length, 'item')} with the same
        name:
      </p>
      <NameList names={names} />
      <p>Nothing will be replaced, whichever you choose.</p>
      <div className="choices">
        <button
          type="button"
          className="main"
          onClick={() => onChoose('keepBoth')}
        >
          Keep both (add a number to the name)
        </button>
        <button type="button" onClick={() => onChoose('skip')}>
          {
            {
              copy: 'Skip these and copy the rest',
              move: 'Leave these where they are and move the rest',
              unzip: 'Skip these and unzip the rest',
              convert: 'Skip these and convert the rest',
            }[kind]
          }
        </button>
        <button type="button" onClick={onCancel}>
          Cancel
        </button>
      </div>
    </Modal>
  );
}
