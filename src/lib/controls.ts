const ADJUST_KEYS = new Set(["ArrowLeft", "ArrowRight", "ArrowUp", "ArrowDown", "Home", "End", "PageUp", "PageDown"]);

/** Only keys that move a range input should commit it; Tab must not. */
export function isSliderKey(key: string): boolean {
  return ADJUST_KEYS.has(key);
}

/** Parse an interval field. An empty or invalid entry keeps the saved value. */
export function parseInterval(raw: string, min: number, max: number, fallback: number): number {
  if (!raw.trim()) return fallback;
  const value = Number(raw);
  return Number.isFinite(value) ? Math.min(max, Math.max(min, Math.round(value))) : fallback;
}

/** Whether an interval field holds an edit worth committing. */
export function intervalChanged(raw: string, saved: number): boolean {
  return raw.trim() !== "" && Number(raw) !== saved;
}

/** App-wide notices belong to the control center and the island only. */
export function showsBroadcastToast(label: string): boolean {
  return label !== "topbar" && label !== "dock";
}

/** Inside the app, hand external links to the default browser. */
export function openExternally(event: { preventDefault: () => void }, inApp: boolean, open: () => void): void {
  if (!inApp) return;
  event.preventDefault();
  open();
}

/** First visible character, without splitting an emoji's surrogate pair. */
export function initialOf(text: string | undefined, fallback: string): string {
  return Array.from(text?.trim() ?? "")[0] ?? fallback;
}
