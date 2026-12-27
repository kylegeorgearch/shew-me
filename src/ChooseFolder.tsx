import { useState, type ReactNode } from 'react';
import type { Folder } from './api';
import { FolderTree } from './FolderTree';
import { Modal } from './Modal';

interface ChooseFolderProps {
  title: string;
  /** What the button says. */
  action: string;
  places: Folder[];
  /** The folder to start with, and everything above it. */
  trail: Folder[];
  /** Why a folder can't be used. */
  problem?: (folder: Folder) => string | false;
  /** Something to know about a folder. Otherwise it says where it is. */
  note?: (folder: Folder) => string | false;
  /** Anything to say first. */
  children?: ReactNode;
  /** Anything else to choose. */
  options?: ReactNode;
  /** Whether they have been filled in properly. */
  isReady?: boolean;
  onChoose: (folder: Folder) => void;
  onCancel: () => void;
}

/** Asks for a folder. */
export function ChooseFolder(props: ChooseFolderProps) {
  const {
    places,
    trail,
    children,
    options,
    isReady = true,
    onChoose,
    onCancel,
  } = props;
  // Things usually go somewhere nearby.
  const [folder, setFolder] = useState(trail.at(-1));
  const problem = folder && props.problem?.(folder);
  const note = folder
    ? problem || props.note?.(folder) || folder.path
    : 'Choose a folder.';
  return (
    <Modal title={props.title} onCancel={onCancel}>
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
      <p className="picker-note">{note}</p>
      {options}
      <div className="choices side-by-side">
        <button type="button" onClick={onCancel}>
          Cancel
        </button>
        <button
          type="button"
          className="main"
          disabled={!folder || Boolean(problem) || !isReady}
          onClick={() => folder && onChoose(folder)}
        >
          {props.action}
        </button>
      </div>
    </Modal>
  );
}
