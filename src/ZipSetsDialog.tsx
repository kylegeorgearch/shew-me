import { useEffect, useRef, useState } from 'react';
import type { SetToZip } from './api';
import { plural } from './format';
import { KeepFirst } from './KeepFirst';
import { Modal } from './Modal';
import { BIN } from './platform';

interface ZipSetsProps {
  /** Those with nothing kept were chosen as a whole. */
  sets: SetToZip[];
  folderName: string;
  onZip: (sets: SetToZip[]) => void;
  onCancel: () => void;
}

export function ZipSetsDialog(props: ZipSetsProps) {
  const { sets, folderName, onZip, onCancel } = props;
  const [isKeeping, setKeeping] = useState(true);
  const button = useRef<HTMLButtonElement>(null);
  // So Enter confirms, as it does elsewhere on the computer.
  useEffect(() => button.current!.focus(), []);
  const firsts = sets
    .filter((set) => set.kept.length === 0)
    .map((set) => set.designs[0]!);
  const going = sets.map((set) =>
    isKeeping && set.kept.length === 0
      ? { kept: set.designs.slice(0, 1), designs: set.designs.slice(1) }
      : set,
  );
  const count = going.flatMap((set) => set.designs).length;
  return (
    <Modal title={`Zip ${plural(count, 'design')}?`} onCancel={onCancel}>
      <KeepFirst firsts={firsts} isKeeping={isKeeping} onChange={setKeeping} />
      <p>
        {sets.length === 1
          ? 'This makes a zip file'
          : `This makes ${plural(sets.length, 'zip file')}, one for each set,`}{' '}
        in a folder called “duplicates” in “{folderName}”.
      </p>
      <p>
        Once each zip file has been checked, the designs in it are moved to the{' '}
        {BIN}. Undo puts them back where they were.
      </p>
      <div className="choices side-by-side">
        <button type="button" onClick={onCancel}>
          Cancel
        </button>
        <button
          type="button"
          className="main"
          ref={button}
          onClick={() => onZip(going)}
        >
          Zip
        </button>
      </div>
    </Modal>
  );
}
