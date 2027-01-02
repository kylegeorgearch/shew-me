import { useState } from 'react';
import { api, type ClutterFile, type ClutterKind } from './api';
import { checked, unopened, fileSize, plural } from './format';
import { Modal } from './Modal';
import { BIN } from './platform';
import type { Clutter } from './useClutter';

const GROUPS: {
  group: ClutterKind['group'];
  title: string;
  about: string;
}[] = [
  {
    group: 'safe',
    title: 'Probably safe to remove',
    about: 'Made by a computer or web browser for its own use.',
  },
  {
    group: 'maybeWanted',
    title: 'You might want these',
    about:
      'Designs often come with a picture, or a PDF of instructions. Look before you remove any.',
  },
  {
    group: 'program',
    title: 'Programs',
    about:
      'Some old ones have designs packed inside. Don’t open any unless you know where they came from.',
  },
  {
    group: 'unknown',
    title: 'Not recognised',
    about: 'Leave these unless you know what they are.',
  },
];

const EMPTY_FOLDERS = 'empty folders';

const NAMES: Record<string, string> = {
  '': 'Files without a type',
  'colour list': 'Colour lists without their design',
  [EMPTY_FOLDERS]: 'Empty folders',
  'mac notes': 'Hidden Mac files',
  'thumbs.db': 'Windows picture previews (Thumbs.db)',
  css: 'Parts of web pages (.css)',
  dgt: 'Pictures (.dgt)',
  doc: 'Word documents (.doc)',
  docx: 'Word documents (.docx)',
  ds_store: 'Hidden Mac folder settings (.DS_Store)',
  exe: 'Programs (.exe)',
  gif: 'Pictures (.gif)',
  htm: 'Web pages (.htm)',
  html: 'Web pages (.html)',
  ini: 'Settings (.ini)',
  jpeg: 'Pictures (.jpeg)',
  jpg: 'Pictures (.jpg)',
  js: 'Parts of web pages (.js)',
  lnk: 'Shortcuts (.lnk)',
  pdf: 'PDF documents (.pdf)',
  png: 'Pictures (.png)',
  txt: 'Notes (.txt)',
  url: 'Web links (.url)',
  wcn: 'Pictures (.wcn)',
};

const nameOf = (kind: string) => NAMES[kind] ?? `.${kind} files`;

/** A bigger clean-up than this share of the drive may not fit in the bin. */
const BIN_SHARE = 0.05;

/** What to leave behind, by kind and then path, with the size of each file. */
type Kept = Record<string, Record<string, number>>;

interface CleanUpProps {
  folderName: string;
  clutter: Clutter;
  isBusy: boolean;
  /** Resolves once it's over. */
  onCleanUp: (kinds: string[], keep: string[]) => void;
  onLookAgain: () => void;
  onStop: () => void;
  onClose: () => void;
}

/** Lists files that aren't designs, and lets the user choose what goes. */
export function CleanUp(props: CleanUpProps) {
  const { folderName, clutter, isBusy, onCleanUp } = props;
  const { kinds, status, driveBytes } = clutter;
  const [ticked, setTicked] = useState<ReadonlySet<string>>(new Set());
  const [kept, setKept] = useState<Kept>({});
  const [isAsking, setAsking] = useState(false);

  const rest = (kind: ClutterKind) => {
    const sizes = Object.values(kept[kind.kind] ?? {});
    return {
      count: kind.count - sizes.length,
      bytes: kind.bytes - sizes.reduce((sum, size) => sum + size, 0),
    };
  };
  const chosen = kinds.filter(
    (kind) => ticked.has(kind.kind) && rest(kind).count > 0,
  );
  const count = chosen.reduce((sum, kind) => sum + rest(kind).count, 0);
  const bytes = chosen.reduce((sum, kind) => sum + rest(kind).bytes, 0);

  const tick = (names: string[], isTicked: boolean) => {
    const latest = new Set(ticked);
    for (const name of names) {
      if (isTicked) latest.add(name);
      else latest.delete(name);
    }
    setTicked(latest);
  };
  const keep = (kind: string, file: ClutterFile, isKept: boolean) => {
    const { [file.path]: _, ...others } = kept[kind] ?? {};
    setKept({
      ...kept,
      [kind]: isKept ? { ...others, [file.path]: file.size } : others,
    });
  };

  return (
    <>
      <section className="panel" aria-label="Clean up">
        <div className="panel-row">
          <strong>
            Files that aren’t designs in “{folderName}” and every folder inside
            it
          </strong>
          <button type="button" onClick={props.onClose}>
            Close clean-up
          </button>
        </div>
        <div className="panel-row">
          <span aria-live="polite">{describe(clutter, folderName)}</span>
          {status === 'looking' ? (
            <button type="button" onClick={props.onStop}>
              Stop
            </button>
          ) : (
            <button type="button" disabled={isBusy} onClick={props.onLookAgain}>
              Look again
            </button>
          )}
          {kinds.length > 0 && (
            <button
              type="button"
              className="main"
              disabled={count === 0 || isBusy}
              onClick={() => setAsking(true)}
            >
              {count === 0
                ? 'Tick what should go'
                : `Remove ${plural(count, 'item')} (${fileSize(bytes)})…`}
            </button>
          )}
        </div>
      </section>
      <div className="clutter">
        {GROUPS.map(({ group, title, about }) => {
          const members = kinds.filter((kind) => kind.group === group);
          if (members.length === 0) return null;
          const names = members.map((kind) => kind.kind);
          return (
            <section key={group} aria-label={title}>
              <h2>{title}</h2>
              <p>{about}</p>
              {group === 'safe' && names.length > 1 && (
                <label className="option">
                  <input
                    type="checkbox"
                    checked={names.every((name) => ticked.has(name))}
                    onChange={(event) => tick(names, event.target.checked)}
                  />
                  All of these
                </label>
              )}
              <ul>
                {members.map((kind) => (
                  <Kind
                    key={kind.kind}
                    kind={kind}
                    isTicked={ticked.has(kind.kind)}
                    kept={kept[kind.kind] ?? {}}
                    onTick={(isTicked) => tick([kind.kind], isTicked)}
                    onKeep={(file, isKept) => keep(kind.kind, file, isKept)}
                  />
                ))}
              </ul>
            </section>
          );
        })}
      </div>
      {isAsking && (
        <Modal
          title={`Move ${plural(count, 'item')} to the ${BIN}?`}
          onCancel={() => setAsking(false)}
        >
          <ul className="convert-note">
            {chosen.map((kind) => (
              <li key={kind.kind}>
                {nameOf(kind.kind)}: {rest(kind).count.toLocaleString('en-GB')}
              </li>
            ))}
          </ul>
          {chosen.some((kind) => kind.kind === EMPTY_FOLDERS) && (
            <p>
              Some empty folders may have hidden files in them that the computer
              made for itself. Those go too.
            </p>
          )}
          <p>You can get them back from the {BIN}.</p>
          {driveBytes !== null && bytes > driveBytes * BIN_SHARE && (
            <p>
              <strong>This may be too much for the {BIN}.</strong> When it’s
              full, the oldest things in it are removed for good. It’s safer to
              remove a few kinds at a time.
            </p>
          )}
          <div className="choices side-by-side">
            <button type="button" onClick={() => setAsking(false)}>
              Cancel
            </button>
            <button
              type="button"
              className="main"
              onClick={() => {
                setAsking(false);
                // Folders emptied by this are listed next, and shouldn't
                // already be ticked.
                setTicked(new Set());
                onCleanUp(
                  chosen.map((kind) => kind.kind),
                  chosen.flatMap((kind) => Object.keys(kept[kind.kind] ?? {})),
                );
              }}
            >
              Move to the {BIN}
            </button>
          </div>
        </Modal>
      )}
    </>
  );
}

