import { useEffect, useId, useState } from 'react';
import { api } from './api';
import { fileSize } from './format';
import { THUMBNAIL_LIMITS, REMOVE_FIRST } from './settings';
import type { SettingsStore } from './useSettings';
import { bytesIn } from './useThumbnailLimit';

const REMOVE_FIRST_NAMES = {
  leastRecentlyViewed: 'Least recently viewed',
  oldest: 'Oldest',
};

/** How much space thumbnails can use. */
export function ThumbnailSettings({ store }: { store: SettingsStore }) {
  const { settings, change } = store;
  const [used, setUsed] = useState<number>();
  const [isClearing, setClearing] = useState(false);
  const id = useId();
  useEffect(() => {
    let isOpen = true;
    const update = async () => {
      const bytes = await api.thumbnailSpace();
      if (isOpen) setUsed(bytes);
    };
    void update();
    // It goes down a little after the limit does.
    const timer = setInterval(() => void update(), 3000);
    return () => {
      isOpen = false;
      clearInterval(timer);
    };
  }, []);

  return (
    <>
      <p className="setting-text">
        Small pictures of your designs are kept, so that folders open quickly.
      </p>
      <label className="setting-choice">
        Space for thumbnails
        <select
          value={settings.thumbnailLimit}
          onChange={(event) =>
            change({ thumbnailLimit: Number(event.target.value) })
          }
        >
          {THUMBNAIL_LIMITS.map((limit) => (
            <option key={limit} value={limit}>
              {limit < 1024 ? `${limit} MB` : `${limit / 1024} GB`}
            </option>
          ))}
        </select>
      </label>
      <label className="setting-choice">
        When it’s full, remove
        <select
          value={settings.removeFirst}
          onChange={(event) => {
            const removeFirst = REMOVE_FIRST.find(
              (choice) => choice === event.target.value,
            );
            if (removeFirst) change({ removeFirst });
          }}
        >
          {REMOVE_FIRST.map((choice) => (
            <option key={choice} value={choice}>
              {REMOVE_FIRST_NAMES[choice]}
            </option>
          ))}
        </select>
      </label>
      <div className="setting-choice">
        <span role="status">
          {used !== undefined && `Using ${fileSize(used)} now`}
          {isClearing && '. Clearing…'}
        </span>
        <button
          type="button"
          disabled={isClearing || used === 0}
          aria-describedby={id}
          onClick={async () => {
            setClearing(true);
            try {
              await api.trimThumbnails(bytesIn(0), settings.removeFirst);
              setUsed(await api.thumbnailSpace());
            } finally {
              setClearing(false);
            }
          }}
        >
          Clear thumbnails
        </button>
      </div>
      <p id={id} className="setting-text">
        Your designs aren’t touched. Thumbnails are drawn again when they’re
        needed.
      </p>
    </>
  );
}
