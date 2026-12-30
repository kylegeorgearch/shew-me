import { plural } from './format';
import { setFrom, stitchesApart, type Item } from './items';

/** The space for it, to the left of the designs. */
export const SET_HEAD_WIDTH = 124;

interface SetHeadProps {
  items: Item[];
  /** Where the first design in the set is. */
  index: number;
  top: number;
  selected: ReadonlySet<string>;
  onSelect: (paths: string[], isWanted: boolean) => void;
}

/** Names a set of matching designs, and selects them all. */
export function SetHead(props: SetHeadProps) {
  const { items, index, top, selected, onSelect } = props;
  const item = items[index];
  const set = item?.kind === 'design' ? (item.set ?? 0) : 0;
  const designs = setFrom(items, index);
  const paths = designs.map((design) => design.path);
  const apart = stitchesApart(designs);
  const count = paths.filter((path) => selected.has(path)).length;
  const isWhole = count === paths.length;
  return (
    <>
      {index > 0 && (
        <div className="set-line" role="presentation" style={{ top }} />
      )}
      <label className="set-head" style={{ top, width: SET_HEAD_WIDTH }}>
        <input
          type="checkbox"
          checked={isWhole}
          ref={(box) => {
            if (box) box.indeterminate = count > 0 && !isWhole;
          }}
          onChange={(event) => onSelect(paths, event.target.checked)}
        />
        <span>
          Set {set.toLocaleString('en-GB')}{' '}
          <small>{plural(paths.length, 'design')}</small>
          {apart > 0 && (
            <small>{plural(apart, 'stitch', 'stitches')} apart</small>
          )}
        </span>
      </label>
    </>
  );
}
