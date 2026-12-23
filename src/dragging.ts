import { useState, type DragEvent } from 'react';
import type { Folder } from './api';
import { plural } from './format';

interface Dragged {
  paths: string[];
  /** The folder they are in, where dropping them would do nothing. */
  from: string;
}

// Pages can't read what is being dragged until it is dropped, so keep it here.
let dragged: Dragged | undefined;

export function startDragging(event: DragEvent, paths: string[], from: string) {
  dragged = { paths, from };
  event.dataTransfer.effectAllowed = 'move';
  // Some browsers won't start dragging without any data.
  event.dataTransfer.setData('text/plain', plural(paths.length, 'design'));

  const label = document.createElement('div');
  label.className = 'drag-label';
  label.textContent = `Move ${plural(paths.length, 'design')}`;
  document.body.append(label);
  event.dataTransfer.setDragImage(label, -12, -12);
  // The browser takes its picture of the label after this event.
  setTimeout(() => label.remove());
}

export function stopDragging() {
  dragged = undefined;
}

export type DropDesigns = (paths: string[], folder: Folder) => void;

/** Lets designs be dropped on a folder. Spread `handlers` onto its element. */
export function useDropTarget(folder: Folder, onDrop?: DropDesigns) {
  const [isOver, setOver] = useState(false);
  const canDrop = () =>
    onDrop !== undefined &&
    dragged !== undefined &&
    dragged.from !== folder.path;
  return {
    isOver,
    handlers: {
      onDragOver: (event: DragEvent) => {
        if (!canDrop()) return;
        event.preventDefault();
        event.dataTransfer.dropEffect = 'move';
        setOver(true);
      },
      onDragLeave: (event: DragEvent) => {
        // Moving onto something inside this element isn't leaving it.
        const next = event.relatedTarget;
        if (next instanceof Node && event.currentTarget.contains(next)) return;
        setOver(false);
      },
      onDrop: (event: DragEvent) => {
        event.preventDefault();
        setOver(false);
        if (canDrop()) onDrop!(dragged!.paths, folder);
        stopDragging();
      },
    },
  };
}
