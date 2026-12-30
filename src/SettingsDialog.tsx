import { useEffect, useId, useState, type ReactNode } from 'react';
import { FolderNameField } from './FolderNameField';
import { roundLength } from './format';
import { Modal } from './Modal';
import { MAX_SIZES, type Units } from './settings';
import { useNameCheck } from './useNameCheck';
import { ThumbnailSettings } from './ThumbnailSettings';
import type { SettingsStore } from './useSettings';

interface SettingsProps {
  store: SettingsStore;
  onClose: () => void;
}

/** Everything the user can change about how the app works. */
export function SettingsDialog({ store, onClose }: SettingsProps) {
  const { settings, change, reset } = store;
  const [resets, setResets] = useState(0);
  const sizeNote = useId();
  return (
    <Modal title="Settings" onCancel={onClose}>
      <p>Changes are kept straight away.</p>
      <Section title="Converting">
        <Option
          name="Move the originals into a folder after converting"
          isOn={settings.moveOriginals}
          onChange={(moveOriginals) => change({ moveOriginals })}
        >
          The old files go into a new folder in the same place, to keep things
          tidy. You can still choose each time you convert.
        </Option>
        <OriginalsFolder
          // Starts again with the usual name.
          key={resets}
          saved={settings.originalsFolder}
          onChange={(originalsFolder) => change({ originalsFolder })}
        />
      </Section>
      <Section title="Browsing">
        <Option
          name="Show files that aren’t designs"
          isOn={settings.showOthers}
          onChange={(showOthers) => change({ showOthers })}
        >
          Lists instructions, photos and any other files after the designs in
          each folder.
        </Option>
        <label className="setting-choice">
          Show sizes in
          <select
            value={settings.units}
            onChange={(event) => change({ units: event.target.value as Units })}
          >
            <option value="mm">Millimetres</option>
            <option value="cm">Centimetres</option>
            <option value="in">Inches</option>
          </select>
        </label>
        <label className="setting-choice">
          Largest design size
          <select
            value={settings.maxSize}
            aria-describedby={sizeNote}
            onChange={(event) =>
              change({ maxSize: Number(event.target.value) })
            }
          >
            {MAX_SIZES.map((size) => (
              <option key={size} value={size}>
                {size === 0 ? 'No limit' : roundLength(size, settings.units)}
              </option>
            ))}
          </select>
        </label>
        <p id={sizeNote} className="setting-text">
          Damaged files can seem to be metres wide. Any design with a side
          longer than this is shown as broken.
        </p>
      </Section>
      <Section title="Thumbnails">
        <ThumbnailSettings store={store} />
      </Section>
      <div className="choices side-by-side">
        <button
          type="button"
          onClick={() => {
            reset();
            setResets(resets + 1);
          }}
        >
          Use the original settings
        </button>
        <button type="button" className="main" onClick={onClose}>
          Close
        </button>
      </div>
    </Modal>
  );
}

function Section(props: { title: string; children: ReactNode }) {
  const id = useId();
  return (
    <section className="settings" aria-labelledby={id}>
      <h3 id={id}>{props.title}</h3>
      {props.children}
    </section>
  );
}

interface OptionProps {
  name: string;
  isOn: boolean;
  onChange: (isOn: boolean) => void;
  /** What it does. */
  children: ReactNode;
}

function Option({ name, isOn, onChange, children }: OptionProps) {
  const id = useId();
  return (
    <>
      <label className="option">
        <input
          type="checkbox"
          checked={isOn}
          aria-describedby={id}
          onChange={(event) => onChange(event.target.checked)}
        />
        {name}
      </label>
      <p id={id} className="setting-note">
        {children}
      </p>
    </>
  );
}

/** Only saves names that can be used. */
function OriginalsFolder(props: {
  saved: string;
  onChange: (name: string) => void;
}) {
  const { saved, onChange } = props;
  const [name, setName] = useState(saved);
  const { problem, isAllowed } = useNameCheck(name);
  const wanted = name.trim();
  useEffect(() => {
    if (isAllowed && wanted !== saved) onChange(wanted);
  }, [isAllowed, wanted, saved, onChange]);
  return (
    <FolderNameField
      label="Folder name for originals"
      name={name}
      problem={problem && `${problem} It will stay as “${saved}” for now.`}
      onChange={setName}
    />
  );
}
