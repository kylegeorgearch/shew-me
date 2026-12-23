const isMac = navigator.userAgent.includes('Mac');

/** What this computer calls the place deleted files go. */
export const BIN = isMac ? 'Trash' : 'Recycle Bin';

export const PASTE_KEYS = isMac ? '⌘V' : 'Ctrl+V';
