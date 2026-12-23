import { useEffect, useState } from 'react';
import { api, type Folder } from './api';
import { useDropTarget, type DropDesigns } from './dragging';

interface TreeProps {
  places: Folder[];
  /** The open folder and everything above it. */
  trail: Folder[];
  /** Changes when the folders should be read again. */
  refreshes: number;
  onOpen: (path: string) => void;
  onDropDesigns: DropDesigns;
}

export function FolderTree(props: TreeProps) {
  const { places, trail, refreshes, onOpen, onDropDesigns } = props;
  // A folder can be under several places, such as Documents and Home. Only
  // show it under the closest one.
  const position = (place: Folder) =>
    trail.findIndex((folder) => folder.path === place.path);
  const closest = Math.max(...places.map(position));

  return (
    <nav className="tree" aria-label="Folders">
      <ul>
        {places.map((place) => (
          <Branch
            key={place.path}
            folder={place}
            trail={closest >= 0 && position(place) === closest ? trail : []}
            refreshes={refreshes}
            onOpen={onOpen}
            onDropDesigns={onDropDesigns}
          />
        ))}
      </ul>
    </nav>
  );
}

interface BranchProps {
  folder: Folder;
  trail: Folder[];
  refreshes: number;
  onOpen: (path: string) => void;
  onDropDesigns: DropDesigns;
}

function Branch(props: BranchProps) {
  const { folder, trail, refreshes, onOpen, onDropDesigns } = props;
  const isCurrent = trail.at(-1)?.path === folder.path;
  const isAbove = !isCurrent && trail.some((item) => item.path === folder.path);
  const [isExpanded, setExpanded] = useState(isAbove);
  const [wasAbove, setWasAbove] = useState(isAbove);
  const [children, setChildren] = useState<Folder[]>();
  const [problem, setProblem] = useState<string>();
  const { isOver, handlers } = useDropTarget(folder, onDropDesigns);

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
        className={['branch', isCurrent && 'current', isOver && 'drop-here']
          .filter(Boolean)
          .join(' ')}
      >
        <button
          type="button"
          className="chevron"
          aria-expanded={isExpanded}
          aria-label={`${isExpanded ? 'Collapse' : 'Expand'} ${folder.name}`}
          onClick={() => setExpanded(!isExpanded)}
        />
        <button
          type="button"
          className="folder-name"
          aria-current={isCurrent ? 'page' : undefined}
          title={folder.path}
          onClick={() => onOpen(folder.path)}
        >
          {folder.name}
        </button>
      </div>
      {isExpanded && problem && <p className="tree-note">{problem}</p>}
      {isExpanded && !problem && children?.length === 0 && (
        <p className="tree-note">No folders inside</p>
      )}
      {isExpanded && !problem && children && children.length > 0 && (
        <ul>
          {children.map((child) => (
            <Branch
              key={child.path}
              folder={child}
              trail={trail}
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
