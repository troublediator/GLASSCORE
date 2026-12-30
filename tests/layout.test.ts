import { createElement } from "react";
import { renderToStaticMarkup } from "react-dom/server";
import { describe, expect, it, vi } from "vitest";
import { Slider } from "../src/components/Slider";
import { defaultSettings } from "../src/lib/defaults";
import { openExternally, showsBroadcastToast } from "../src/lib/controls";
import css from "../src/styles/app.css?raw";
import overlaySource from "../src-tauri/src/desktop_overlay.rs?raw";
import settingsSource from "../src/views/SettingsView.tsx?raw";

const desktop = {
  ready: true,
  tauri: true,
  toast: null as string | null,
  dismissToast: () => undefined,
  settings: defaultSettings,
  media: null,
  perf: null,
  audio: null,
};
vi.mock("../src/lib/bridge", () => ({ useDesktop: () => desktop }));

import { DesktopOverlay } from "../src/views/DesktopOverlay";

function rule(selector: string): string {
  const start = css.indexOf(`\n${selector} {`);
  expect(start).toBeGreaterThan(-1);
  return css.slice(start, css.indexOf("}", start));
}

function px(selector: string, property: string): number[] {
  const match = new RegExp(`\\n\\s*${property}: ([^;]+);`).exec(rule(selector));
  expect(match).not.toBeNull();
  return match![1].split(/\s+/).map((part) => parseFloat(part));
}

function rustConst(name: string): number {
  return Number(new RegExp(`const ${name}: f64 = ([\\d.]+);`).exec(overlaySource)![1]);
}

describe("layout", () => {
  it("puts the slider track in the flexible middle column", () => {
    const html = renderToStaticMarkup(createElement(Slider, { label: "Volume", value: 40, onChange: () => undefined }));
    expect(rule(".slider")).toContain("grid-template-columns: 92px 1fr auto");
    expect(html.indexOf("<input")).toBeGreaterThan(html.indexOf("slider-label"));
    expect(html.indexOf("<input")).toBeLessThan(html.indexOf("slider-value"));
  });

  it("gives every settings field a styled input type", () => {
    const inputs = settingsSource.match(/<input[^>]*?>/gs) ?? [];
    expect(inputs.length).toBeGreaterThan(0);
    for (const input of inputs) {
      const type = /type="(\w+)"/.exec(input)?.[1];
      expect(type).toBeDefined();
      expect(css).toContain(`.field input[type="${type}"]`);
    }
  });

  it("sizes the dock window to hold its content", () => {
    const [top, , bottom] = px(".desktop-dock-window", "padding");
    const compact = top + bottom + px(".desktop-dock", "height")[0];
    const full = compact + px(".desktop-dock-window", "gap")[0] + px(".desktop-widget-strip", "height")[0];
    expect(rustConst("DOCK_HEIGHT_COMPACT")).toBeGreaterThanOrEqual(compact);
    expect(rustConst("DOCK_HEIGHT_WIDGETS")).toBeGreaterThanOrEqual(full);
  });
});

describe("desktop overlay errors", () => {
  it.each(["topbar", "dock"] as const)("shows a failed action in the %s", (label) => {
    desktop.toast = "The control center window is missing.";
    const html = renderToStaticMarkup(createElement(DesktopOverlay, { label }));
    desktop.toast = null;
    expect(html).toContain('role="alert"');
    expect(html).toContain("The control center window is missing.");
    expect(renderToStaticMarkup(createElement(DesktopOverlay, { label }))).not.toContain('role="alert"');
  });

  it("keeps app-wide notices out of the overlay", () => {
    expect(showsBroadcastToast("main")).toBe(true);
    expect(showsBroadcastToast("island")).toBe(true);
    expect(showsBroadcastToast("dock")).toBe(false);
    expect(showsBroadcastToast("topbar")).toBe(false);
  });
});

describe("external links", () => {
  it("opens links outside the app window", () => {
    const event = { preventDefault: vi.fn() };
    const open = vi.fn();
    openExternally(event, true, open);
    expect(event.preventDefault).toHaveBeenCalledTimes(1);
    expect(open).toHaveBeenCalledTimes(1);
  });

  it("leaves ordinary browser links alone", () => {
    const event = { preventDefault: vi.fn() };
    const open = vi.fn();
    openExternally(event, false, open);
    expect(event.preventDefault).not.toHaveBeenCalled();
    expect(open).not.toHaveBeenCalled();
  });
});
