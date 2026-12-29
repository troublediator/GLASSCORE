import { Pause, Play, SkipBack, SkipForward } from "lucide-react";
import { useEffect, useState } from "react";
import { Slider } from "../components/Slider";
import { useDesktop } from "../lib/bridge";
import { initialOf } from "../lib/controls";
import { formatDuration } from "../lib/format";

export function MusicView() {
  const desktop = useDesktop();
  const sessions = desktop.media?.sessions ?? [];
  const current = sessions.find((session) => session.id === desktop.media?.currentId) ?? sessions[0];
  const [scrub, setScrub] = useState<number | null>(null);
  useEffect(() => {
    setScrub(null);
  }, [current?.id]);
  const position = scrub ?? current?.positionMs ?? 0;

  return (
    <>
      <header className="page-head">
        <h1>Music</h1>
        <p>Sessions come from Windows media controls. A player has to publish one.</p>
      </header>
      {current && desktop.media?.detail ? <p className="note">{desktop.media.detail}</p> : null}
      {!current ? (
        <div className="empty">
          <p>{desktop.media?.detail || "No player has published a session."}</p>
          <p className="note">Start music or a video in an app that uses Windows media controls. It shows up here when Windows reports it.</p>
          <button type="button" className="text-btn" onClick={() => void desktop.refreshMedia()}>Check again</button>
        </div>
      ) : (
        <section className="now">
          {current.art ? <img className="art" src={current.art} alt="" /> : <div className="art-fallback">{initialOf(current.title, "?")}</div>}
          <div>
            <p className="kicker">{current.app || "Session"} · {current.status}</p>
            <h2>{current.title || "Untitled"}</h2>
            <p className="artist">{[current.artist, current.album].filter(Boolean).join(" · ") || "No artist metadata"}</p>
            <div className="seek">
              <Slider
                label="Position"
                min={0}
                max={Math.max(current.durationMs, 1)}
                step={1000}
                value={Math.min(position, current.durationMs || position)}
                disabled={!current.canSeek || current.durationMs <= 0}
                display={`${formatDuration(position)} / ${formatDuration(current.durationMs)}`}
                onChange={setScrub}
                onCommit={(next) => {
                  setScrub(null);
                  void desktop.seek(current.id, next);
                }}
              />
            </div>
          </div>
          <div className="transport">
            <button type="button" className="icon-btn" aria-label="Previous" disabled={!current.canPrevious} onClick={() => void desktop.transport("previous", current.id)}>
              <SkipBack size={18} />
            </button>
            <button type="button" className="icon-btn" aria-label={current.status === "playing" ? "Pause" : "Play"} disabled={!(current.canPlay || current.canPause)} onClick={() => void desktop.transport("toggle", current.id)}>
              {current.status === "playing" ? <Pause size={18} /> : <Play size={18} />}
            </button>
            <button type="button" className="icon-btn" aria-label="Next" disabled={!current.canNext} onClick={() => void desktop.transport("next", current.id)}>
              <SkipForward size={18} />
            </button>
          </div>
        </section>
      )}
      <section className="stack">
        <h2>Sessions</h2>
        {sessions.length === 0 ? <p className="note">No sessions yet.</p> : null}
        {sessions.map((session) => (
          <button
            key={session.id}
            type="button"
            className="session"
            onClick={() => void desktop.selectSession(session.id)}
            aria-current={session.id === current?.id ? "true" : undefined}
          >
            <div className="meta">
              <h3>{session.title || "Untitled"}</h3>
              <p className="note">{session.app || "Unknown app"} · {session.status}</p>
            </div>
          </button>
        ))}
      </section>
    </>
  );
}
