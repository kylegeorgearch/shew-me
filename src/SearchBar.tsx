import { useContext } from 'react';
import type { SearchQuery } from './api';
import { checked, unopened } from './format';
import type { Units } from './settings';
import { SettingsContext } from './SettingsContext';
import type { Search } from './useSearch';

interface Hoop {
  /** In millimetres. */
  size: [number, number];
  /** What it's known as in inches, which isn't exact. */
  inches: string;
}

/** Common hoop sizes. */
const HOOPS: Hoop[] = [
  { size: [100, 100], inches: '4 × 4' },
  { size: [130, 180], inches: '5 × 7' },
  { size: [160, 260], inches: '6 × 10' },
  { size: [200, 200], inches: '8 × 8' },
  { size: [200, 300], inches: '8 × 12' },
  { size: [240, 240], inches: '9½ × 9½' },
  { size: [360, 200], inches: '14 × 8' },
];

function hoopName({ size, inches }: Hoop, units: Units) {
  if (units === 'in') return `${inches} in`;
  const sides = units === 'cm' ? size.map((side) => side / 10) : size;
  return `${sides.join(' × ')} ${units}`;
}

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
  const { units } = useContext(SettingsContext);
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
                ({ size }) => size.join('x') === event.target.value,
              );
              onChange({ ...query, hoop: chosen?.size });
            }}
          >
            <option value="">Any size</option>
            {HOOPS.map((hoop) => (
              <option key={hoop.size.join('x')} value={hoop.size.join('x')}>
                {hoopName(hoop, units)}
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
