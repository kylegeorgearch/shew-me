import { memo, useContext } from 'react';
import { api, type Colour } from './api';
import {
  designSize,
  fileKind,
  fileName,
  fileSize,
  parentPath,
  plural,
} from './format';
import type { Item } from './items';
import { Picture } from './Picture';
import { SettingsContext } from './SettingsContext';

const MAX_SWATCHES = 7;

interface TileProps {
  item: Item;
  /** How big a picture to draw, if the thumbnail isn't enough. */
  side?: number | undefined;
}

export const Tile = memo(function Tile({ item, side }: TileProps) {
  const { units } = useContext(SettingsContext);
  if (item.kind === 'folder') {
    return (
      <>
        <div
          className={`picture folder-picture ${item.isArchive ? 'zip' : ''}`}
          aria-hidden="true"
        />
        <div className="tile-name">{item.folder.name}</div>
        <div className="tile-detail">
          {item.isArchive ? 'Zip file' : 'Folder'}
        </div>
      </>
    );
  }

  if (item.kind === 'file') {
    const { name, size } = item.file;
    return (
      <>
        <div className="picture other-file" aria-hidden="true" />
        <div className="tile-name">{name}</div>
        <div className="tile-detail">{fileKind(name)}</div>
        <div className="tile-detail">{fileSize(size)}</div>
      </>
    );
  }

  const { design, outcome, fault } = item;
  if (outcome === null) {
    return (
      <>
        <div className="picture reading" />
        <div className="tile-name">{design.name}</div>
        <div className="tile-detail">Reading…</div>
      </>
    );
  }
  if (outcome.status === 'failed' || fault === 'tooBig') {
    return (
      <>
        <div className="picture unreadable" aria-hidden="true">
          ?
        </div>
        <div className="tile-name">{design.name}</div>
        <div className="tile-detail">Broken</div>
        <div className="tile-detail">
          {outcome.status === 'failed' ? 'Can’t be read' : 'Far too big'}
        </div>
      </>
    );
  }

  const { summary } = outcome;
  return (
    <>
      <div className="picture">
        {item.set !== undefined && (
          <span className="set-label">
            Set {item.set.toLocaleString('en-GB')}
          </span>
        )}
        {summary.stitches > 0 && (
          <Picture
            key={api.thumbnail(design)}
            design={design}
            side={side}
            alt=""
          />
        )}
      </div>
      <div className="tile-name">{design.name}</div>
      <div className="tile-detail">
        {/* Matching designs have the same stitches, so where they are matters more. */}
        {item.set === undefined
          ? plural(summary.stitches, 'stitch', 'stitches')
          : `In ${fileName(parentPath(design.path)) || 'the top folder'}`}
      </div>
      <div className="tile-detail">
        {fault === 'cutShort'
          ? 'Broken: part is missing'
          : designSize(summary, units)}
      </div>
      <div className="tile-detail tile-colours">
        {plural(summary.colours.length, 'colour')}
        <Swatches colours={summary.colours} />
      </div>
    </>
  );
});

function Swatches({ colours }: { colours: Colour[] }) {
  return (
    <span className="swatches" aria-hidden="true">
      {colours.slice(0, MAX_SWATCHES).map((colour, index) => (
        <span
          // Two threads can look the same, and the order never changes.
          // oxlint-disable-next-line react/no-array-index-key
          key={index}
          className="swatch"
          style={{ background: colour.hex }}
        />
      ))}
      {colours.length > MAX_SWATCHES && '…'}
    </span>
  );
}
