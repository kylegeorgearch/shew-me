interface ActionBarProps {
  canTransfer: boolean;
  canUndo: boolean;
  canCreate: boolean;
  canRename: boolean;
  canUnzip: boolean;
  canConvert: boolean;
  onCopyTo: () => void;
  onMoveTo: () => void;
  onDelete: () => void;
  onUnzip: () => void;
  onConvert: () => void;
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
        disabled={!props.canTransfer}
        onClick={props.onDelete}
      >
        Delete
      </button>
      <button type="button" disabled={!props.canUnzip} onClick={props.onUnzip}>
        Unzip…
      </button>
      <button
        type="button"
        disabled={!props.canConvert}
        onClick={props.onConvert}
      >
        Convert…
      </button>
      <button type="button" disabled={!props.canUndo} onClick={props.onUndo}>
        Undo
      </button>
    </div>
  );
}
