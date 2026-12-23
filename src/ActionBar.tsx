interface ActionBarProps {
  canCut: boolean;
  canPaste: boolean;
  canUndo: boolean;
  onCut: () => void;
  onPaste: () => void;
  onUndo: () => void;
}

export function ActionBar(props: ActionBarProps) {
  return (
    <div className="actions" role="toolbar" aria-label="Actions">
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
