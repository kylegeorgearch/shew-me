import { useEffect } from 'react';

/** Keyboard shortcuts for the whole app, by name, such as "Ctrl+a". */
export function useShortcuts(shortcuts: Record<string, () => void>) {
  useEffect(() => {
    const onKeyDown = (event: KeyboardEvent) => {
      // Leave typing alone, and questions that need an answer first.
      const target = event.target as Element;
      const typing = 'input:not([type="checkbox"]), select, dialog';
      if (target.closest?.(typing)) return;
      const key = event.key.length === 1 ? event.key.toLowerCase() : event.key;
      const name = [
        event.ctrlKey || event.metaKey ? 'Ctrl+' : '',
        event.altKey ? 'Alt+' : '',
        key,
      ].join('');
      const action = shortcuts[name];
      if (!action) return;
      event.preventDefault();
      action();
    };
    window.addEventListener('keydown', onKeyDown);
    return () => window.removeEventListener('keydown', onKeyDown);
  });
}
