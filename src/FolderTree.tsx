import { memo, useEffect, useMemo, useRef, useState } from 'react';
import { api, type Folder } from './api';
import { useDropTarget, type DropItems } from './dragging';
import type { Point } from './FolderMenu';
import { isWithin } from './items';
import { useEmptyFolders } from './useEmptyFolders';

/** Shows what can be done with a folder. */
export type OpenMenu = (folder: Folder, at: Point) => void;

const NO_TRAIL: Folder[] = [];

const GROUP_SIZE = 100;

/** Only needs to be close, for the length of the scroll bar. */
const ROW_HEIGHT = 33;

interface TreeProps {
  places: Folder[];
  /** There may be more places, on slow drives. */
  isLooking?: boolean;
  /** The open folder and everything above it. */
  trail: Folder[];
  /** Highlights this folder instead of the open one. */
  chosen?: string;
  /** Changes when the folders should be read again. */
  refreshes: number;
  onOpen: (path: string, folder: Folder) => void;
  /** Without this, nothing can be dropped on the folders. */
  onDropItems?: DropItems;
  /** Without this, nothing can be done to the folders. */
  onMenu?: OpenMenu;
  /** Keeps track of which folders are opened up, so they can stay that way. */
  expanded?: Set<string>;
}

export function FolderTree(props: TreeProps) {
  const { places, trail, refreshes, onOpen, onDropItems } = props;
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
          const placeTrail = isClosest ? trail : NO_TRAIL;
          return (
            <Branch
              key={place.path}
              folder={place}
              places={places}
              isEmpty={empty.has(place.path)}
              trail={placeTrail}
              isPicker={isPicker}
              current={isPicker ? props.chosen : placeTrail.at(-1)?.path}
              refreshes={refreshes}
              onOpen={onOpen}
              onDropItems={onDropItems}
              onMenu={props.onMenu}
              expanded={props.expanded}
            />
          );
        })}
      </ul>
      {props.isLooking && (
        <p className="tree-note" role="status">
          Looking for drives…
        </p>
      )}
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
  onDropItems: DropItems | undefined;
  onMenu: OpenMenu | undefined;
  expanded: Set<string> | undefined;
  /** Where the tree starts. Nothing can be done to these. */
  places: Folder[];
}

/**
 * There can be thousands of these, so each is only drawn again when something
 * about it changes.
 */
