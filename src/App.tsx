import { Component, type ReactNode, useEffect, useState } from "react";
import { getCurrentWindow } from "@tauri-apps/api/window";
import { DesktopProvider, type WindowLabel } from "./lib/bridge";
import { isTauri } from "./lib/tauri";
import { Island } from "./views/Island";
import { Shell } from "./views/Shell";

interface BoundaryState {
  error: string | null;
}

class Boundary extends Component<{ children: ReactNode }, BoundaryState> {
  state: BoundaryState = { error: null };

  static getDerivedStateFromError(error: Error): BoundaryState {
    return { error: error.message || "The interface failed." };
  }

  render() {
    if (this.state.error) {
      return (
        <div className="fatal">
          <div>
            <h1>GLASSCORE hit a problem</h1>
            <p>{this.state.error}</p>
          </div>
        </div>
      );
    }
    return this.props.children;
  }
}

export function App() {
  const [label, setLabel] = useState<WindowLabel | null>(null);

  useEffect(() => {
    if (!isTauri()) {
      const view = new URLSearchParams(window.location.search).get("view");
      setLabel(view === "island" ? "island" : "browser");
      return;
    }
    try {
      setLabel(getCurrentWindow().label === "island" ? "island" : "main");
    } catch {
      setLabel("main");
    }
  }, []);

  if (!label) return <div className="boot">GLASSCORE</div>;

  return (
    <Boundary>
      <DesktopProvider label={label === "browser" ? "main" : label}>
        {label === "island" ? <Island /> : <Shell />}
      </DesktopProvider>
    </Boundary>
  );
}
