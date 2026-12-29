import type { BrightnessReport } from "./types";

/**
 * Run one request at a time and keep only the newest waiting value per key,
 * so dragging a slider cannot flood a slow backend.
 */
export function createLatestQueue<T>(run: (key: string, value: T) => Promise<void>) {
  const waiting = new Map<string, T>();
  let active: Promise<void> | null = null;

  const drain = async () => {
    try {
      for (let entry = waiting.entries().next(); !entry.done; entry = waiting.entries().next()) {
        const [key, value] = entry.value;
        waiting.delete(key);
        await run(key, value);
      }
    } finally {
      active = null;
    }
  };

  return {
    push(key: string, value: T): Promise<void> {
      waiting.set(key, value);
      active ??= Promise.resolve().then(drain);
      return active;
    },
    has(key: string): boolean {
      return waiting.has(key);
    },
  };
}

/** Keep the optimistic value for monitors that still have a newer request queued. */
export function keepPendingBrightness(
  report: BrightnessReport,
  pending: (id: string) => number | undefined,
): BrightnessReport {
  return {
    ...report,
    monitors: report.monitors.map((monitor) => {
      const percent = pending(monitor.id);
      return percent === undefined ? monitor : { ...monitor, percent };
    }),
  };
}