interface KindProps {
  kind: ClutterKind;
  isTicked: boolean;
  kept: Record<string, number>;
  onTick: (isTicked: boolean) => void;
  onKeep: (file: ClutterFile, isKept: boolean) => void;
}

function Kind({ kind, isTicked, kept, onTick, onKeep }: KindProps) {
  const [files, setFiles] = useState<ClutterFile[]>();
  const [shownKind, setShownKind] = useState(kind);
  // Some may have gone, or been added, since they were listed.
  if (kind !== shownKind) {
    setShownKind(kind);
    setFiles(undefined);
  }
  const name = nameOf(kind.kind);
  const isFolders = kind.kind === EMPTY_FOLDERS;
  return (
    <li>
      <div className="clutter-kind">
        <label className="option">
          <input
            type="checkbox"
            checked={isTicked}
            onChange={(event) => onTick(event.target.checked)}
          />
          {name}
        </label>
        <span>
          {plural(kind.count, isFolders ? 'folder' : 'file')}
          {!isFolders && `, ${fileSize(kind.bytes)}`}
        </span>
        <button
          type="button"
          aria-expanded={files !== undefined}
          aria-label={`${files ? 'Hide' : 'Show'} ${name}`}
          onClick={async () =>
            setFiles(files ? undefined : await api.clutterFiles(kind.kind))
          }
        >
          {files ? 'Hide' : 'Show'}
        </button>
      </div>
      {files && (
        <>
          <p>Untick any that you want to keep.</p>
          <ul className="clutter-files">
            {files.map((file) => (
              <li key={file.path}>
                <label className="option">
                  <input
                    type="checkbox"
                    checked={!(file.path in kept)}
                    onChange={(event) => onKeep(file, !event.target.checked)}
                  />
                  {file.path}
                </label>
              </li>
            ))}
          </ul>
          {files.length < kind.count && (
            <p>
              Only the first {files.length.toLocaleString('en-GB')} are listed,
              but the rest will go too.
            </p>
          )}
        </>
      )}
    </li>
  );
}

function describe({ status, kinds, looked }: Clutter, folderName: string) {
  const where = checked(looked.files, 'file', looked);
  if (status === 'looking') return `Looking… Checked ${where} so far.`;
  if (status === 'stopped') {
    return `Stopped after checking ${where}, so nothing is listed.`;
  }
  const count = kinds.reduce((sum, kind) => sum + kind.count, 0);
  const bytes = kinds.reduce((sum, kind) => sum + kind.bytes, 0);
  return [
    count === 0
      ? `Nothing to clean up. Checked ${where}.`
      : `Found ${plural(count, 'item')}, using ${fileSize(bytes)}. Checked ${where}.`,
    looked.isEmpty && `“${folderName}” itself has nothing useful in it.`,
    looked.programs > 0 &&
      `Left ${plural(looked.programs, 'folder')} alone because programs are installed there.`,
    unopened(looked),
  ]
    .filter(Boolean)
    .join(' ');
}
