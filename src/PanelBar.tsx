import { api } from './api';
import { CleanUp } from './CleanUp';
import { DuplicatesBar } from './DuplicatesBar';
import { SearchBar } from './SearchBar';
import type { View } from './useView';

interface PanelBarProps {
  folderName: string;
  view: View;
  isBusy: boolean;
  onSelect: (paths: string[]) => void;
  /** Asks about zipping the extra copies. */
  onZipExtra: () => void;
  onCleanUp: (kinds: string[], keep: string[]) => void;
}

/** Whichever panel is open above the designs. */
export function PanelBar(props: PanelBarProps) {
  const { folderName, view } = props;
  const { panel, setPanel, duplicates } = view;
  const shared = {
    folderName,
    onStop: () => void api.stopSearch(),
    onClose: () => setPanel(undefined),
  };
  if (panel?.kind === 'search') {
    return (
      <SearchBar
        {...shared}
        query={panel.query}
        search={view.search}
        onChange={(query) => setPanel({ kind: 'search', query })}
      />
    );
  }
  if (panel?.kind === 'duplicates') {
    return (
      <DuplicatesBar
        {...shared}
        query={panel.query}
        duplicates={duplicates}
        onChange={(query) => setPanel({ kind: 'duplicates', query })}
        onSelectExtra={() => {
          const extra = duplicates.sets.flatMap((set) => set.slice(1));
          props.onSelect(extra.map((item) => item.path));
        }}
        // Nothing inside a zip file can change.
        onZipExtra={props.isBusy || view.archive ? undefined : props.onZipExtra}
      />
    );
  }
  if (panel?.kind === 'cleanUp' && !view.problem) {
    return (
      <CleanUp
        {...shared}
        // Start again with nothing ticked.
        key={panel.look}
        clutter={view.clutter}
        isBusy={props.isBusy}
        onCleanUp={props.onCleanUp}
        onLookAgain={() => setPanel({ kind: 'cleanUp', look: panel.look + 1 })}
      />
    );
  }
  return null;
}
