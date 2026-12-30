import { fileName } from './format';

interface KeepFirstProps {
  /** The first design of each set that was chosen as a whole. */
  firsts: string[];
  isKeeping: boolean;
  onChange: (isKeeping: boolean) => void;
}

/** Offers to leave one of each set of matching designs where it is. */
export function KeepFirst({ firsts, isKeeping, onChange }: KeepFirstProps) {
  if (firsts.length === 0) return null;
  return (
    <label className="option">
      <input
        type="checkbox"
        checked={isKeeping}
        onChange={(event) => onChange(event.target.checked)}
      />
      {firsts.length === 1
        ? `Leave the first one, “${fileName(firsts[0]!)}”, where it is`
        : 'Leave the first design in each set where it is'}
    </label>
  );
}
