import type { Zoom } from './useZoom';

/** Makes the pictures in the grid bigger or smaller. */
export function ZoomButtons({ zoom }: { zoom: Zoom }) {
  return (
    <div className="zoom" role="group" aria-label="Picture size">
      <ZoomButton
        name="Smaller pictures"
        keys="Ctrl and −"
        lines="M7.5 10.5h6"
        onClick={zoom.zoomOut}
      />
      <ZoomButton
        name="Bigger pictures"
        keys="Ctrl and +"
        lines="M7.5 10.5h6M10.5 7.5v6"
        onClick={zoom.zoomIn}
      />
    </div>
  );
}

interface ButtonProps {
  name: string;
  /** The keyboard shortcut. */
  keys: string;
  /** What's inside the magnifying glass. */
  lines: string;
  /** Missing if it can't go any further. */
  onClick: (() => void) | undefined;
}

function ZoomButton({ name, keys, lines, onClick }: ButtonProps) {
  return (
    <button
      type="button"
      aria-label={name}
      title={`${name} (${keys})`}
      disabled={!onClick}
      onClick={onClick}
    >
      <svg viewBox="0 0 24 24" width="20" height="20" aria-hidden="true">
        <path
          d={`M15.5 15.5 21 21M17.5 10.5a7 7 0 1 1-14 0 7 7 0 0 1 14 0Z${lines}`}
          fill="none"
          stroke="currentColor"
          strokeWidth="2"
          strokeLinecap="round"
        />
      </svg>
    </button>
  );
}
