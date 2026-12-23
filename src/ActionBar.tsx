interface ActionBarProps {
  canTransfer: boolean;
  canDelete: boolean;
  canUndo: boolean;
  canCreate: boolean;
  canRename: boolean;
  onCopyTo: () => void;
  onMoveTo: () => void;
  onDelete: () => void;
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
      <button
        type="button"
        disabled={!props.canTransfer}
        onClick={props.onCopyTo}
      >
        Copy to…
      </button>
      <button
        type="button"
        disabled={!props.canTransfer}
        onClick={props.onMoveTo}
      >
        Move to…
      </button>
      <button
        type="button"
        disabled={!props.canDelete}
        onClick={props.onDelete}
      >
        Delete
      </button>
      <button type="button" disabled={!props.canUndo} onClick={props.onUndo}>
        Undo
      </button>
    </div>
  );
}
