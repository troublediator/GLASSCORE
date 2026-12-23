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
