import type { Sameness } from './api';
import { fileSize, plural } from './format';
import type { Duplicates, DuplicatesQuery } from './useDuplicates';

interface DuplicatesBarProps {
  folderName: string;
  query: DuplicatesQuery;
  duplicates: Duplicates;
  onChange: (query: DuplicatesQuery) => void;
  /** Selects all but one of each set. */
  onSelectExtra: () => void;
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
          <button type="button" onClick={props.onSelectExtra}>
            Select all but one of each
          </button>
        )}
      </div>
    </section>
  );
}

function describe({ sets, totals, looked, status }: Duplicates) {
  const where = `${plural(looked.designs, 'design')} in ${plural(looked.folders, 'folder')}`;
  if (status === 'looking') return `Looking… Checked ${where} so far.`;
  if (status === 'stopped') return `Stopped after checking ${where}.`;
  const unopened =
    looked.unopened > 0
      ? ` ${plural(looked.unopened, 'folder')} couldn’t be opened.`
      : '';
  if (!totals) return `${plural(sets.length, 'set')} left.${unopened}`;
  const { extra, extraBytes } = totals;
  const found = `Found ${plural(totals.sets, 'set')}, with ${plural(extra, 'extra copy', 'extra copies')} using ${fileSize(extraBytes)}.`;
  const shown =
    totals.sets > sets.length
      ? ` Only the first ${plural(sets.length, 'set')} can be shown at once.`
      : '';
  return `${found}${shown}${unopened}`;
}
