import { useCallback, useEffect, useMemo, useRef, useState } from 'react';
import { ActionBar } from './ActionBar';
import {
  api,
  type ExtractRequest,
  type Outcome,
  type SearchQuery,
  type TransferKind,
} from './api';
import { CleanUp } from './CleanUp';
import { useClutter } from './useClutter';
import { ClashDialog } from './ClashDialog';
import { CloseDialog } from './CloseDialog';
import { Contents } from './Contents';
import { ConvertNote } from './ConvertNote';
import { DeleteDialog } from './DeleteDialog';
import { DetailsPane } from './DetailsPane';
import type { DropItems } from './dragging';
import { DuplicatesBar } from './DuplicatesBar';
import { FolderPicker } from './FolderPicker';
import { FolderTree } from './FolderTree';
import { arrange, choose, type Chosen } from './items';
import { withoutExtension, fileName, parentPath } from './format';
import { NameDialog } from './NameDialog';
import { NOTHING_SELECTED, type Selection } from './selection';
import { Problem } from './Problem';
import { SearchBar } from './SearchBar';
import { UnzipDialog } from './UnzipDialog';
import { Toolbar } from './Toolbar';
import { ProgressBar } from './ProgressBar';
import { useDuplicates, type DuplicatesQuery } from './useDuplicates';
import { useFileActions } from './useFileActions';
import { useFolder } from './useFolder';
import { useHistory } from './useHistory';
import { usePlaces } from './usePlaces';
import { isBlank, useSearch } from './useSearch';

/** What the user is choosing a name for. */
interface Naming {
  kind: 'new' | 'folder' | 'design' | 'zip';
  /** The item to rename, or where to put the new folder. */
  path: string;
  name: string;
}

/** What the user is choosing a folder for. */
interface Picking {
  kind: TransferKind;
  chosen: Chosen;
}

/** What the user is being asked about deleting. */
interface Deleting {
  chosen: Chosen;
  hasFolders: boolean;
}

/** Something shown above the designs, which can change which ones are shown. */
type Panel =
  | { kind: 'search'; query: SearchQuery }
  | { kind: 'duplicates'; query: DuplicatesQuery }
  /** `look` goes up each time it looks again. */
  | { kind: 'cleanUp'; look: number };

const NO_OUTCOMES: ReadonlyMap<string, Outcome> = new Map();

const titles = {
  new: 'New folder',
  folder: 'Rename folder',
  design: 'Rename design',
  zip: 'Rename zip file',
};

