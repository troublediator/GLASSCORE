import type { MediaSnapshot } from "./types";

export function mergeMediaSnapshot(current: MediaSnapshot | null, next: MediaSnapshot): MediaSnapshot {
  if (!current) return next;
  const art = new Map(current.sessions.map((session) => [session.id, session.art]));
  return {
    ...next,
    sessions: next.sessions.map((session) => ({
      ...session,
      art: session.art || art.get(session.id) || null,
    })),
  };
}

/** Polled snapshots omit artwork, so a newly current track needs one full read. */
export function trackNeedingArt(current: MediaSnapshot | null, next: MediaSnapshot): string | null {
  const track = next.sessions.find((session) => session.id === next.currentId);
  if (!track || track.art) return null;
  const known = current?.sessions.find((session) => session.id === track.id);
  return known?.art ? null : track.id;
}
