import { checked, fileSize, plural, unopened } from './format';
import type { Duplicates, DuplicatesQuery, Match } from './useDuplicates';

const MOST_STITCHES_APART = 5000;

interface DuplicatesBarProps {
  folderName: string;
  query: DuplicatesQuery;
  duplicates: Duplicates;
  onChange: (query: DuplicatesQuery) => void;
  /** Selects all but one of each set. */
  onSelectExtra: () => void;
  /** Zips whatever is selected. Missing if it can't be done now. */
  onZip: (() => void) | undefined;
  onStop: () => void;
  onClose: () => void;
}

export function DuplicatesBar(props: DuplicatesBarProps) {
  const { folderName, query, duplicates, onChange } = props;
  const { sets, status } = duplicates;
  const isLooking = status === 'looking';
  const changeStitches = (input: HTMLInputElement) => {
    // Not a number if it's been emptied.
    const typed = Math.round(input.valueAsNumber);
    const stitchesApart = Number.isNaN(typed)
      ? query.stitchesApart
      : Math.min(Math.max(typed, 0), MOST_STITCHES_APART);
    input.value = String(stitchesApart);
    if (stitchesApart !== query.stitchesApart) {
      onChange({ ...query, stitchesApart });
    }
  };
  return (
    <section className="panel" aria-label="Duplicates">
      <div className="panel-row">
        <strong>Duplicates in “{folderName}” and every folder inside it</strong>
        <label>
          Match{' '}
          <select
            value={query.match}
            onChange={(event) =>
              onChange({ ...query, match: event.target.value as Match })
            }
          >
            <option value="colours">Same stitching and colours</option>
            <option value="stitching">Same stitching, any colours</option>
            <option value="looks">
              Looks the same, any colours or type of file
            </option>
          </select>
        </label>
        {query.match === 'looks' && (
          <label>
            Stitch counts up to{' '}
            <input
              type="number"
              min={0}
              max={MOST_STITCHES_APART}
              // Starts again if it's changed from elsewhere.
              key={query.stitchesApart}
              defaultValue={query.stitchesApart}
              onBlur={(event) => changeStitches(event.target)}
              onKeyDown={(event) => {
                if (event.key === 'Enter') changeStitches(event.currentTarget);
              }}
            />{' '}
            apart
          </label>
        )}
        <button type="button" onClick={props.onClose}>
          Close duplicates
        </button>
      </div>
      <div className="panel-row" aria-live="polite">
        <span>{describe(duplicates)}</span>
        {isLooking && (
          <button type="button" onClick={props.onStop}>
            Stop
          </button>
        )}
        {!isLooking && (
          <button type="button" onClick={() => onChange({ ...query })}>
            Look again
          </button>
        )}
        {query.match === 'colours' && sets.length > 0 && (
          <button type="button" onClick={props.onSelectExtra}>
            Select all but one of each
          </button>
        )}
        {sets.length > 0 && (
          <button type="button" disabled={!props.onZip} onClick={props.onZip}>
            Zip selected…
          </button>
        )}
      </div>
    </section>
  );
}

function describe(duplicates: Duplicates) {
  const { sets, totals, hasMore, looked, pictures, status } = duplicates;
  const where = checked(looked.designs, 'design', looked);
  if (status === 'looking' && pictures.total > 0) {
    return `Checked ${where}. Comparing what they look like: ${pictures.done.toLocaleString('en-GB')} of ${pictures.total.toLocaleString('en-GB')}…`;
  }
  if (status === 'looking') return `Looking… Checked ${where} so far.`;
  if (status === 'stopped') return `Stopped after checking ${where}.`;
  const parts = totals
    ? [
        `Found ${plural(totals.sets, 'set')}, with ${plural(totals.extra, 'extra copy', 'extra copies')} using ${fileSize(totals.extraBytes)}.`,
        hasMore &&
          `Only the first ${plural(sets.length, 'set')} can be shown at once.`,
      ]
    : [
        `${plural(sets.length, 'set')} left.`,
        hasMore && 'Look again to find more.',
      ];
  return [...parts, unopened(looked)].filter(Boolean).join(' ');
}
