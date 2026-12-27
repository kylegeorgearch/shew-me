import { useEffect, useState } from 'react';
import { api } from './api';

/** Why a new folder can't have this name, or missing if it can. */
export function useNameCheck(name: string) {
  const [checked, setChecked] = useState<{ name: string; problem?: string }>();
  useEffect(() => {
    let isLatest = true;
    api.checkName(name).then(
      () => isLatest && setChecked({ name }),
      (error) => isLatest && setChecked({ name, problem: String(error) }),
    );
    return () => {
      isLatest = false;
    };
  }, [name]);
  return {
    // The last answer stays until the next one, so it doesn't flicker.
    problem: checked?.problem,
    isAllowed: checked?.name === name && checked.problem === undefined,
  };
}
