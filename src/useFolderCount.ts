import { useEffect, useState } from 'react';
import { api, type FolderCount } from './api';

interface Counted extends FolderCount {
  status: 'counting' | 'done' | 'failed';
}

const NONE_YET: Counted = {
  designs: 0,
  archives: 0,
  unopened: 0,
  status: 'counting',
};

/**
 * Counts the designs in some folders, and every folder inside them. `folders`
 * must stay the same list.
 */
export function useFolderCount(folders: string[]) {
  const [counted, setCounted] = useState(NONE_YET);
  useEffect(() => {
    if (folders.length === 0) return undefined;
    let isStale = false;
    const count = async () => {
      const total = await api.countDesigns(folders, (soFar) => {
        if (!isStale) setCounted({ ...soFar, status: 'counting' });
      });
      if (isStale) return;
      if (!total) throw new Error('It was stopped');
      setCounted({ ...total, status: 'done' });
    };
    count().catch(() => {
      if (!isStale) setCounted((old) => ({ ...old, status: 'failed' }));
    });
    return () => {
      isStale = true;
      void api.stopCounting();
    };
  }, [folders]);
  return counted;
}
