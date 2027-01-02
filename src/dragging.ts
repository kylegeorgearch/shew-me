import { useState, type DragEvent } from 'react';
import type { Folder } from './api';
import { plural } from './format';
import { isWithin, type Chosen } from './items';

interface Dragged {
  chosen: Chosen;
  /**
   * The folder they are in, where dropping them would do nothing. Missing if
   * they came from many folders.
   */
  from: string | undefined;
}

// Pages can't read what is being dragged until it is dropped, so keep it here.
let dragged: Dragged | undefined;

export function startDragging(
  event: DragEvent,
  chosen: Chosen,
  from: string | undefined,
) {
  dragged = { chosen, from };
  const count = plural(chosen.paths.length, chosen.noun);
  event.dataTransfer.effectAllowed = 'move';
  // Some browsers won't start dragging without any data.
  event.dataTransfer.setData('text/plain', count);

  const label = document.createElement('div');
  label.className = 'drag-label';
  label.textContent = `Move ${count}`;
  document.body.append(label);
  event.dataTransfer.setDragImage(label, -12, -12);
  // The browser takes its picture of the label after this event.
  setTimeout(() => label.remove());
}

export function stopDragging() {
  dragged = undefined;
}

export type DropItems = (chosen: Chosen, folder: Folder) => void;

/** Lets designs and folders be dropped on a folder. Spread `handlers` onto its element. */
export function useDropTarget(folder: Folder, onDrop?: DropItems) {
  const [isOver, setOver] = useState(false);
  const canDrop = () =>
    onDrop !== undefined &&
    dragged !== undefined &&
    dragged.from !== folder.path &&
    !isWithin(folder.path, dragged.chosen.paths);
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
        if (canDrop()) onDrop!(dragged!.chosen, folder);
        stopDragging();
      },
    },
  };
}