const Branch = memo(function Branch(props: BranchProps) {
  const { folder, trail, isPicker, current, refreshes } = props;
  const { onOpen, onDropItems, onMenu, places, expanded } = props;
  const isCurrent = current === folder.path;
  const isAbove = trail.slice(0, -1).some((item) => item.path === folder.path);
  const [isExpanded, setExpanded] = useState(
    isAbove || (isPicker && isCurrent) || expanded?.has(folder.path) === true,
  );
  useEffect(() => {
    if (!expanded) return;
    if (isExpanded) {
      expanded.add(folder.path);
      return;
    }
    // Opening it again shows everything inside closed.
    for (const path of expanded) {
      if (isWithin(path, [folder.path])) expanded.delete(path);
    }
  }, [expanded, isExpanded, folder.path]);
  const [wasAbove, setWasAbove] = useState(isAbove);
  const [children, setChildren] = useState<Folder[]>();
  const [problem, setProblem] = useState<string>();
  const groups = useMemo(() => {
    const count = Math.ceil((children?.length ?? 0) / GROUP_SIZE);
    return Array.from({ length: count }, (_, i) =>
      children!.slice(i * GROUP_SIZE, (i + 1) * GROUP_SIZE),
    );
  }, [children]);
  // Once opened, what was found inside is the latest answer.
  const hasArrow =
    isExpanded && children ? children.length > 0 : !props.isEmpty;
  const { isOver, handlers } = useDropTarget(folder, onDropItems);
  // Not for drives, or folders the computer needs, such as Documents.
  const hasMenu =
    onMenu !== undefined &&
    !places.some((place) => isWithin(place.path, [folder.path]));

  // Just the start of the name. Showing all of a long one would leave the
  // folders above it out of sight.
  const nameStart = useRef<HTMLSpanElement>(null);
  const isStart = useRef(isPicker && isCurrent);
  useEffect(() => {
    if (!isCurrent) return;
    const block = isStart.current ? 'center' : 'nearest';
    isStart.current = false;
    nameStart.current!.scrollIntoView({ block, inline: 'nearest' });
  }, [isCurrent]);

  // Hold something over a closed folder to reach the ones inside.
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
        onContextMenu={(event) => {
          if (!hasMenu) return;
          event.preventDefault();
          // There's no pointer if it was opened with the keyboard.
          const isPointer = event.clientX > 0 || event.clientY > 0;
          const row = event.currentTarget.getBoundingClientRect();
          onMenu(
            folder,
            isPointer
              ? { x: event.clientX, y: event.clientY }
              : { x: Math.max(row.left, 0) + 30, y: row.bottom },
          );
        }}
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
          <span ref={nameStart} className="name-start" aria-hidden="true" />
        </button>
        {hasMenu && (
          <button
            type="button"
            className="more"
            aria-haspopup="menu"
            aria-label={`More for ${folder.name}`}
            title="Rename or delete"
            // The menu key works on every folder, so only stop at one of these.
            tabIndex={isCurrent ? 0 : -1}
            onClick={(event) => {
              const box = event.currentTarget.getBoundingClientRect();
              onMenu(folder, { x: box.left, y: box.bottom });
            }}
          >
            <span aria-hidden="true">⋯</span>
          </button>
        )}
      </div>
      {isExpanded && problem && <p className="tree-note">{problem}</p>}
      {isExpanded && !problem && children && children.length > 0 && (
        <ul>
          {groups.map((group, index) => (
            <Group
              // oxlint-disable-next-line react/no-array-index-key -- groups have no other identity
              key={index}
              folders={group}
              isFirst={index === 0}
              trail={trail}
              isPicker={isPicker}
              current={current}
              refreshes={refreshes}
              onOpen={onOpen}
              onDropItems={onDropItems}
              onMenu={onMenu}
              expanded={expanded}
              places={places}
            />
          ))}
        </ul>
      )}
    </li>
  );
});

type GroupProps = Omit<BranchProps, 'folder' | 'isEmpty'> & {
  folders: Folder[];
  /** Drawn straight away. */
  isFirst: boolean;
};

/**
 * Some of the folders inside a folder. There can be thousands, so they aren't
 * drawn, or looked inside, until they are nearly in view.
 */
function Group(props: GroupProps) {
  const { folders, isFirst, trail, current, ...rest } = props;
  // Once drawn, it stays, or folders opened inside it would close.
  const [isDrawn, setDrawn] = useState(isFirst);
  const hasOpenFolder = folders.some(
    ({ path }) =>
      path === current || trail.some((folder) => folder.path === path),
  );
  if (hasOpenFolder && !isDrawn) setDrawn(true);
  const empty = useEmptyFolders(isDrawn ? folders : undefined);

  const space = useRef<HTMLLIElement>(null);
  useEffect(() => {
    if (isDrawn) return undefined;
    const observer = new IntersectionObserver(
      (entries) => {
        if (entries.some((entry) => entry.isIntersecting)) setDrawn(true);
      },
      { root: space.current!.closest('.tree'), rootMargin: '1000px' },
    );
    observer.observe(space.current!);
    return () => observer.disconnect();
  }, [isDrawn]);

  if (!isDrawn) {
    const height = folders.length * ROW_HEIGHT;
    return <li ref={space} aria-hidden="true" style={{ height }} />;
  }
  return folders.map((folder) => (
    <Branch
      key={folder.path}
      {...rest}
      folder={folder}
      isEmpty={empty.has(folder.path)}
      trail={trail.some((item) => item.path === folder.path) ? trail : NO_TRAIL}
      // Only branches that could contain it need to know.
      current={current?.startsWith(folder.path) ? current : undefined}
    />
  ));
}
