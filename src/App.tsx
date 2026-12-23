import { useCallback, useEffect, useState } from 'react';
import { api, type Folder, type OpenFolder } from './api';
import { FolderTree } from './FolderTree';
import { Toolbar } from './Toolbar';
import { rememberFolder, useHistory } from './useHistory';

export function App() {
  const history = useHistory();
  const { current, back, forward } = history;
  const [places, setPlaces] = useState<Folder[]>([]);
  const [folder, setFolder] = useState<OpenFolder>();
  const [problem, setProblem] = useState<string>();
  const [refreshes, setRefreshes] = useState(0);
  const refresh = useCallback(() => setRefreshes((count) => count + 1), []);

  useEffect(() => {
    api.places().then(setPlaces, (error) => setProblem(String(error)));
    // oxlint-disable-next-line react/exhaustive-effect-dependencies -- refreshing reads again
  }, [refreshes]);

  useEffect(() => {
    if (current === undefined) return undefined;
    let isStale = false;
    api.openFolder(current).then(
      (opened) => {
        if (isStale) return;
        setFolder(opened);
        setProblem(undefined);
        rememberFolder(opened.path);
      },
      (error) => {
        if (!isStale) setProblem(String(error));
      },
    );
    return () => {
      isStale = true;
    };
    // oxlint-disable-next-line react/exhaustive-effect-dependencies -- refreshing reads again
  }, [current, refreshes]);

  useEffect(() => {
    const onKeyDown = (event: KeyboardEvent) => {
      if (event.altKey && event.key === 'ArrowLeft') back();
      else if (event.altKey && event.key === 'ArrowRight') forward();
      else if (event.key === 'F5') refresh();
      else return;
      event.preventDefault();
    };
    window.addEventListener('keydown', onKeyDown);
    return () => window.removeEventListener('keydown', onKeyDown);
  }, [back, forward, refresh]);

  const trail = folder?.trail ?? [];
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
      />
      <main className="contents">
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
          <p className="hint">{countDesigns(folder.designs.length)}</p>
        )}
      </main>
    </div>
  );
}

function countDesigns(count: number) {
  if (count === 0) return 'There are no designs in this folder.';
  return count === 1 ? '1 design' : `${count.toLocaleString()} designs`;
}
