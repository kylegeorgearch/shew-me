import type { ReactNode } from 'react';
import type { Folder, TransferKind } from './api';
import { ChooseFolder } from './ChooseFolder';
import { parentPath, plural } from './format';
import { isWithin, type Chosen } from './items';

interface PickerProps {
  kind: TransferKind | 'convert';
  /** What is being copied, moved or converted. */
  chosen: Chosen;
  places: Folder[];
  /** The folder they are in now, and everything above it. */
  trail: Folder[];
  /** Anything to say first. */
  children?: ReactNode;
  /** Anything else to choose. */
  options?: ReactNode;
  /** Whether everything else has been filled in properly. */
  isReady?: boolean;
  onChoose: (folder: Folder) => void;
  onCancel: () => void;
}

/** Asks which folder to put things in. */
export function FolderPicker(props: PickerProps) {
  const { kind, chosen, trail } = props;
  /** What was found by searching can come from many folders. */
  const isHere = (folder: string) =>
    chosen.paths.every((path) => parentPath(path) === folder);
  const count = plural(chosen.paths.length, chosen.noun);
  const verb = { copy: 'Copy', move: 'Move', convert: 'Save' }[kind];
  return (
    <ChooseFolder
      title={
        kind === 'convert' ? `Save ${count} as PES in…` : `${verb} ${count} to…`
      }
      action={`${verb} here`}
      places={props.places}
      trail={trail}
      problem={({ path }) => {
        if (isWithin(path, chosen.paths))
          return 'A folder can’t go inside itself.';
        return (
          kind === 'move' &&
          isHere(path) &&
          'They are in this folder now. Choose another one.'
        );
      }}
      note={({ path }) =>
        kind === 'copy' &&
        isHere(path) &&
        'This will make a second copy in the same folder.'
      }
      options={props.options}
      isReady={props.isReady ?? true}
      onChoose={props.onChoose}
      onCancel={props.onCancel}
    >
      {props.children}
    </ChooseFolder>
  );
}
