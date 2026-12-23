import type { OnClash, TransferKind } from './api';
import { plural } from './format';
import { Modal } from './Modal';

const MAX_NAMES = 5;

interface ClashProps {
  kind: TransferKind;
  names: string[];
  folderName: string;
  onChoose: (choice: OnClash) => void;
  onCancel: () => void;
}

/** Asks what to do about designs whose names are already taken. */
export function ClashDialog(props: ClashProps) {
  const { kind, names, folderName, onChoose, onCancel } = props;
  const more = names.length - MAX_NAMES;
  return (
    <Modal title="Some names are already used" onCancel={onCancel}>
      <p>
        “{folderName}” already has {plural(names.length, 'design')} with the
        same name:
      </p>
      <ul className="names">
        {names.slice(0, MAX_NAMES).map((name) => (
          <li key={name}>{name}</li>
        ))}
        {more > 0 && <li>and {more.toLocaleString('en-GB')} more</li>}
      </ul>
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
          {kind === 'copy'
            ? 'Skip these and copy the rest'
            : 'Leave these where they are and move the rest'}
        </button>
        <button type="button" onClick={onCancel}>
          Cancel
        </button>
      </div>
    </Modal>
  );
}
