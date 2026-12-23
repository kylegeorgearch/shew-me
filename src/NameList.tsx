const MAX_NAMES = 5;

/** The first few names, and how many more there are. */
export function NameList({ names }: { names: string[] }) {
  const more = names.length - MAX_NAMES;
  return (
    <ul className="names">
      {names.slice(0, MAX_NAMES).map((name) => (
        <li key={name}>{name}</li>
      ))}
      {more > 0 && <li>and {more.toLocaleString('en-GB')} more</li>}
    </ul>
  );
}
