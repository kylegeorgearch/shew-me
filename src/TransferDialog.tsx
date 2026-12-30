import { useState } from 'react';
import type { Folder, TransferKind } from './api';
import { FolderPicker } from './FolderPicker';
import type { Chosen } from './items';
import { KeepFirst } from './KeepFirst';

interface TransferProps {
  how: TransferKind;
  chosen: Chosen;
  /** The first of each whole set of matching designs that was chosen. */
  firsts: string[];
  places: Folder[];
  trail: Folder[];
  onChoose: (chosen: Chosen, folder: Folder) => void;
  onCancel: () => void;
}

/** Asks where to copy or move things to. */
export function TransferDialog(props: TransferProps) {
  const { how, chosen, places, trail, onChoose, onCancel } = props;
  const [isKeeping, setKeeping] = useState(true);
  // Copying leaves them all where they are anyway.
  const firsts = how === 'move' ? props.firsts : [];
  const kept = new Set(isKeeping ? firsts : []);
  const going = {
    ...chosen,
    paths: chosen.paths.filter((path) => !kept.has(path)),
  };
  return (
    <FolderPicker
      kind={how}
      chosen={going}
      places={places}
      trail={trail}
      options={
        <KeepFirst
          firsts={firsts}
          isKeeping={isKeeping}
          onChange={setKeeping}
        />
      }
      onChoose={(folder) => onChoose(going, folder)}
      onCancel={onCancel}
    />
  );
}
