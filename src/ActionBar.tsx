interface ActionBarProps {
  canCut: boolean;
  canPaste: boolean;
  canUndo: boolean;
  canCreate: boolean;
  canRename: boolean;
  onCut: () => void;
  onPaste: () => void;
  onUndo: () => void;
  onCreate: () => void;
  onRename: () => void;
}

export function ActionBar(props: ActionBarProps) {
  return (
    <div className="actions" role="toolbar" aria-label="Actions">
      <button
        type="button"
        disabled={!props.canCreate}
        onClick={props.onCreate}
      >
        New folder
      </button>
      <button
        type="button"
        disabled={!props.canRename}
        onClick={props.onRename}
      >
        Rename
      </button>
      <button type="button" disabled={!props.canCut} onClick={props.onCut}>
        Cut
      </button>
      <button type="button" disabled={!props.canPaste} onClick={props.onPaste}>
        Paste
      </button>
      <button type="button" disabled={!props.canUndo} onClick={props.onUndo}>
        Undo
      </button>
    </div>
  );
}
