import { useEffect, useRef } from 'react';
import { plural } from './format';
import { Modal } from './Modal';
import { BIN } from './platform';

interface ZipExtrasProps {
  /** Paths of matching designs. The first of each set is kept. */
  sets: string[][];
  /** There were too many sets to show, so some won't be zipped. */
  hasMore: boolean;
  folderName: string;
  onZip: () => void;
  onCancel: () => void;
}

export function ZipExtrasDialog(props: ZipExtrasProps) {
  const { sets, hasMore, folderName, onZip, onCancel } = props;
  const button = useRef<HTMLButtonElement>(null);
  // So Enter confirms, as it does elsewhere on the computer.
  useEffect(() => button.current!.focus(), []);
  const extra = sets.flat().length - sets.length;
  return (
    <Modal
      title={`Zip ${plural(extra, 'extra copy', 'extra copies')}?`}
      onCancel={onCancel}
    >
      <p>
        <strong>The first design in each set stays where it is.</strong> The
        others go into {plural(sets.length, 'zip file')}, one for each set, in a
        folder called “duplicates” in “{folderName}”.
      </p>
      <p>
        Once each zip file has been checked, the designs in it are moved to the{' '}
        {BIN}. Undo puts them back where they were.
      </p>
      {hasMore && (
        <p>
          This only does the sets that are shown. Look again afterwards to find
          the rest.
        </p>
      )}
      <div className="choices side-by-side">
        <button type="button" onClick={onCancel}>
          Cancel
        </button>
        <button type="button" className="main" ref={button} onClick={onZip}>
          Zip
        </button>
      </div>
    </Modal>
  );
}
