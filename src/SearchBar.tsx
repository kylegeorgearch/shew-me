import type { SearchQuery } from './api';
import { checked, unopened } from './format';
import type { Search } from './useSearch';

/** Common hoop sizes in millimetres. */
const HOOPS: [number, number][] = [
  [100, 100],
  [130, 180],
  [160, 260],
  [200, 200],
  [200, 300],
  [240, 240],
  [360, 200],
];

interface SearchBarProps {
  folderName: string;
  query: SearchQuery;
  /** Missing until something has been asked for. */
  search: Search | undefined;
  onChange: (query: SearchQuery) => void;
  onStop: () => void;
  onClose: () => void;
}

export function SearchBar(props: SearchBarProps) {
  const { folderName, query, search, onChange, onStop, onClose } = props;
  const limit = (name: NumberKey, label: string) => (
    <input
      type="number"
      min={0}
      aria-label={label}
      disabled={query.brokenOnly}
      value={query[name] ?? ''}
      onChange={(event) => {
        const value = event.target.valueAsNumber;
        const isLimit = Number.isInteger(value) && value >= 0;
        onChange({ ...query, [name]: isLimit ? value : undefined });
      }}
    />
  );
  return (
    <search
      className="panel"
      onKeyDown={(event) => {
        if (event.key === 'Escape') onClose();
      }}
    >
      <div className="panel-row">
        <input
          type="search"
          autoFocus
          aria-label="Words to look for"
          placeholder={`Search “${folderName}” and every folder inside it`}
          value={query.words}
          onChange={(event) =>
            onChange({ ...query, words: event.target.value })
          }
        />
        <button type="button" onClick={onClose}>
          Close search
        </button>
      </div>
      <div className="panel-row">
        <span>
          Stitches {limit('minStitches', 'Fewest stitches')} to{' '}
          {limit('maxStitches', 'Most stitches')}
        </span>
        <span>
          Colours {limit('minColours', 'Fewest colours')} to{' '}
          {limit('maxColours', 'Most colours')}
        </span>
        <label>
          Fits hoop{' '}
          <select
            value={query.hoop?.join('x') ?? ''}
            disabled={query.brokenOnly}
            onChange={(event) => {
              const chosen = HOOPS.find(
                (hoop) => hoop.join('x') === event.target.value,
              );
              onChange({ ...query, hoop: chosen });
            }}
          >
            <option value="">Any size</option>
            {HOOPS.map((hoop) => (
              <option key={hoop.join('x')} value={hoop.join('x')}>
                {hoop.join(' × ')} mm
              </option>
            ))}
          </select>
        </label>
        <label>
          <input
            type="checkbox"
            checked={query.brokenOnly ?? false}
            onChange={(event) =>
              onChange({
                ...query,
                brokenOnly: event.target.checked || undefined,
              })
            }
          />{' '}
          Only broken designs
        </label>
      </div>
      {search && (
        <div className="panel-row" aria-live="polite">
          <span>{describe(search)}</span>
          {search.isSearching && (
            <button type="button" onClick={onStop}>
              Stop
            </button>
          )}
        </div>
      )}
    </search>
  );
}

type NumberKey = 'minStitches' | 'maxStitches' | 'minColours' | 'maxColours';

function describe({ looked, isSearching, hasMore }: Search) {
  const where = checked(looked.designs, 'design', looked);
  return [
    isSearching
      ? `Searching… Looked at ${where} so far.`
      : `Looked at ${where}.`,
    hasMore &&
      'There are too many to show them all. Ask for something more exact to see the rest.',
    unopened(looked),
  ]
    .filter(Boolean)
    .join(' ');
}
