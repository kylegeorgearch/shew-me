import { useEffect, useRef } from 'react';
import type { Folder } from './api';

/** Where to open a menu, in pixels from the top left of the window. */
export interface Point {
  x: number;
  y: number;
}

interface MenuProps {
  folder: Folder;
  at: Point;
  /** Each choice, and what it does. */
  choices: { name: string; onChoose: () => void }[];
  onClose: () => void;
}

/** Roughly how big it is, to keep it inside the window. */
const SIZE = { width: 180, height: 90 };

/** What can be done with a folder in the folder tree. */
export function FolderMenu({ folder, at, choices, onClose }: MenuProps) {
  const menu = useRef<HTMLDivElement>(null);
  const close = useRef(onClose);
  useEffect(() => {
    close.current = onClose;
  }, [onClose]);

  useEffect(() => {
    const before = document.activeElement;
    menu.current!.querySelector('button')!.focus();
    const leave = (event: Event) => {
      const isInside =
        event.target instanceof Node && menu.current?.contains(event.target);
      if (!isInside) close.current();
    };
    const events = ['pointerdown', 'scroll', 'resize', 'blur'];
    events.forEach((name) => window.addEventListener(name, leave, true));
    return () => {
      events.forEach((name) => window.removeEventListener(name, leave, true));
      // Carry on from the same place with the keyboard.
      if (before instanceof HTMLElement) before.focus({ preventScroll: true });
    };
  }, []);

  return (
    <div
      ref={menu}
      className="menu"
      role="menu"
      tabIndex={-1}
      aria-label={folder.name}
      style={{
        left: Math.max(0, Math.min(at.x, window.innerWidth - SIZE.width)),
        top: Math.max(0, Math.min(at.y, window.innerHeight - SIZE.height)),
      }}
      onContextMenu={(event) => event.preventDefault()}
      onKeyDown={(event) => {
        // Otherwise, Delete would be about whatever is selected.
        event.stopPropagation();
        if (event.key === 'Escape' || event.key === 'Tab') {
          event.preventDefault();
          onClose();
        }
        const step = { ArrowDown: 1, ArrowUp: -1 }[event.key];
        if (step === undefined) return;
        event.preventDefault();
        const items = [...menu.current!.querySelectorAll('button')];
        const index = items.indexOf(document.activeElement as never);
        items.at((index + step) % items.length)!.focus();
      }}
    >
      {choices.map(({ name, onChoose }) => (
        <button
          key={name}
          type="button"
          role="menuitem"
          onClick={() => {
            onClose();
            onChoose();
          }}
        >
          {name}
        </button>
      ))}
    </div>
  );
}
