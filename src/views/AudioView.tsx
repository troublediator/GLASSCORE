import { useEffect, useState } from "react";
import { Slider } from "../components/Slider";
import { api } from "../lib/api";
import { useDesktop } from "../lib/bridge";
import type { AudioPeaks } from "../lib/types";

export function AudioView() {
  const desktop = useDesktop();
  const [peaks, setPeaks] = useState<AudioPeaks | null>(null);
  const devices = desktop.audio?.devices ?? [];
  const sessions = (desktop.audio?.sessions ?? []).filter(
    (session) => desktop.settings.audio.showSystemSounds || !session.system,
  );

  useEffect(() => {
    if (!desktop.tauri || !desktop.mainVisible) return;
    let stop = false;
    const tick = () => {
      api.audioPeaks().then((next) => {
        if (!stop) setPeaks(next);
      }).catch(() => undefined);
    };
    tick();
    const timer = window.setInterval(tick, 250);
    return () => {
      stop = true;
      window.clearInterval(timer);
    };
  }, [desktop.tauri, desktop.mainVisible]);

  return (
    <>
      <header className="page-head">
        <h1>Audio</h1>
        <p>Master output, microphone, and per-app sessions on the default playback device.</p>
      </header>
      {devices.length === 0 ? (
        <div className="empty">
          <p>{desktop.audio?.detail || "Windows did not return an audio endpoint."}</p>
          <p className="note">Volume stays unavailable until a playback device is present. Levels are not shown as zero.</p>
        </div>
      ) : (
        <>
      {desktop.audio?.detail ? <p className="note">{desktop.audio.detail}</p> : null}
      <div className="split">
        <Level title="Output" value={peaks?.output ?? null} detail={desktop.audio?.outputVolume == null ? "No default playback device." : "Default console device"} />
        <Level title="Microphone" value={peaks?.input ?? null} detail={desktop.audio?.inputVolume == null ? "No default recording device." : "Default capture device"} />
      </div>
      <section className="stack">
        <h2>Devices</h2>
        {devices.map((device) => (
          <article key={device.id} className="device">
            <div className="meta">
              <h3>
                {device.name}
                {device.isDefault ? <span className="badge">Default</span> : null}
                <span className="badge">{device.flow === "capture" ? "Input" : "Output"}</span>
                <span className="badge">{device.state}</span>
              </h3>
              <Slider
                label={`${device.name} volume`}
                value={device.volume == null ? 0 : Math.round(device.volume * 100)}
                disabled={device.volume == null || device.state !== "active"}
                display={device.muted ? "Muted" : device.volume == null ? "—" : `${Math.round(device.volume * 100)}`}
                onChange={(next) => void desktop.setVolume(device.id, next / 100)}
              />
            </div>
            <button
              type="button"
              className="text-btn"
              disabled={device.muted == null}
              onClick={() => void desktop.setMuted(device.id, !device.muted)}
            >
              {device.muted ? "Unmute" : "Mute"}
            </button>
          </article>
        ))}
      </section>
      <section className="stack">
        <div className="row-head">
          <h2>Apps</h2>
          <button type="button" className="text-btn" onClick={() => void desktop.openSystem("volumeMixer")}>
            Windows mixer
          </button>
        </div>
        <p className="note">These are sessions on the default output. Choosing a new Windows default device opens Settings; that switch has no stable public API.</p>
        {sessions.length === 0 ? <p className="note">No application is playing through the default output.</p> : null}
        {sessions.map((session) => (
          <article key={session.id} className="session">
            <div className="meta">
              <h3>
                {session.name}
                {session.system ? <span className="badge">System</span> : null}
              </h3>
              <Slider
                label={`${session.name} volume`}
                value={Math.round(session.volume * 100)}
                display={session.muted ? "Muted" : `${Math.round(session.volume * 100)}`}
                onChange={(next) => void desktop.setSessionVolume(session.id, next / 100)}
              />
            </div>
            <button type="button" className="text-btn" onClick={() => void desktop.setSessionMuted(session.id, !session.muted)}>
              {session.muted ? "Unmute" : "Mute"}
            </button>
          </article>
        ))}
      </section>
        </>
      )}
    </>
  );
}

function Level({ title, value, detail }: { title: string; value: number | null; detail: string }) {
  const width = value == null ? 0 : Math.max(0, Math.min(100, Math.round(value * 100)));
  return (
    <div className="block">
      <h2>{title}</h2>
      <p className="note">{detail}</p>
      <div className="level" aria-hidden>
        <span style={{ width: `${width}%` }} />
      </div>
      <p className="note">{value == null ? "Level unavailable" : `${width}% peak`}</p>
    </div>
  );
}
