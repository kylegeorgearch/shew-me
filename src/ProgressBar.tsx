import type { Progress } from './api';

interface ProgressProps {
  progress: Progress;
  isCancelling: boolean;
  onCancel: () => void;
}

/** How a long copy or move is getting on, and a way to stop it. */
export function ProgressBar(props: ProgressProps) {
  const { progress, isCancelling, onCancel } = props;
  const { done, total } = progress;
  const isCounting = total === 0;
  const isFinishing = !isCounting && done >= total;
  let label = `${done.toLocaleString('en-GB')} of ${total.toLocaleString('en-GB')} files`;
  if (isCounting) label = 'Getting ready…';
  if (isFinishing) label = 'Finishing…';
  if (isCancelling) label = 'Cancelling…';
  return (
    <div className="progress">
      <progress
        aria-label="Files done"
        // Without a value, it shows that something is happening.
        value={isCounting ? undefined : done}
        max={isCounting ? undefined : total}
      />
      <span>{label}</span>
      <button type="button" disabled={isCancelling} onClick={onCancel}>
        Cancel
      </button>
    </div>
  );
}
