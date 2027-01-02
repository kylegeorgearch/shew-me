import { useCallback, useEffect, useRef, useState } from 'react';
import { ActionBar } from './ActionBar';
import type { Folder, TransferKind } from './api';
import { Contents } from './Contents';
import { DetailsPane } from './DetailsPane';
import { Dialogs, type Question } from './Dialogs';
import type { DropItems } from './dragging';
import { FolderMenu, type Point } from './FolderMenu';
import { FolderTree, type OpenMenu } from './FolderTree';
import { parentPath, withoutExtension } from './format';
import { arrange, choose, isWithin, pathAfter } from './items';
import { PanelBar } from './PanelBar';
import { Problem } from './Problem';
import { ProgressBar } from './ProgressBar';
import { NOTHING_SELECTED, type Selection } from './selection';
import { SettingsContext } from './SettingsContext';
import { Toolbar } from './Toolbar';
import { FIRST_QUERY } from './useDuplicates';
import { useFileActions } from './useFileActions';
import { useHistory } from './useHistory';
import { usePlaces } from './usePlaces';
import { useShortcuts } from './useShortcuts';
import { useSettings } from './useSettings';
import { useThumbnailLimit } from './useThumbnailLimit';
import { useView, type Panel } from './useView';

export function App() {
  const history = useHistory();
  const { current, visit: visitFolder } = history;
  const [refreshes, setRefreshes] = useState(0);
  const refresh = useCallback(() => setRefreshes((count) => count + 1), []);
  const store = useSettings();
  const { settings } = store;
  useThumbnailLimit(settings);
  const view = useView(current, refreshes, settings);
  const {
    panel,
    setPanel,
    shown,
    problem,
    outcomes,
    trail,
    realTrail,
    archive,
  } = view;
  const [selection, setSelection] = useState<Selection>(NOTHING_SELECTED);
  const [question, setQuestion] = useState<Question>();
  /** Folders opened up in the tree. Nothing is drawn again when it changes. */
  const [expanded] = useState(() => new Set<string>());
  const [menu, setMenu] = useState<{ folder: Folder; at: Point }>();
  const openMenu: OpenMenu = useCallback(
    (folder, at) => setMenu({ folder, at }),
    [],
  );
  const files = useFileActions(
    (moved) => {
      const first = moved[0];
      setSelection({ paths: new Set(moved), focus: first, anchor: first });
      refresh();
    },
    (deleted) => {
      if (current !== undefined && isWithin(current, deleted)) {
        setPanel(undefined);
      }
      history.forget(deleted);
    },
    (moves) => {
      const froms = moves.map((move) => move.from);
      if (current !== undefined && isWithin(current, froms)) {
        setPanel(undefined);
      }
      history.follow(moves);
      const paths = [...expanded].map((path) => pathAfter(path, moves));
      expanded.clear();
      paths.forEach((path) => expanded.add(path));
    },
  );
  const { folders: places, isLooking } = usePlaces(
    current,
    problem !== undefined,
    refreshes,
    refresh,
  );

  const { leave, transfer } = files;

  const here = trail.at(-1);
  // These two stay the same functions, so the whole folder tree isn't drawn
  // every time.
  const visit = useCallback(
    (path: string) => {
      leave();
      setPanel(undefined);
      visitFolder(path);
    },
    [leave, setPanel, visitFolder],
  );
  const switchPanel = (next: Panel | undefined) => {
    leave();
    setPanel(next);
  };
  const latestTransfer = useRef(transfer);
  useEffect(() => {
    latestTransfer.current = transfer;
  }, [transfer]);
  const dropItems: DropItems = useCallback((dropped, target) => {
    void latestTransfer.current('move', dropped, target);
  }, []);

  // What is selected
  const isSelected = (item: { path: string }) => selection.paths.has(item.path);
  const designs = shown?.designs.filter(isSelected) ?? [];
  const folders = shown?.folders.filter(isSelected) ?? [];
  const zips = shown?.archives.filter(isSelected) ?? [];
  const others = shown?.others.filter(isSelected) ?? [];
  const chosen = choose(
    arrange(
      { folders, archives: zips, designs, others },
      outcomes,
      'name',
      false,
      settings.maxSize,
    ),
  );
  const isOne = selection.paths.size === 1;
  // Details are about one design, so not when a folder is selected as well.
  const design = isOne ? designs[0] : undefined;
  const folder = isOne ? folders[0] : undefined;
  const zip = isOne ? zips[0] : undefined;
  const other = isOne ? others[0] : undefined;

  /** Matching designs, with every one of them selected. */
  const wholeSets = view.sets?.filter((set) => set.every(isSelected)) ?? [];
  const firsts = wholeSets.map((set) => set[0]!.path);

  // What can be done with it
  const canChange = !archive && !files.isBusy;
  const canTransfer = chosen.paths.length > 0 && canChange;
  const canCreate =
    here !== undefined && !problem && canChange && !view.isFromMany;
  const canRename =
    (design ?? folder ?? zip ?? other) !== undefined && canChange;
  const canUnzip = (archive ?? zip) !== undefined && !files.isBusy;
  /** Even from inside a zip file, as it makes a new file. */
  const canConvert =
    designs.length > 0 && chosen.noun === 'design' && !files.isBusy;

  const rename = () => {
    if (!canRename) return;
    const file = design ?? zip ?? other;
    setQuestion(
      file
        ? {
            kind: 'rename',
            what: design ? 'design' : zip ? 'zip file' : 'file',
            path: file.path,
            name: withoutExtension(file.name),
          }
        : { kind: 'rename', what: 'folder', ...folder! },
    );
  };
  const askToDelete = () => {
    if (!canTransfer) return;
    setQuestion({
      kind: 'delete',
      chosen,
      folders: folders.map((item) => item.path),
      designs: designs.length,
      zips: zips.length,
      lastCopies: wholeSets.length,
    });
  };
  const askToDeleteFolder = ({ path }: Folder) =>
    setQuestion({
      kind: 'delete',
      chosen: { paths: [path], noun: 'folder' },
      folders: [path],
      designs: 0,
      zips: 0,
      lastCopies: 0,
    });
  const askToZip = () => {
    const sets = (view.sets ?? []).map((set) => ({
      kept: set.filter((item) => !isSelected(item)).map((item) => item.path),
      designs: set.filter(isSelected).map((item) => item.path),
    }));
    setQuestion({
      kind: 'zipSets',
      sets: sets.filter((set) => set.designs.length > 0),
      folder: here!,
    });
  };
  const pickUp = (kind: TransferKind) => {
    if (canTransfer) files.pickUp(kind, chosen, shown?.path);
  };
  const paste = () => {
    const { clipboard } = files;
    if (!clipboard || !canCreate) return;
    // Pasting something back where it was cut from changes nothing.
    if (clipboard.kind === 'move' && clipboard.from === here.path) return;
    void transfer(clipboard.kind, clipboard.chosen, here);
  };
  const undo = () => {
    if (files.canUndo) void files.undo();
  };
  const select = (paths: string[]) => setSelection({ paths: new Set(paths) });
  const selectAll = () => {
    const {
      folders: all = [],
      archives = [],
      designs: found = [],
      others: rest = [],
    } = shown ?? {};
    select([...all, ...archives, ...found, ...rest].map((item) => item.path));
  };
  const deselect = () => {
    files.putDown();
    setSelection(NOTHING_SELECTED);
  };

  const openSearch = () => {
    if (here && panel?.kind !== 'search') {
      switchPanel({ kind: 'search', query: { words: '' } });
    }
  };
  // Going back from a search is a return to the folder it started from.
  const goBack = () => {
    switchPanel(undefined);
    if (!panel) history.back();
  };
  const goForward = () => {
    switchPanel(undefined);
    history.forward();
  };

  useShortcuts({
    'Alt+ArrowLeft': goBack,
    'Alt+ArrowRight': goForward,
    F2: rename,
    F5: refresh,
    Escape: deselect,
    Delete: askToDelete,
    Backspace: askToDelete,
    'Ctrl+Backspace': askToDelete,
    'Ctrl+a': selectAll,
    'Ctrl+f': openSearch,
    'Ctrl+c': () => pickUp('copy'),
    'Ctrl+x': () => pickUp('move'),
    'Ctrl+v': paste,
    'Ctrl+z': undo,
  });
  useEffect(() => {
    // Dropping a file from elsewhere would replace the app with that file.
    const ignore = (event: DragEvent) => event.preventDefault();
    window.addEventListener('drop', ignore);
    return () => window.removeEventListener('drop', ignore);
  }, []);

  const { clipboard } = files;
  const cutPaths = new Set(
    clipboard?.kind === 'move' ? clipboard.chosen.paths : [],
  );
  return (
    <SettingsContext value={settings}>
      <div className="app">
        <Toolbar
          trail={trail}
          canGoBack={history.canGoBack || panel !== undefined}
          canGoForward={history.canGoForward}
          onBack={goBack}
          onForward={goForward}
          onRefresh={refresh}
          onSearch={openSearch}
          onFindDuplicates={() =>
            switchPanel({ kind: 'duplicates', query: FIRST_QUERY })
          }
          onCleanUp={() => {
            setSelection(NOTHING_SELECTED);
            switchPanel({ kind: 'cleanUp', look: 1 });
          }}
          onSettings={() => setQuestion({ kind: 'settings' })}
          onAbout={() => setQuestion({ kind: 'about' })}
          onOpen={visit}
        />
        <FolderTree
          places={places}
          isLooking={isLooking}
          trail={realTrail}
          refreshes={refreshes}
          onOpen={visit}
          onDropItems={dropItems}
          onMenu={openMenu}
          expanded={expanded}
        />
        {menu && !files.isBusy && (
          <FolderMenu
            // Starts again if it's opened somewhere else.
            key={menu.folder.path}
            {...menu}
            choices={[
              {
                name: 'Rename…',
                onChoose: () =>
                  setQuestion({
                    kind: 'rename',
                    what: 'folder',
                    ...menu.folder,
                  }),
              },
              {
                name: 'Delete…',
                onChoose: () => askToDeleteFolder(menu.folder),
              },
            ]}
            onClose={() => setMenu(undefined)}
          />
        )}
        <main className="contents">
          <ActionBar
            canTransfer={canTransfer}
            canUndo={files.canUndo}
            canCreate={canCreate}
            canRename={canRename}
            canUnzip={canUnzip}
            canConvert={canConvert}
            onCopyTo={() =>
              setQuestion({ kind: 'transfer', how: 'copy', chosen, firsts })
            }
            onMoveTo={() =>
              setQuestion({ kind: 'transfer', how: 'move', chosen, firsts })
            }
            onConvert={() =>
              setQuestion({
                kind: 'convert',
                chosen,
                designs,
                isInZip: archive !== undefined,
              })
            }
            onUnzip={() =>
              setQuestion({
                kind: 'unzip',
                zip: archive ?? zip!.path,
                chosen: archive ? chosen.paths : [],
              })
            }
            onDelete={askToDelete}
            onUndo={undo}
            onCreate={() => setQuestion({ kind: 'create', parent: here!.path })}
            onRename={rename}
          />
          {here && (
            <PanelBar
              folderName={here.name}
              view={view}
              isBusy={files.isBusy}
              onSelect={select}
              onClose={() => switchPanel(undefined)}
              onZip={canTransfer ? askToZip : undefined}
              onCleanUp={(kinds, keep) =>
                void files.cleanUp(kinds, keep, view.setKinds)
              }
            />
          )}
          {problem && current && (
            <Problem
              key={current}
              path={current}
              places={places}
              onOpen={visit}
            >
              {problem}
            </Problem>
          )}
          {!problem && !shown && (
            <p className="hint">
              Choose a folder on the left to see its designs.
            </p>
          )}
          {shown && panel?.kind !== 'cleanUp' && (
            <Contents
              shown={shown}
              isFixed={archive !== undefined}
              sets={view.sets}
              emptyText={view.emptyText}
              outcomes={outcomes}
              selection={selection}
              cutPaths={cutPaths}
              onSelectionChange={setSelection}
              onOpenFolder={visit}
              onOpenFile={(path) => void files.openFile(path)}
              onDropItems={dropItems}
            />
          )}
          <p className="notice" role="status">
            {files.notice}
          </p>
          {files.progress && (
            <ProgressBar
              progress={files.progress}
              isCancelling={files.isCancelling}
              onCancel={files.cancel}
            />
          )}
        </main>
        {design && (
          <DetailsPane
            design={design}
            outcome={outcomes.get(design.path) ?? design.outcome}
            onOpen={() => void files.openFile(design.path)}
            onShowInFolder={
              view.isFromMany ? () => visit(parentPath(design.path)) : undefined
            }
            onClose={() => setSelection(NOTHING_SELECTED)}
          />
        )}
        <Dialogs
          question={question}
          onClose={() => setQuestion(undefined)}
          files={files}
          store={store}
          places={places}
          trail={realTrail}
          outcomes={outcomes}
          onOpenFolder={visit}
        />
      </div>
    </SettingsContext>
  );
}
