import { useEffect, useRef, useState } from 'react';
import { Modal } from './Modal';

interface CloseProps {
  onClose: () => void;
  onCancel: () => void;
}

/** Shown when the window is closed while files are being changed. */
export function CloseDialog({ onClose, onCancel }: CloseProps) {
  const [isClosing, setClosing] = useState(false);
  const button = useRef<HTMLButtonElement>(null);
  // So pressing Enter by mistake doesn't stop anything.
  useEffect(() => button.current!.focus(), []);
  return (
    <Modal title="Files are still being changed" onCancel={onCancel}>
      <p>
        If you close now, whatever has finished will stay that way, and the rest
        will be left as it was. <strong>Nothing will be lost.</strong>
      </p>
      <div className="choices side-by-side">
        <button
          type="button"
          disabled={isClosing}
          onClick={() => {
            setClosing(true);
            onClose();
          }}
        >
          {isClosing ? 'Stopping…' : 'Stop and close'}
        </button>
        <button type="button" className="main" ref={button} onClick={onCancel}>
          Keep going
        </button>
      </div>
    </Modal>
  );
}
