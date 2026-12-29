import { AudioLines, Lock, Monitor, Pause, Play, RotateCcw, SunMedium } from "lucide-react";
import { Slider } from "../components/Slider";
import { useDesktop } from "../lib/bridge";
import { initialOf } from "../lib/controls";
import { formatBytes, formatBps, formatPercent } from "../lib/format";

export function Overview() {
  const desktop = useDesktop();
  const current = desktop.media?.sessions.find((session) => session.id === desktop.media?.currentId) ?? desktop.media?.sessions[0];
  const outputId = desktop.audio?.defaultOutputId;
  const volume = desktop.audio?.outputVolume;
  const muted = desktop.audio?.outputMuted ?? false;
  const display = desktop.brightness?.monitors.find((monitor) => monitor.supported);
  const perf = desktop.perf;
  const ramPercent = perf && perf.ramTotal > 0 ? (perf.ramUsed / perf.ramTotal) * 100 : null;

  return (
    <>
      <header className="page-head">
        <h1>Overview</h1>
        <p>What is playing, how loud it is, and how the machine is doing.</p>
      </header>
      <section className="now">
        {current?.art ? (
          <img className="art" src={current.art} alt="" />
        ) : (
          <div className="art-fallback" aria-hidden>
            {initialOf(current?.title, "—").toUpperCase()}
          </div>
        )}
        <div>
          <p className="kicker">{current ? current.app || "Now playing" : "Now playing"}</p>
          <h2>{current?.title || "Nothing is playing"}</h2>
          <p className="artist">{current?.artist || desktop.media?.detail || "No media session is active."}</p>
        </div>
        <div className="transport">
          <button
            type="button"
            className="icon-btn"
            aria-label={current?.status === "playing" ? "Pause" : "Play"}
            disabled={!current || !(current.canPlay || current.canPause)}
            onClick={() => void desktop.transport("toggle", current?.id)}
          >
            {current?.status === "playing" ? <Pause size={18} /> : <Play size={18} />}
          </button>
        </div>
      </section>
      <div className="stack">
        <Slider
          label="Volume"
          value={volume == null ? 0 : Math.round(volume * 100)}
          disabled={!outputId || volume == null}
          display={volume == null ? "—" : muted ? "Muted" : `${Math.round(volume * 100)}`}
          onChange={(next) => {
            if (outputId) void desktop.setVolume(outputId, next / 100);
          }}
        />
        {!outputId ? <p className="note">{desktop.audio?.detail || "No playback device yet."}</p> : null}
        {display ? (
          <Slider
            label={display.name || "Brightness"}
            value={display.percent ?? 0}
            disabled={display.percent == null}
            display={display.percent == null ? "—" : `${display.percent}`}
            onChange={(next) => void desktop.setBrightness(display.id, next)}
          />
        ) : (
          <p className="note">{desktop.brightness?.detail ||
            (desktop.brightness ? "Brightness is unavailable on the detected displays." : "Brightness has not been checked yet.")}</p>
        )}
      </div>
      <section className="meters" aria-label="System meters">
        <Meter label="CPU" value={perf ? formatPercent(perf.cpuPercent) : "—"} hint={perf ? "Processor" : "Waiting for a sample"} />
        <Meter
          label="Memory"
          value={ramPercent == null ? "—" : formatPercent(ramPercent)}
          hint={perf ? `${formatBytes(perf.ramUsed)} of ${formatBytes(perf.ramTotal)}` : "Waiting for a sample"}
        />
        <Meter label="GPU" value={perf?.gpuPercent == null ? "—" : formatPercent(perf.gpuPercent)} hint={perf?.gpuDetail || "Not sampled yet"} />
        <Meter
          label="Network"
          value={perf ? formatBps(perf.netDownBps) : "—"}
          hint={perf ? `Up ${formatBps(perf.netUpBps)}` : "Waiting for a sample"}
        />
      </section>
      <section className="actions" aria-label="Quick actions">
        <button type="button" className={muted ? "action active" : "action"} onClick={() => outputId && void desktop.setMuted(outputId, !muted)} disabled={!outputId}>
          <AudioLines size={18} />
          {muted ? "Unmute" : "Mute"}
        </button>
        <button type="button" className="action" onClick={() => void desktop.toggleIsland()}>
          <Monitor size={18} />
          Island
        </button>
        <button type="button" className="action" onClick={() => void desktop.openSystem("sound")}>
          <AudioLines size={18} />
          Sound
        </button>
        <button type="button" className="action" onClick={() => void desktop.openSystem("display")}>
          <SunMedium size={18} />
          Display
        </button>
        <button type="button" className="action" onClick={() => void desktop.lock()}>
          <Lock size={18} />
          Lock
        </button>
        <button type="button" className="action" onClick={() => void desktop.restart()}>
          <RotateCcw size={18} />
          Restart
        </button>
      </section>
    </>
  );
}

function Meter({ label, value, hint }: { label: string; value: string; hint: string }) {
  return (
    <div className="meter">
      <span>{label}</span>
      <strong>{value}</strong>
      <em>{hint}</em>
    </div>
  );
}
