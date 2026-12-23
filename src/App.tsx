import { useCallback, useEffect, useState } from 'react';
import { ActionBar } from './ActionBar';
import { api, type Folder, type TransferKind } from './api';
import { ClashDialog } from './ClashDialog';
import { Contents } from './Contents';
import { DeleteDialog } from './DeleteDialog';
import { DetailsPane } from './DetailsPane';
import type { DropDesigns } from './dragging';
import { FolderPicker } from './FolderPicker';
import { FolderTree } from './FolderTree';
import { NameDialog } from './NameDialog';
import { NOTHING_SELECTED, type Selection } from './selection';
import { Toolbar } from './Toolbar';
import { useFileActions } from './useFileActions';
import { useFolder } from './useFolder';
import { useHistory } from './useHistory';

/** What the user is choosing a name for. */
interface Naming {
  kind: 'new' | 'folder' | 'design';
  /** The item to rename, or where to put the new folder. */
  path: string;
  name: string;
}

/** Designs the user is choosing a folder for. */
interface Picking {
  kind: TransferKind;
  paths: string[];
}

const titles = {
  new: 'New folder',
  folder: 'Rename folder',
  design: 'Rename design',
};

export function App() {
  const history = useHistory();
  const { current, back, forward } = history;
  const [places, setPlaces] = useState<Folder[]>([]);
  const [refreshes, setRefreshes] = useState(0);
  const refresh = useCallback(() => setRefreshes((count) => count + 1), []);
  const { folder, outcomes, problem } = useFolder(current, refreshes);
  const [selection, setSelection] = useState<Selection>(NOTHING_SELECTED);
  const files = useFileActions((moved) => {
    setSelection({ paths: new Set(moved), focus: moved[0], anchor: moved[0] });
    refresh();
  });

  useEffect(() => {
    void api.places().then(setPlaces);
    // oxlint-disable-next-line react/exhaustive-effect-dependencies -- refreshing reads again
  }, [refreshes]);

  const trail = folder?.trail ?? [];
  const here = trail.at(-1);
  const designs = problem || !folder ? [] : folder.designs;
  const chosen = designs.filter((item) => selection.paths.has(item.path));
  // Details are about one design, so not when a folder is selected as well.
  const design = selection.paths.size === 1 ? chosen[0] : undefined;

  const [naming, setNaming] = useState<Naming>();
  const chosenFolder =
    selection.paths.size === 1 && !problem
      ? folder?.folders.find((item) => selection.paths.has(item.path))
      : undefined;
  const canRename = (design ?? chosenFolder) !== undefined && !files.isBusy;
  const rename = () => {
    if (!canRename) return;
    if (design) {
      const name = design.name.replace(/\.[^.]+$/, '');
      setNaming({ kind: 'design', path: design.path, name });
    } else setNaming({ kind: 'folder', ...chosenFolder! });
  };

  const [picking, setPicking] = useState<Picking>();
  const paths = chosen.map((item) => item.path);
  const canTransfer = paths.length > 0 && !files.isBusy;
  const [deleting, setDeleting] = useState<string[]>();
  const askToDelete = () => {
    if (canTransfer) setDeleting(paths);
  };
  const pickUp = (kind: TransferKind) => {
    if (canTransfer) files.pickUp(kind, paths, here!.path);
  };
  const paste = () => {
    const { clipboard } = files;
    if (!clipboard || !here || problem || files.isBusy) return;
    // Pasting something back where it was cut from changes nothing.
    if (clipboard.kind === 'move' && clipboard.from === here.path) return;
    void files.transfer(clipboard.kind, clipboard.paths, here);
  };
  const dropDesigns: DropDesigns = (dropped, target) =>
    void files.transfer('move', dropped, target);
  const undo = () => {
    if (files.canUndo) void files.undo();
  };
  const selectAll = () => {
    setSelection({ paths: new Set(designs.map((item) => item.path)) });
  };
  const deselect = () => {
    files.putDown();
    setSelection(NOTHING_SELECTED);
  };

  useEffect(() => {
    const shortcuts: Record<string, () => void> = {
      'Alt+ArrowLeft': back,
      'Alt+ArrowRight': forward,
      F2: rename,
      F5: refresh,
      Escape: deselect,
      Delete: askToDelete,
      Backspace: askToDelete,
      'Ctrl+Backspace': askToDelete,
      'Ctrl+a': selectAll,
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
  const cutPaths = new Set(clipboard?.kind === 'move' ? clipboard.paths : []);
  return (
    <div className="app">
      <Toolbar
        trail={trail}
        canGoBack={history.canGoBack}
        canGoForward={history.canGoForward}
        onBack={back}
        onForward={forward}
        onRefresh={refresh}
        onOpen={history.visit}
      />
      <FolderTree
        places={places}
        trail={trail}
        refreshes={refreshes}
        onOpen={history.visit}
        onDropDesigns={dropDesigns}
      />
      <main className="contents">
        <ActionBar
          canTransfer={canTransfer}
          canUndo={files.canUndo}
          canCreate={here !== undefined && !problem && !files.isBusy}
          canRename={canRename}
          onCopyTo={() => setPicking({ kind: 'copy', paths })}
          onMoveTo={() => setPicking({ kind: 'move', paths })}
          onDelete={askToDelete}
          onUndo={undo}
          onCreate={() =>
            setNaming({ kind: 'new', path: here!.path, name: '' })
          }
          onRename={rename}
        />
        {problem && (
          <p className="problem" role="alert">
            {problem}
          </p>
        )}
        {!problem && !folder && (
          <p className="hint">
            Choose a folder on the left to see its designs.
          </p>
        )}
        {!problem && folder && (
          <Contents
            folder={folder}
            outcomes={outcomes}
            selection={selection}
            cutPaths={cutPaths}
            onSelectionChange={setSelection}
            onOpenFolder={history.visit}
            onDropDesigns={dropDesigns}
          />
        )}
        <p className="notice" role="status">
          {files.notice}
        </p>
      </main>
      {design && (
        <DetailsPane
          design={design}
          outcome={outcomes.get(design.path) ?? design.outcome}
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
          count={picking.paths.length}
          places={places}
          trail={trail}
          onChoose={(target) => {
            setPicking(undefined);
            void files.transfer(picking.kind, picking.paths, target);
          }}
          onCancel={() => setPicking(undefined)}
        />
      )}
      {deleting && (
        <DeleteDialog
          paths={deleting}
          onDelete={() => {
            setDeleting(undefined);
            void files.deleteDesigns(deleting);
          }}
          onCancel={() => setDeleting(undefined)}
        />
      )}
      {clash && (
        <ClashDialog
          kind={clash.kind}
          names={clash.names}
          folderName={clash.folder.name}
          onChoose={(choice) =>
            void files.transfer(clash.kind, clash.paths, clash.folder, choice)
          }
          onCancel={files.cancelClash}
        />
      )}
    </div>
  );
}
