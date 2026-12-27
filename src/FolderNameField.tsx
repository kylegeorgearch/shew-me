import { useId } from 'react';

interface FieldProps {
  label: string;
  name: string;
  /** Why it can't be used. */
  problem: string | undefined;
  onChange: (name: string) => void;
}

/** Somewhere to type a name for a folder, which says if it can't be used. */
export function FolderNameField(props: FieldProps) {
  const { label, name, problem, onChange } = props;
  const id = useId();
  return (
    <div className="name-form">
      <label htmlFor={id}>{label}</label>
      <input
        id={id}
        value={name}
        autoComplete="off"
        spellCheck={false}
        aria-invalid={problem !== undefined}
        aria-describedby={`${id}-problem`}
        onChange={(event) => onChange(event.target.value)}
      />
      <p id={`${id}-problem`} role="alert">
        {problem}
      </p>
    </div>
  );
}
