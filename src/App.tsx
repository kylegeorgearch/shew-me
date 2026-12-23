import { useCallback, useEffect, useState } from 'react';
import { api, type Folder } from './api';
import { Contents } from './Contents';
import { DetailsPane } from './DetailsPane';
import { FolderTree } from './FolderTree';
import { Toolbar } from './Toolbar';
import { useFolder } from './useFolder';
import { useHistory } from './useHistory';

export function App() {
  const history = useHistory();
  const { current, back, forward } = history;
  const [places, setPlaces] = useState<Folder[]>([]);
  const [refreshes, setRefreshes] = useState(0);
  const refresh = useCallback(() => setRefreshes((count) => count + 1), []);
  const { folder, outcomes, problem } = useFolder(current, refreshes);
  const [selected, setSelected] = useState<string>();

  useEffect(() => {
    void api.places().then(setPlaces);
    // oxlint-disable-next-line react/exhaustive-effect-dependencies -- refreshing reads again
  }, [refreshes]);

  useEffect(() => {
    const onKeyDown = (event: KeyboardEvent) => {
      if (event.altKey && event.key === 'ArrowLeft') back();
      else if (event.altKey && event.key === 'ArrowRight') forward();
      else if (event.key === 'F5') refresh();
      else if (event.key === 'Escape') setSelected(undefined);
      else return;
      event.preventDefault();
    };
    window.addEventListener('keydown', onKeyDown);
    return () => window.removeEventListener('keydown', onKeyDown);
  }, [back, forward, refresh]);

  const trail = folder?.trail ?? [];
  const design = problem
    ? undefined
    : folder?.designs.find((item) => item.path === selected);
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
          <Contents
            folder={folder}
            outcomes={outcomes}
            selected={selected}
            onSelect={setSelected}
            onOpenFolder={history.visit}
          />
        )}
      </main>
      {design && (
        <DetailsPane
          design={design}
          outcome={outcomes.get(design.path) ?? design.outcome}
          onClose={() => setSelected(undefined)}
        />
      )}
    </div>
  );
}
