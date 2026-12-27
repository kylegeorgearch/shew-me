/** Something the user chose last time, or `usual` if they haven't. */
export function readNumber(key: string, usual: number) {
  const value = Number(localStorage.getItem(key) ?? undefined);
  return Number.isFinite(value) ? value : usual;
}

export function saveNumber(key: string, value: number) {
  localStorage.setItem(key, String(value));
}
