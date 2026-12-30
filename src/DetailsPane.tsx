import { useContext, type ReactNode } from 'react';
import {
  api,
  type Colour,
  type DesignFile,
  type Outcome,
  type Summary,
} from './api';
import { findFault } from './broken';
import { fileName, fileSize, parentPath, plural } from './format';
import { Picture, sideFor } from './Picture';
import { ResizeHandle } from './ResizeHandle';
import { SettingsContext } from './SettingsContext';
import { SMALLEST, useDetailsWidth } from './useDetailsWidth';

interface DetailsProps {
  design: DesignFile;
  outcome: Outcome | null;
  onOpen: () => void;
  /** Without this, its folder is already open. */
  onShowInFolder?: (() => void) | undefined;
  onClose: () => void;
}

/** The right-hand pane, about the design that was clicked. */
export function DetailsPane(props: DetailsProps) {
  const { design, outcome, onOpen, onShowInFolder, onClose } = props;
  const { width, settled, largest, resize, settle, reset } = useDetailsWidth();
  return (
    <aside className="details" aria-label="Design details" style={{ width }}>
      <ResizeHandle
        label="Width of details"
        width={width}
        smallest={SMALLEST}
        largest={largest}
        onResize={resize}
        onDone={settle}
        onReset={reset}
      />
      <div className="details-body">
        <div className="details-top">
          <h2>{design.name}</h2>
          <button type="button" aria-label="Close details" onClick={onClose}>
            <span aria-hidden="true">✕</span>
          </button>
        </div>
        {outcome === null && <p>Reading…</p>}
        {outcome?.status === 'failed' && (
          <p>This design can’t be shown: {outcome.message}.</p>
        )}
        {outcome?.status === 'ready' && (
          <Design
            design={design}
            summary={outcome.summary}
            side={sideFor(settled)}
          />
        )}
        <button type="button" onClick={onOpen}>
          Open in its usual program
        </button>
        {onShowInFolder && (
          <button type="button" onClick={onShowInFolder}>
            Show in its folder
          </button>
        )}
        <h3>File</h3>
        <dl>
          {onShowInFolder && (
            <Fact name="Folder">{fileName(parentPath(design.path))}</Fact>
          )}
          <Fact name="File size">{fileSize(design.size)}</Fact>
          <Fact name="Changed">
            {new Date(design.modified).toLocaleDateString('en-GB', {
              dateStyle: 'long',
            })}
          </Fact>
        </dl>
      </div>
    </aside>
  );
}

interface DesignProps {
  design: DesignFile;
  summary: Summary;
  /** How big a picture to draw. */
  side: number;
}

function Design({ design, summary, side }: DesignProps) {
  const { maxSize } = useContext(SettingsContext);
  const fault = findFault({ status: 'ready', summary }, maxSize);
  return (
    <>
      {fault === 'tooBig' && (
        <p className="warning" role="note">
          This design is probably broken, as it’s far too big. If this is really
          its size, choose a bigger “Largest design size” in Settings.
        </p>
      )}
      {summary.truncated && (
        <p className="warning" role="note">
          Part of this design is missing from the file, so it may not sew
          properly.
        </p>
      )}
      {summary.stitches > 0 ? (
        <div className="large-picture">
          <Picture
            key={api.thumbnail(design)}
            design={design}
            side={side}
            alt={`Preview of ${design.name}`}
          />
        </div>
      ) : (
        <p>This design has no stitches.</p>
      )}
      <dl>
        {summary.name && <Fact name="Design name">{summary.name}</Fact>}
        <Fact name="Width">{millimetres(summary.width)}</Fact>
        <Fact name="Height">{millimetres(summary.height)}</Fact>
        <Fact name="Stitches">{summary.stitches.toLocaleString('en-GB')}</Fact>
        <Fact name="Thread changes">{summary.threadChanges}</Fact>
        <Fact name="Trims">{summary.trims}</Fact>
        <Fact name="Format">{summary.format}</Fact>
      </dl>
      <h3>{plural(summary.colours.length, 'colour')}</h3>
      {coloursNote(summary) && <p>{coloursNote(summary)}</p>}
      <ol className="threads">
        {summary.colours.map((colour, index) => (
          // Two threads can look the same, and the order never changes.
          // oxlint-disable-next-line react/no-array-index-key
          <li key={index}>
            <span
              className="swatch"
              aria-hidden="true"
              style={{ background: colour.hex }}
            />
            <span>{colour.name ?? colour.hex}</span>
            <span className="thread-code">{threadCode(colour)}</span>
          </li>
        ))}
      </ol>
    </>
  );
}

function Fact({ name, children }: { name: string; children: ReactNode }) {
  return (
    <div>
      <dt>{name}</dt>
      <dd>{children}</dd>
    </div>
  );
}

function millimetres(tenths: number) {
  return `${(tenths / 10).toFixed(1)} mm`;
}

/** Where the colours came from, if it wasn't the design itself. */
function coloursNote({ colours, coloursFrom, hasColours }: Summary) {
  if (colours.length === 0) return undefined;
  if (!coloursFrom) {
    return hasColours
      ? undefined
      : 'This file doesn’t say which colours to use, so the ones shown are only examples. Some of them may be meant to be the same.';
  }
  return hasColours
    ? `These colours come from “${coloursFrom}”.`
    : `These colours come from “${coloursFrom}”, but it doesn’t have enough for the whole design. The rest are only examples.`;
}

function threadCode({ brand, code }: Colour) {
  return [brand, code].filter(Boolean).join(' ');
}
