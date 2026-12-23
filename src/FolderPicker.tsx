import { useState, type ReactNode } from 'react';
import type { Folder, TransferKind } from './api';
import { FolderTree } from './FolderTree';
import { plural } from './format';
import { isWithin, type Chosen } from './items';
import { Modal } from './Modal';

interface PickerProps {
  kind: TransferKind | 'convert';
  /** What is being copied, moved or converted. */
  chosen: Chosen;
  places: Folder[];
  /** The folder they are in now, and everything above it. */
  trail: Folder[];
  /** Anything to say first. */
  children?: ReactNode;
  onChoose: (folder: Folder) => void;
  onCancel: () => void;
}

/** Asks which folder to put things in. */
export function FolderPicker(props: PickerProps) {
  const { kind, chosen, places, trail, children, onChoose, onCancel } = props;
  const current = trail.at(-1);
  // Things usually go somewhere nearby.
  const [folder, setFolder] = useState(current);
  const verb = { copy: 'Copy', move: 'Move', convert: 'Save' }[kind];
  const isHere = folder !== undefined && folder.path === current?.path;
  const isInside = folder !== undefined && isWithin(folder.path, chosen);
  const isPointless = kind === 'move' && isHere;
  const note = {
    copy: 'This will make a second copy in the same folder.',
    move: 'They are in this folder now. Choose another one.',
    convert: folder?.path,
  }[kind];
  const count = plural(chosen.paths.length, chosen.noun);
  return (
    <Modal
      title={
        kind === 'convert' ? `Save ${count} as PES in…` : `${verb} ${count} to…`
      }
      onCancel={onCancel}
    >
      {children}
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
        {isInside && 'A folder can’t go inside itself.'}
        {!isInside && (isHere ? note : (folder?.path ?? 'Choose a folder.'))}
      </p>
      <div className="choices side-by-side">
        <button type="button" onClick={onCancel}>
          Cancel
        </button>
        <button
          type="button"
          className="main"
          disabled={!folder || isPointless || isInside}
          onClick={() => folder && onChoose(folder)}
        >
          {verb} here
        </button>
      </div>
    </Modal>
  );
}
