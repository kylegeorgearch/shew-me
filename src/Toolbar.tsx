import { useLayoutEffect, useRef } from 'react';
import type { Folder } from './api';

interface ToolbarProps {
  trail: Folder[];
  canGoBack: boolean;
  canGoForward: boolean;
  onBack: () => void;
  onForward: () => void;
  onRefresh: () => void;
  onSearch: () => void;
  onFindDuplicates: () => void;
  onCleanUp: () => void;
  onOpen: (path: string) => void;
  onSettings: () => void;
  onAbout: () => void;
}

export function Toolbar(props: ToolbarProps) {
  const { trail, onOpen } = props;
  const parent = trail.at(-2);
  const trailBox = useRef<HTMLElement>(null);

  // When the trail is too long to fit, the open folder matters most.
  useLayoutEffect(() => {
    const box = trailBox.current!;
    if (trail.length > 0) box.scrollLeft = box.scrollWidth;
  }, [trail]);

  return (
    <header className="toolbar">
      <button type="button" disabled={!props.canGoBack} onClick={props.onBack}>
        <span aria-hidden="true">←</span> Back
      </button>
      <button
        type="button"
        disabled={!props.canGoForward}
        onClick={props.onForward}
      >
        Forward <span aria-hidden="true">→</span>
      </button>
      <button
        type="button"
        disabled={!parent}
        onClick={() => parent && onOpen(parent.path)}
      >
        <span aria-hidden="true">↑</span> Up
      </button>
      <nav ref={trailBox} className="trail" aria-label="Current folder">
        <ol>
          {trail.map((folder) => (
            <li key={folder.path}>
              <button type="button" onClick={() => onOpen(folder.path)}>
                {folder.name}
              </button>
            </li>
          ))}
        </ol>
      </nav>
      <button
        type="button"
        disabled={trail.length === 0}
        onClick={props.onRefresh}
      >
        Refresh
      </button>
      <button
        type="button"
        disabled={trail.length === 0}
        onClick={props.onSearch}
      >
        Search
      </button>
      <button
        type="button"
        disabled={trail.length === 0}
        onClick={props.onFindDuplicates}
      >
        Find duplicates
      </button>
      <button
        type="button"
        disabled={trail.length === 0}
        onClick={props.onCleanUp}
      >
        Clean up
      </button>
      <button type="button" onClick={props.onSettings}>
        Settings
      </button>
      <button
        type="button"
        className="about"
        aria-label="About Shew Me"
        title="About Shew Me"
        onClick={props.onAbout}
      >
        <span aria-hidden="true">?</span>
      </button>
    </header>
  );
}
