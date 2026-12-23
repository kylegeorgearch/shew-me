import type { SearchQuery } from './api';
import { plural } from './format';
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
      className="search"
      onKeyDown={(event) => {
        if (event.key === 'Escape') onClose();
      }}
    >
      <div className="search-row">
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
      <div className="search-row">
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
      </div>
      {search && (
        <div className="search-row" aria-live="polite">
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
  const where = `${plural(looked.designs, 'design')} in ${plural(looked.folders, 'folder')}`;
  return [
    isSearching
      ? `Searching… Looked at ${where} so far.`
      : `Looked at ${where}.`,
    hasMore &&
      'There are too many to show them all. Ask for something more exact to see the rest.',
    looked.unopened > 0 &&
      `${plural(looked.unopened, 'folder')} couldn’t be opened.`,
  ]
    .filter(Boolean)
    .join(' ');
}
