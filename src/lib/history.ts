export function appendSample<T extends { sampledAtMs: number }>(
  history: T[],
  sample: T,
  gapMs = 6000,
  limit = 60,
): T[] {
  const previous = history[history.length - 1];
  if (previous && sample.sampledAtMs - previous.sampledAtMs > gapMs) return [sample];
  const start = Math.max(0, history.length + 1 - limit);
  return [...history.slice(start), sample];
}

/** Allow for the slowest configured interval before treating a pause as a gap. */
export function historyGapMs(compactMs: number): number {
  return Math.max(6000, compactMs * 2 + 1000);
}
