import { useEffect, useState } from 'react';
import {
  api,
  type DesignFile,
  type Folder,
  type Outcome,
  type SetToZip,
  type TransferKind,
} from './api';
import { AboutDialog } from './AboutDialog';
import { ClashDialog } from './ClashDialog';
import { CloseDialog } from './CloseDialog';
import { ConvertDialog } from './ConvertDialog';
import { DeleteDialog } from './DeleteDialog';
import { fileName } from './format';
import type { Chosen } from './items';
import { NameDialog } from './NameDialog';
import { SettingsDialog } from './SettingsDialog';
import { TransferDialog } from './TransferDialog';
import { UnzipDialog } from './UnzipDialog';
import { ZipSetsDialog } from './ZipSetsDialog';
import type { FileActions } from './useFileActions';
import type { SettingsStore } from './useSettings';

/** What the user is being asked, after choosing to do something. */
export type Question =
  | { kind: 'settings' }
  | { kind: 'about' }
  | { kind: 'create'; parent: string }
  | {
      kind: 'rename';
      what: 'folder' | 'design' | 'zip file' | 'file';
      path: string;
      name: string;
    }
  /** `firsts` is the first of each whole set of matching designs chosen. */
  | { kind: 'transfer'; how: TransferKind; chosen: Chosen; firsts: string[] }
  | { kind: 'convert'; chosen: Chosen; designs: DesignFile[]; isInZip: boolean }
  /** `chosen` is what's wanted from the zip file. None means everything. */
  | { kind: 'unzip'; zip: string; chosen: string[] }
  | { kind: 'zipSets'; sets: SetToZip[]; folder: Folder }
  | {
      kind: 'delete';
      chosen: Chosen;
      hasFolders: boolean;
      /** Matching designs that wouldn't have a single copy left. */
      lastCopies: number;
    };

interface DialogsProps {
  question: Question | undefined;
  /** It has been answered or cancelled. */
  onClose: () => void;
  files: FileActions;
  store: SettingsStore;
  places: Folder[];
  /** The open folder and everything above it, without any zip file. */
  trail: Folder[];
  outcomes: ReadonlyMap<string, Outcome>;
  onOpenFolder: (path: string) => void;
}

/** Everything that asks a question before anything else can be done. */
export function Dialogs(props: DialogsProps) {
  const { files } = props;
  const { clash } = files;
  const [isClosing, setClosing] = useState(false);
  useEffect(() => api.onCloseBlocked(() => setClosing(true)), []);
  // It may have finished by itself.
  if (isClosing && !files.isBusy) setClosing(false);
  return (
    <>
      {props.question && <Ask {...props} question={props.question} />}
      {isClosing && (
        <CloseDialog
          onClose={() => void api.stopAndClose()}
          onCancel={() => setClosing(false)}
        />
      )}
      {clash && (
        <ClashDialog
          kind={clash.kind}
          names={clash.names}
          folderName={clash.folder.name}
          onChoose={(choice) => clash.retry(choice)}
          onCancel={files.cancelClash}
        />
      )}
    </>
  );
}

function Ask(props: DialogsProps & { question: Question }) {
  const { question, onClose, files, places, trail } = props;
  const picker = { places, trail, onCancel: onClose };
  switch (question.kind) {
    case 'settings':
      return <SettingsDialog store={props.store} onClose={onClose} />;
    case 'about':
      return <AboutDialog onClose={onClose} />;
    case 'create':
      return (
        <NameDialog
          title="New folder"
          name=""
          onSubmit={async (name) => {
            await files.createFolder(question.parent, name);
            onClose();
          }}
          onCancel={onClose}
        />
      );
    case 'rename':
      return (
        <NameDialog
          title={`Rename ${question.what}`}
          name={question.name}
          onSubmit={async (name) => {
            await files.rename(question.path, name);
            onClose();
          }}
          onCancel={onClose}
        />
      );
    case 'transfer':
      return (
        <TransferDialog
          {...picker}
          how={question.how}
          chosen={question.chosen}
          firsts={question.firsts}
          onChoose={(chosen, folder) => {
            onClose();
            void files.transfer(question.how, chosen, folder);
          }}
        />
      );
    case 'convert':
      return (
        <ConvertDialog
          {...picker}
          chosen={question.chosen}
          designs={question.designs}
          isInZip={question.isInZip}
          settings={props.store.settings}
          outcomes={props.outcomes}
          onConvert={(folder, originals) => {
            onClose();
            void files.convert(question.chosen.paths, folder, originals);
          }}
        />
      );
    case 'unzip': {
      const { zip, chosen } = question;
      return (
        <UnzipDialog
          {...picker}
          zipName={fileName(zip)}
          chosenCount={chosen.length}
          onUnzip={({ folder, newFolder, deleteZip }) => {
            onClose();
            void files.unzip(
              { zip, chosen, folder: folder.path, newFolder, deleteZip },
              folder,
              () => props.onOpenFolder(folder.path),
            );
          }}
        />
      );
    }
    case 'zipSets': {
      const { folder } = question;
      return (
        <ZipSetsDialog
          sets={question.sets}
          folderName={folder.name}
          onZip={(sets) => {
            onClose();
            void files.zipSets(sets, folder);
          }}
          onCancel={onClose}
        />
      );
    }
    case 'delete':
      return (
        <DeleteDialog
          chosen={question.chosen}
          hasFolders={question.hasFolders}
          lastCopies={question.lastCopies}
          onDelete={() => {
            onClose();
            void files.deleteChosen(question.chosen);
          }}
          onCancel={onClose}
        />
      );
  }
}
