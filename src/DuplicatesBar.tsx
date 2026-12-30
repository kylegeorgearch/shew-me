import type { Sameness } from './api';
import { checked, fileSize, plural, unopened } from './format';
import type { Duplicates, DuplicatesQuery } from './useDuplicates';

interface DuplicatesBarProps {
  folderName: string;
  query: DuplicatesQuery;
  duplicates: Duplicates;
  onChange: (query: DuplicatesQuery) => void;
  /** Selects all but one of each set. */
  onSelectExtra: () => void;
  /** Missing if it can't be done now. */
  onZipExtra: (() => void) | undefined;
  onStop: () => void;
  onClose: () => void;
}

export function DuplicatesBar(props: DuplicatesBarProps) {
  const { folderName, query, duplicates, onChange } = props;
  const { sets, status } = duplicates;
  const isLooking = status === 'looking';
  return (
    <section className="panel" aria-label="Duplicates">
      <div className="panel-row">
        <strong>Duplicates in “{folderName}” and every folder inside it</strong>
        <label>
          Match{' '}
          <select
            value={query.sameness}
            onChange={(event) =>
              onChange({ sameness: event.target.value as Sameness })
            }
          >
            <option value="colours">Same stitching and colours</option>
            <option value="stitching">Same stitching, any colours</option>
            <option value="anyType">
              Same stitching, any colours or type of file
            </option>
          </select>
        </label>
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
        {query.sameness === 'colours' && sets.length > 0 && (
          <>
            <button type="button" onClick={props.onSelectExtra}>
              Select all but one of each
            </button>
            <button
              type="button"
              disabled={!props.onZipExtra}
              onClick={props.onZipExtra}
            >
              Zip all but one of each…
            </button>
          </>
        )}
      </div>
    </section>
  );
}

function describe(duplicates: Duplicates) {
  const { sets, totals, hasMore, looked, status } = duplicates;
  const where = checked(looked.designs, 'design', looked);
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
