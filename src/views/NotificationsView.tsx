import { useDesktop } from "../lib/bridge";
import { formatClock } from "../lib/format";

export function NotificationsView() {
  const desktop = useDesktop();
  return (
    <>
      <header className="page-head">
        <h1>Notifications</h1>
        <p>
          This is GLASSCORE’s own event log. Windows notification center is not available to an unpackaged desktop app, so those toasts are not listed here.
        </p>
      </header>
      <div className="row-head">
        <span className="note">{desktop.settings.notifications.enabled ? "Recording is on." : "Recording is off."}</span>
        <button type="button" className="text-btn" onClick={() => void desktop.clearEvents()}>
          Clear
        </button>
      </div>
      {desktop.events.length === 0 ? (
        <div className="empty">
          {desktop.settings.notifications.enabled
            ? "No events yet."
            : "Recording is off. New events are not stored."}
        </div>
      ) : null}
      <div className="stack">
        {desktop.events.map((event) => (
          <article key={event.id} className="block">
            <div className="row-head">
              <h2>{event.title}</h2>
              <span>{formatClock(event.atMs)}</span>
            </div>
            <p className="note">{event.body}</p>
          </article>
        ))}
      </div>
    </>
  );
}
