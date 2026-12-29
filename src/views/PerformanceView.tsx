import { useDesktop } from "../lib/bridge";
import { formatBps, formatBytes, formatPercent } from "../lib/format";

export function PerformanceView() {
  const { history, perf } = useDesktop();
  const cpu = history.map((sample) => sample.cpuPercent);
  const ram = history.map((sample) => (sample.ramTotal > 0 ? (sample.ramUsed / sample.ramTotal) * 100 : 0));
  const down = history.map((sample) => sample.netDownBps);
  const up = history.map((sample) => sample.netUpBps);
  const gpuValues = history.map((sample) => sample.gpuPercent).filter((value): value is number => value != null);
  const gpuKnown = history.some((sample) => sample.gpuPercent != null);

  return (
    <>
      <header className="page-head">
        <h1>Performance</h1>
        <p>Samples slow down when this page and the island are hidden.</p>
      </header>
      {!perf ? <div className="empty">Waiting for the first sample.</div> : null}
      <section className="charts">
        <Chart title="CPU" values={cpu} format={formatPercent} />
        <Chart title="Memory" values={ram} format={formatPercent} />
        {gpuKnown ? (
          <Chart title="GPU" values={gpuValues} format={formatPercent} />
        ) : (
          <div className="chart">
            <div className="chart-head"><h3>GPU</h3></div>
            <p className="note">{perf?.gpuDetail || "GPU counters have not reported a value."}</p>
          </div>
        )}
        <Chart title="Download" values={down} format={formatBps} />
        <Chart title="Upload" values={up} format={formatBps} />
      </section>
      <section className="block">
        <h2>Temperature</h2>
        {perf?.tempsChecked && perf.temperatures.length === 0 ? <p className="note">{perf.tempsDetail || "No temperature sensors responded."}</p> : null}
        {!perf?.tempsChecked ? <p className="note">Temperature is read while this page is open.</p> : null}
        <div className="stack">
          {perf?.temperatures.map((reading, index) => (
            <div key={`${index}:${reading.name}`} className="row-head">
              <span>{reading.name}</span>
              <strong>{reading.celsius.toFixed(1)} °C</strong>
            </div>
          ))}
        </div>
        {perf?.temperatures.length ? <p className="note">Source: {perf.temperatures[0]?.source}. These are ACPI zones when Windows exposes them, not a die sensor.</p> : null}
      </section>
      <section className="stack">
        <h2>Processes</h2>
        {perf && perf.processes.length === 0 ? <p className="note">Process list is off, or nothing reported CPU time.</p> : null}
        {perf?.processes.map((proc, index) => (
          <div key={`${index}:${proc.name}`} className="row-head">
            <span>{proc.name}</span>
            <span>{formatPercent(proc.cpuPercent)} · {formatBytes(proc.memory)}</span>
          </div>
        ))}
      </section>
    </>
  );
}

function Chart({ title, values, format }: { title: string; values: number[]; format: (value: number) => string }) {
  const width = 320;
  const height = 88;
  if (values.length < 2) {
    return (
      <div className="chart">
        <div className="chart-head"><h3>{title}</h3></div>
        <p className="note">Waiting for samples.</p>
      </div>
    );
  }
  const min = Math.min(...values);
  const max = Math.max(...values);
  const span = max - min || 1;
  const d = values
    .map((value, index) => {
      const x = (index / (values.length - 1)) * width;
      const y = height - ((value - min) / span) * (height - 8) - 4;
      return `${index === 0 ? "M" : "L"}${x.toFixed(1)} ${y.toFixed(1)}`;
    })
    .join(" ");
  const latest = values[values.length - 1];
  return (
    <div className="chart">
      <div className="chart-head">
        <h3>{title}</h3>
        <strong>{format(latest)}</strong>
      </div>
      <svg viewBox={`0 0 ${width} ${height}`} role="img" aria-label={`${title} ${format(latest)}`}>
        <path d={d} fill="none" stroke="currentColor" strokeWidth="2" />
      </svg>
    </div>
  );
}
