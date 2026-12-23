import { useId, useState } from 'react';
import { Modal } from './Modal';

interface NameProps {
  title: string;
  /** The name to start from. */
  name: string;
  /** Rejects with a message if the name can't be used. */
  onSubmit: (name: string) => Promise<void>;
  onCancel: () => void;
}

export function NameDialog({ title, name, onSubmit, onCancel }: NameProps) {
  const [value, setValue] = useState(name);
  const [problem, setProblem] = useState('');
  const [isBusy, setBusy] = useState(false);
  const id = useId();
  return (
    <Modal title={title} onCancel={onCancel}>
      <form
        className="name-form"
        onSubmit={async (event) => {
          event.preventDefault();
          if (isBusy) return;
          setBusy(true);
          try {
            await onSubmit(value);
          } catch (error) {
            setProblem(String(error));
            setBusy(false);
          }
        }}
      >
        <label htmlFor={id}>Name</label>
        <input
          id={id}
          value={value}
          autoComplete="off"
          spellCheck={false}
          // The dialog was opened to type this.
          // oxlint-disable-next-line jsx-a11y/no-autofocus
          autoFocus
          onFocus={(event) => event.target.select()}
          onChange={(event) => {
            setValue(event.target.value);
            setProblem('');
          }}
        />
        <p role="alert">{problem}</p>
        <div className="choices">
          <button type="button" onClick={onCancel}>
            Cancel
          </button>
          <button type="submit" className="main" disabled={!value.trim()}>
            {name ? 'Rename' : 'Create'}
          </button>
        </div>
      </form>
    </Modal>
  );
}
