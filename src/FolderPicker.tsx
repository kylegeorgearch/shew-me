import { useState } from 'react';
import type { Folder, TransferKind } from './api';
import { FolderTree } from './FolderTree';
import { plural } from './format';
import { Modal } from './Modal';

interface PickerProps {
  kind: TransferKind;
  /** How many designs are being copied or moved. */
  count: number;
  places: Folder[];
  /** The folder the designs are in now, and everything above it. */
  trail: Folder[];
  onChoose: (folder: Folder) => void;
  onCancel: () => void;
}

/** Asks which folder to copy or move designs to. */
export function FolderPicker(props: PickerProps) {
  const { kind, count, places, trail, onChoose, onCancel } = props;
  const current = trail.at(-1);
  // Designs usually go somewhere nearby.
  const [folder, setFolder] = useState(current);
  const verb = kind === 'copy' ? 'Copy' : 'Move';
  const isHere = folder !== undefined && folder.path === current?.path;
  const isPointless = kind === 'move' && isHere;
  const note = {
    copy: 'This will make a second copy in the same folder.',
    move: 'They are in this folder now. Choose another one.',
  }[kind];
  return (
    <Modal title={`${verb} ${plural(count, 'design')} to…`} onCancel={onCancel}>
      <div className="picker">
        <FolderTree
          places={places}
          trail={trail}
          chosen={folder?.path}
          refreshes={0}
          onOpen={(_path, opened) => setFolder(opened)}
        />
      </div>
      <p className="picker-note">
        {isHere ? note : (folder?.path ?? 'Choose a folder.')}
      </p>
      <div className="choices side-by-side">
        <button type="button" onClick={onCancel}>
          Cancel
        </button>
        <button
          type="button"
          className="main"
          disabled={!folder || isPointless}
          onClick={() => folder && onChoose(folder)}
        >
          {verb} here
        </button>
      </div>
    </Modal>
  );
}
