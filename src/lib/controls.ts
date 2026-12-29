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

/** First visible character, without splitting an emoji's surrogate pair. */
export function initialOf(text: string | undefined, fallback: string): string {
  return Array.from(text?.trim() ?? "")[0] ?? fallback;
}
