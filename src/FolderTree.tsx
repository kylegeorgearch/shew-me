import { useEffect, useRef, useState } from 'react';
import { api, type Folder } from './api';
import { useDropTarget, type DropDesigns } from './dragging';
import { useEmptyFolders } from './useEmptyFolders';

interface TreeProps {
  places: Folder[];
  /** The open folder and everything above it. */
  trail: Folder[];
  /** Highlights this folder instead of the open one. */
  chosen?: string;
  /** Changes when the folders should be read again. */
  refreshes: number;
  onOpen: (path: string, folder: Folder) => void;
  /** Without this, designs can't be dropped on the folders. */
  onDropDesigns?: DropDesigns;
}

export function FolderTree(props: TreeProps) {
  const { places, trail, refreshes, onOpen, onDropDesigns } = props;
  // A folder can be under several places, such as Documents and Home. Only
  // show it under the closest one.
  const position = (place: Folder) =>
    trail.findIndex((folder) => folder.path === place.path);
  const closest = Math.max(...places.map(position));
  const isPicker = 'chosen' in props;
  const empty = useEmptyFolders(places);

  return (
    <nav className="tree" aria-label={isPicker ? 'Choose a folder' : 'Folders'}>
      <ul>
        {places.map((place) => {
          const isClosest = closest >= 0 && position(place) === closest;
          const placeTrail = isClosest ? trail : [];
          return (
            <Branch
              key={place.path}
              folder={place}
              isEmpty={empty.has(place.path)}
              trail={placeTrail}
              isPicker={isPicker}
              current={isPicker ? props.chosen : placeTrail.at(-1)?.path}
              refreshes={refreshes}
              onOpen={onOpen}
              onDropDesigns={onDropDesigns}
            />
          );
        })}
      </ul>
    </nav>
  );
}

interface BranchProps {
  folder: Folder;
  /** Known to have no folders inside. */
  isEmpty: boolean;
  trail: Folder[];
  /** Shows the highlighted folder, and what's inside it, from the start. */
  isPicker: boolean;
  /** The folder to highlight. */
  current: string | undefined;
  refreshes: number;
  onOpen: (path: string, folder: Folder) => void;
  onDropDesigns: DropDesigns | undefined;
}

function Branch(props: BranchProps) {
  const { folder, trail, isPicker, current, refreshes } = props;
  const { onOpen, onDropDesigns } = props;
  const isCurrent = current === folder.path;
  const isAbove = trail.slice(0, -1).some((item) => item.path === folder.path);
  const [isExpanded, setExpanded] = useState(
    isAbove || (isPicker && isCurrent),
  );
  const [wasAbove, setWasAbove] = useState(isAbove);
  const [children, setChildren] = useState<Folder[]>();
  const [problem, setProblem] = useState<string>();
  const empty = useEmptyFolders(children);
  // Once opened, what was found inside is the latest answer.
  const hasArrow =
    isExpanded && children ? children.length > 0 : !props.isEmpty;
  const { isOver, handlers } = useDropTarget(folder, onDropDesigns);

  const row = useRef<HTMLDivElement>(null);
  const isStart = useRef(isPicker && isCurrent);
  useEffect(() => {
    if (isStart.current) row.current!.scrollIntoView({ block: 'center' });
  }, []);

  // Hold designs over a closed folder to reach the ones inside.
  useEffect(() => {
    if (!isOver) return undefined;
    const timer = setTimeout(() => setExpanded(true), 800);
    return () => clearTimeout(timer);
  }, [isOver]);

  // Reveal the open folder, however it was opened.
  if (isAbove !== wasAbove) {
    setWasAbove(isAbove);
    if (isAbove) setExpanded(true);
  }

  useEffect(() => {
    if (!isExpanded) return undefined;
    let isStale = false;
    api.subfolders(folder.path).then(
      (folders) => {
        if (isStale) return;
        setChildren(folders);
        setProblem(undefined);
      },
      (error) => {
        if (!isStale) setProblem(String(error));
      },
    );
    return () => {
      isStale = true;
    };
    // oxlint-disable-next-line react/exhaustive-effect-dependencies -- refreshing reads again
  }, [isExpanded, folder.path, refreshes]);

  return (
    <li>
      <div
        {...handlers}
        ref={row}
        className={['branch', isCurrent && 'current', isOver && 'drop-here']
          .filter(Boolean)
          .join(' ')}
      >
        {hasArrow || problem ? (
          <button
            type="button"
            className="chevron"
            aria-expanded={isExpanded}
            aria-label={`${isExpanded ? 'Collapse' : 'Expand'} ${folder.name}`}
            onClick={() => setExpanded(!isExpanded)}
          />
        ) : (
          <span className="no-chevron" />
        )}
        <button
          type="button"
          className="folder-name"
          aria-current={isCurrent ? 'page' : undefined}
          title={folder.path}
          onClick={() => onOpen(folder.path, folder)}
        >
          {folder.name}
        </button>
      </div>
      {isExpanded && problem && <p className="tree-note">{problem}</p>}
      {isExpanded && !problem && children && children.length > 0 && (
        <ul>
          {children.map((child) => (
            <Branch
              key={child.path}
              folder={child}
              isEmpty={empty.has(child.path)}
              trail={trail}
              isPicker={isPicker}
              current={current}
              refreshes={refreshes}
              onOpen={onOpen}
              onDropDesigns={onDropDesigns}
            />
          ))}
        </ul>
      )}
    </li>
  );
}
