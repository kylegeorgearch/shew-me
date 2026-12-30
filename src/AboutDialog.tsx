import { Modal } from './Modal';
import { COMMIT, RELEASES } from './releases';

/** Says which version this is, and what's in it and those before it. */
export function AboutDialog({ onClose }: { onClose: () => void }) {
  const [current, ...older] = RELEASES;
  return (
    <Modal title="About Shew Me" onCancel={onClose}>
      <p>
        You have version {current.version} ({COMMIT}).
      </p>
      <div className="releases">
        <h3>
          {older.length > 0 ? 'What’s new in this version' : 'What it can do'}
        </h3>
        <Changes changes={current.changes} />
        {older.map((release) => (
          <section key={release.version}>
            <h3>Version {release.version}</h3>
            <Changes changes={release.changes} />
          </section>
        ))}
      </div>
      <div className="choices">
        <button type="button" className="main" onClick={onClose}>
          Close
        </button>
      </div>
    </Modal>
  );
}

function Changes({ changes }: { changes: string[] }) {
  return (
    <ul>
      {changes.map((change) => (
        <li key={change}>{change}</li>
      ))}
    </ul>
  );
}