export function App() {
  const history = useHistory();
  const { current, back, forward } = history;
  const [refreshes, setRefreshes] = useState(0);
  const refresh = useCallback(() => setRefreshes((count) => count + 1), []);
  /** Missing when only looking at a folder. */
  const [panel, setPanel] = useState<Panel>();
  const query = panel?.kind === 'search' ? panel.query : undefined;
  const asked = query && !isBlank(query) ? query : undefined;
  const matching = panel?.kind === 'duplicates' ? panel.query : undefined;
  const cleaning = panel?.kind === 'cleanUp' ? panel : undefined;
  /** What's on screen comes from many folders, not just the open one. */
  const isFromMany = (asked ?? matching ?? cleaning) !== undefined;
  const opened = useFolder(current, refreshes, isFromMany);
  const search = useSearch(current, asked, refreshes);
  const duplicates = useDuplicates(current, matching, refreshes);
  const { clutter, setKinds } = useClutter(current, cleaning);
  let { problem } = opened;
  if (asked) ({ problem } = search);
  if (matching) ({ problem } = duplicates);
  if (cleaning) ({ problem } = clutter);
  const outcomes = isFromMany ? NO_OUTCOMES : opened.outcomes;
  const folder = useMemo(() => {
    if (!opened.folder || !(asked ?? matching ?? cleaning))
      return opened.folder;
    return {
      ...opened.folder,
      // Not a real one, so nothing is mistaken for being in it.
      path: `found ${JSON.stringify(asked ?? matching ?? cleaning)}`,
      folders: [],
      archives: [],
      // Nothing can be selected while cleaning up, so nothing can be deleted
      // without being seen.
      designs: asked ? search.designs : matching ? duplicates.sets.flat() : [],
    };
  }, [
    asked,
    matching,
    cleaning,
    opened.folder,
    search.designs,
    duplicates.sets,
  ]);
  let emptyText = `There are no designs in this ${opened.folder?.archive ? 'zip file' : 'folder'}.`;
  if (asked) emptyText = search.isSearching ? '' : 'No designs found.';
  if (matching) {
    emptyText = duplicates.status === 'done' ? 'No duplicates found.' : '';
  }
  const [selection, setSelection] = useState<Selection>(NOTHING_SELECTED);
  const visitFolder = history.visit;
  // Stays the same function, so the whole folder tree isn't drawn every time.
  const visit = useCallback(
    (path: string) => {
      setPanel(undefined);
      visitFolder(path);
    },
    [visitFolder],
  );
  const files = useFileActions((moved) => {
    setSelection({ paths: new Set(moved), focus: moved[0], anchor: moved[0] });
    refresh();
  });

  const places = usePlaces(current, problem !== undefined, refreshes, refresh);

  const trail = folder?.trail ?? [];
  const here = trail.at(-1);
  /** Without any zip file, as the folder tree doesn't have those. */
  const realTrail = useMemo(() => {
    const all = opened.folder?.trail ?? [];
    const zip = opened.folder?.archive;
    const end = all.findIndex((item) => item.path === zip);
    return end < 0 ? all : all.slice(0, end);
  }, [opened.folder]);
  const designs = problem || !folder ? [] : folder.designs;
  const folders = problem || !folder ? [] : folder.folders;
  const zips = problem || !folder ? [] : folder.archives;
  /** Nothing in a zip file can change, only be unzipped. */
  const archive = (!problem && opened.folder?.archive) || undefined;
  const isSelected = (item: { path: string }) => selection.paths.has(item.path);
  const chosenDesigns = designs.filter(isSelected);
  const chosenFolders = folders.filter(isSelected);
  const chosenZips = zips.filter(isSelected);
  // Details are about one design, so not when a folder is selected as well.
  const design = selection.paths.size === 1 ? chosenDesigns[0] : undefined;

  const [naming, setNaming] = useState<Naming>();
  const isOne = selection.paths.size === 1;
  const chosenFolder = isOne ? chosenFolders[0] : undefined;
  const chosenZip = isOne ? chosenZips[0] : undefined;
  const canChange = !archive && !files.isBusy;
  const canRename =
    (design ?? chosenFolder ?? chosenZip) !== undefined && canChange;
  const rename = () => {
    if (!canRename) return;
    const file = design ?? chosenZip;
    if (file) {
      const name = withoutExtension(file.name);
      const kind = design ? 'design' : 'zip';
      setNaming({ kind, path: file.path, name });
    } else setNaming({ kind: 'folder', ...chosenFolder! });
  };

  const [picking, setPicking] = useState<Picking>();
  const chosen = choose(
    arrange(chosenFolders, chosenZips, chosenDesigns, outcomes, 'name', false),
  );
  const canTransfer = chosen.paths.length > 0 && canChange;
  const [unzipping, setUnzipping] =
    useState<Pick<ExtractRequest, 'zip' | 'chosen'>>();
  const [isConverting, setConverting] = useState(false);
  /** Even from inside a zip file, as it makes a new file. */
  const canConvert =
    chosen.noun === 'design' && chosen.paths.length > 0 && !files.isBusy;
  const [deleting, setDeleting] = useState<Deleting>();
  const askToDelete = () => {
    if (!canTransfer) return;
    setDeleting({ chosen, hasFolders: chosenFolders.length > 0 });
  };
  const pickUp = (kind: TransferKind) => {
    if (canTransfer) files.pickUp(kind, chosen, folder!.path);
  };
  const paste = () => {
    const { clipboard } = files;
    if (!clipboard || !here || problem || !canChange || isFromMany) return;
    // Pasting something back where it was cut from changes nothing.
    if (clipboard.kind === 'move' && clipboard.from === here.path) return;
    void files.transfer(clipboard.kind, clipboard.chosen, here);
  };
  // Stays the same too.
  const { transfer } = files;
  const latestTransfer = useRef(transfer);
  useEffect(() => {
    latestTransfer.current = transfer;
  }, [transfer]);
  const dropItems: DropItems = useCallback((dropped, target) => {
    void latestTransfer.current('move', dropped, target);
  }, []);
  const undo = () => {
    if (files.canUndo) void files.undo();
  };
  const selectAll = () => {
    setSelection({
      paths: new Set(
        [...folders, ...zips, ...designs].map((item) => item.path),
      ),
    });
  };
  const deselect = () => {
    files.putDown();
    setSelection(NOTHING_SELECTED);
  };

  const [isClosing, setClosing] = useState(false);
  useEffect(() => api.onCloseBlocked(() => setClosing(true)), []);
  // It may have finished by itself.
  if (isClosing && !files.isBusy) setClosing(false);

  const openSearch = () => {
    if (here && !query) setPanel({ kind: 'search', query: { words: '' } });
  };
  // Going back from a search is a return to the folder it started from.
  const goBack = () => (panel ? setPanel(undefined) : back());
  const goForward = () => {
    setPanel(undefined);
    forward();
  };

  useEffect(() => {
    const shortcuts: Record<string, () => void> = {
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
    };
    const onKeyDown = (event: KeyboardEvent) => {
      // Leave typing alone, and questions that need an answer first.
      const target = event.target as Element;
      if (target.closest?.('input, select, dialog')) return;
      const key = event.key.length === 1 ? event.key.toLowerCase() : event.key;
      const name = [
        event.ctrlKey || event.metaKey ? 'Ctrl+' : '',
        event.altKey ? 'Alt+' : '',
        key,
      ].join('');
      const action = shortcuts[name];
      if (!action) return;
      event.preventDefault();
      action();
    };
    // Dropping a file from elsewhere would replace the app with that file.
    const ignore = (event: DragEvent) => event.preventDefault();
    window.addEventListener('keydown', onKeyDown);
    window.addEventListener('drop', ignore);
    return () => {
      window.removeEventListener('keydown', onKeyDown);
      window.removeEventListener('drop', ignore);
    };
  });

  const { clash, clipboard } = files;
  const cutPaths = new Set(
    clipboard?.kind === 'move' ? clipboard.chosen.paths : [],
  );
  return (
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
          setPanel({ kind: 'duplicates', query: { sameness: 'colours' } })
        }
        onCleanUp={() => {
          setSelection(NOTHING_SELECTED);
          setPanel({ kind: 'cleanUp', look: 1 });
        }}
        onOpen={visit}
      />
      <FolderTree
        places={places}
        trail={realTrail}
        refreshes={refreshes}
        onOpen={visit}
        onDropItems={dropItems}
      />
      <main className="contents">
        <ActionBar
          canTransfer={canTransfer}
          canUndo={files.canUndo}
          canCreate={here !== undefined && !problem && canChange && !isFromMany}
          canRename={canRename}
          onCopyTo={() => setPicking({ kind: 'copy', chosen })}
          onMoveTo={() => setPicking({ kind: 'move', chosen })}
          canUnzip={(archive ?? chosenZip) !== undefined && !files.isBusy}
          canConvert={canConvert}
          onConvert={() => setConverting(true)}
          onUnzip={() =>
            setUnzipping({
              zip: archive ?? chosenZip!.path,
              chosen: archive ? chosen.paths : [],
            })
          }
          onDelete={askToDelete}
          onUndo={undo}
          onCreate={() =>
            setNaming({ kind: 'new', path: here!.path, name: '' })
          }
          onRename={rename}
        />
        {query && here && (
          <SearchBar
            folderName={here.name}
            query={query}
            search={asked && search}
            onChange={(latest) => setPanel({ kind: 'search', query: latest })}
            onStop={() => void api.stopSearch()}
            onClose={() => setPanel(undefined)}
          />
        )}
        {matching && here && (
          <DuplicatesBar
            folderName={here.name}
            query={matching}
            duplicates={duplicates}
            onChange={(latest) =>
              setPanel({ kind: 'duplicates', query: latest })
            }
            onSelectExtra={() => {
              const extra = duplicates.sets.flatMap((set) => set.slice(1));
              setSelection({ paths: new Set(extra.map((item) => item.path)) });
            }}
            onStop={() => void api.stopSearch()}
            onClose={() => setPanel(undefined)}
          />
        )}
        {problem && current && (
          <Problem key={current} path={current} places={places} onOpen={visit}>
            {problem}
          </Problem>
        )}
        {!problem && !folder && (
          <p className="hint">
            Choose a folder on the left to see its designs.
          </p>
        )}
        {cleaning && !problem && here && (
          <CleanUp
            // Start again with nothing ticked.
            key={cleaning.look}
            folderName={here.name}
            clutter={clutter}
            isBusy={files.isBusy}
            onCleanUp={(kinds, keep) =>
              void files.cleanUp(kinds, keep, setKinds)
            }
            onLookAgain={() =>
              setPanel({ kind: 'cleanUp', look: cleaning.look + 1 })
            }
            onStop={() => void api.stopSearch()}
            onClose={() => setPanel(undefined)}
          />
        )}
        {!problem && folder && !cleaning && (
          <Contents
            folder={folder}
            isSearch={asked !== undefined}
            sets={matching && duplicates.sets}
            emptyText={emptyText}
            outcomes={outcomes}
            selection={selection}
            cutPaths={cutPaths}
            onSelectionChange={setSelection}
            onOpenFolder={visit}
            onOpenDesign={(path) => void files.openDesign(path)}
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
          onOpen={() => void files.openDesign(design.path)}
          onShowInFolder={
            isFromMany ? () => visit(parentPath(design.path)) : undefined
          }
          onClose={() => setSelection(NOTHING_SELECTED)}
        />
      )}
      {naming && (
        <NameDialog
          title={titles[naming.kind]}
          name={naming.name}
          onSubmit={async (name) => {
            if (naming.kind === 'new') {
              await files.createFolder(naming.path, name);
            } else await files.rename(naming.path, name);
            setNaming(undefined);
          }}
          onCancel={() => setNaming(undefined)}
        />
      )}
      {picking && (
        <FolderPicker
          kind={picking.kind}
          chosen={picking.chosen}
          places={places}
          trail={trail}
          onChoose={(target) => {
            setPicking(undefined);
            void files.transfer(picking.kind, picking.chosen, target);
          }}
          onCancel={() => setPicking(undefined)}
        />
      )}
      {isConverting && (
        <FolderPicker
          kind="convert"
          chosen={chosen}
          places={places}
          trail={realTrail}
          onChoose={(target) => {
            setConverting(false);
            void files.convert(chosen.paths, target);
          }}
          onCancel={() => setConverting(false)}
        >
          <ConvertNote designs={chosenDesigns} outcomes={outcomes} />
        </FolderPicker>
      )}
      {unzipping && (
        <UnzipDialog
          zipName={fileName(unzipping.zip)}
          chosenCount={unzipping.chosen.length}
          places={places}
          trail={realTrail}
          onUnzip={({ folder: target, newFolder, deleteZip }) => {
            setUnzipping(undefined);
            void files.unzip(
              { ...unzipping, folder: target.path, newFolder, deleteZip },
              target,
              () => visit(target.path),
            );
          }}
          onCancel={() => setUnzipping(undefined)}
        />
      )}
      {deleting && (
        <DeleteDialog
          {...deleting}
          lastCopies={
            matching
              ? duplicates.sets.filter((set) => set.every(isSelected)).length
              : 0
          }
          onDelete={() => {
            setDeleting(undefined);
            void files.deleteChosen(deleting.chosen);
          }}
          onCancel={() => setDeleting(undefined)}
        />
      )}
      {isClosing && (
        <CloseDialog
          onClose={() => void api.stopAndClose()}
          onCancel={() => setClosing(false)}
        />
      )}
      {clash && (
        <ClashDialog
          kind={clash.kind}
          names={clash.names}
          folderName={clash.folder.name}
          onChoose={(choice) => clash.retry(choice)}
          onCancel={files.cancelClash}
        />
      )}
    </div>
  );
}
