import { useCallback, useEffect, useState } from 'react';
import { ActionBar } from './ActionBar';
import { api, type Folder } from './api';
import { ClashDialog } from './ClashDialog';
import { Contents } from './Contents';
import { DetailsPane } from './DetailsPane';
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

  const { cut } = files;
  const canCut = chosen.length > 0 && !files.isBusy;
  const canPaste =
    cut !== undefined &&
    here !== undefined &&
    !problem &&
    cut.from !== here.path &&
    !files.isBusy;
  const cutChosen = () => {
    if (canCut) {
      const paths = chosen.map((item) => item.path);
      files.cutDesigns(paths, here!.path);
    }
  };
  const paste = () => {
    if (canPaste) void files.move(cut.paths, here);
  };
  const undo = () => {
    if (files.canUndo) void files.undo();
  };
  const selectAll = () => {
    setSelection({ paths: new Set(designs.map((item) => item.path)) });
  };
  const deselect = () => {
    files.cancelCut();
    setSelection(NOTHING_SELECTED);
  };

  useEffect(() => {
    const shortcuts: Record<string, () => void> = {
      'Alt+ArrowLeft': back,
      'Alt+ArrowRight': forward,
      F2: rename,
      F5: refresh,
      Escape: deselect,
      'Ctrl+a': selectAll,
      'Ctrl+x': cutChosen,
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

  const { clash } = files;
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
        onDropDesigns={files.move}
      />
      <main className="contents">
        <ActionBar
          canCut={canCut}
          canPaste={canPaste}
          canUndo={files.canUndo}
          canCreate={here !== undefined && !problem && !files.isBusy}
          canRename={canRename}
          onCut={cutChosen}
          onPaste={paste}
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
            cutPaths={new Set(cut?.paths)}
            onSelectionChange={setSelection}
            onOpenFolder={history.visit}
            onDropDesigns={files.move}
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
      {clash && (
        <ClashDialog
          names={clash.names}
          folderName={clash.folder.name}
          onChoose={(choice) =>
            void files.move(clash.paths, clash.folder, choice)
          }
          onCancel={files.cancelClash}
        />
      )}
    </div>
  );
}
