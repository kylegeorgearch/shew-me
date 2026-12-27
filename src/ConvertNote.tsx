import type { DesignFile, Outcome } from './api';
import { plural } from './format';

interface NoteProps {
  designs: DesignFile[];
  /** What is known so far, by path. */
  outcomes: ReadonlyMap<string, Outcome>;
  /** The folder the originals will be moved into, if any. */
  originals: string | null;
}

/** Says what a converted design keeps and loses. */
export function ConvertNote({ designs, outcomes, originals }: NoteProps) {
  const summaries = designs.flatMap((design) => {
    const outcome = outcomes.get(design.path) ?? design.outcome;
    return outcome?.status === 'ready' ? [outcome.summary] : [];
  });
  const colourless = summaries.filter((summary) => !summary.hasColours).length;
  const cutShort = summaries.filter((summary) => summary.truncated).length;
  return (
    <>
      <p>
        This makes new files that Brother and Babylock machines can read.{' '}
        {originals === null
          ? 'The originals stay as they are.'
          : `Each original that’s converted then moves into a folder called “${originals}”, beside where it is now.`}
      </p>
      <ul className="convert-note">
        <li>The stitches and size stay the same.</li>
        <li>Each colour becomes the closest one in the Brother range.</li>
        <li>
          Lettering and shapes can’t be edited afterwards, only the stitches.
        </li>
        {colourless > 0 && (
          <li>
            {plural(colourless, 'design')} didn’t come with any colours, so
            you’ll need to choose the threads yourself.
          </li>
        )}
        {cutShort > 0 && (
          <li>
            {plural(cutShort, 'design')} can’t be converted, because part of the
            file is missing.
          </li>
        )}
      </ul>
    </>
  );
}
