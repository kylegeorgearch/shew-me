import { useRef, type KeyboardEvent, type PointerEvent } from 'react';

/** How far an arrow key moves it. */
const STEP = 20;

interface HandleProps {
  /** What it resizes. */
  label: string;
  width: number;
  smallest: number;
  largest: number;
  onResize: (width: number) => void;
  /** The user has finished, at least for now. */
  onDone: (width: number) => void;
  onReset: () => void;
}

/** The left edge of a pane on the right, which can be dragged. */
export function ResizeHandle(props: HandleProps) {
  const { width, smallest, largest, onResize, onDone } = props;
  /** Where a drag started, and how far it has got. */
  const drag = useRef<{ x: number; from: number; to?: number }>(undefined);
  const limit = (wanted: number) =>
    Math.round(Math.min(largest, Math.max(smallest, wanted)));

  const onPointerMove = (event: PointerEvent) => {
    if (!drag.current) return;
    const { x, from } = drag.current;
    const to = limit(from + x - event.clientX);
    drag.current = { x, from, to };
    onResize(to);
  };
  const finish = () => {
    const to = drag.current?.to;
    drag.current = undefined;
    if (to !== undefined) onDone(to);
  };
  const onKeyDown = (event: KeyboardEvent) => {
    if (event.altKey || event.ctrlKey || event.metaKey) return;
    const widths: Record<string, number> = {
      ArrowLeft: width + STEP,
      ArrowRight: width - STEP,
      Home: smallest,
      End: largest,
    };
    const wanted = widths[event.key];
    if (wanted === undefined) return;
    event.preventDefault();
    onDone(limit(wanted));
  };

  return (
    <div
      className="resize-handle"
      role="separator"
      aria-orientation="vertical"
      aria-label={props.label}
      aria-valuenow={width}
      aria-valuemin={smallest}
      aria-valuemax={largest}
      title="Drag to resize. Double-click for the usual size."
      tabIndex={0}
      onPointerDown={(event) => {
        if (event.button !== 0) return;
        // Carries on even when the pointer gets ahead of the edge.
        event.currentTarget.setPointerCapture(event.pointerId);
        drag.current = { x: event.clientX, from: width };
      }}
      onPointerMove={onPointerMove}
      onPointerUp={finish}
      onLostPointerCapture={finish}
      onDoubleClick={props.onReset}
      onKeyDown={onKeyDown}
    />
  );
}
