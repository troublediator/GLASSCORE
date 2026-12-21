import { describe, expect, it } from "vitest";
import { defaultSettings } from "../src/lib/defaults";
import { parseShortcut, validateSettings } from "../src/lib/validate";

describe("shortcuts", () => {
  it("canonicalizes modifiers and keys", () => {
    const parsed = parseShortcut(" ctrl+alt+g ");
    expect(typeof parsed).not.toBe("string");
    if (typeof parsed === "string") return;
    expect(parsed.canonical).toBe("Ctrl+Alt+G");
    expect(parseShortcut("super+f5")).toMatchObject({ canonical: "Super+F5" });
  });

  it("rejects bare keys and duplicates", () => {
    expect(typeof parseShortcut("G")).toBe("string");
    expect(typeof parseShortcut("Ctrl+Alt")).toBe("string");
    expect(typeof parseShortcut("Ctrl+Ctrl+G")).toBe("string");
  });
});

describe("validateSettings", () => {
  it("accepts the defaults", () => {
    expect(validateSettings(defaultSettings)).toBeNull();
  });

  it("rejects a quiet interval shorter than the active one", () => {
    const settings = {
      ...defaultSettings,
      performance: { ...defaultSettings.performance, activeMs: 2000, compactMs: 1000 },
    };
    expect(validateSettings(settings)).toMatch(/quiet interval/i);
  });

  it("rejects identical shortcuts", () => {
    const settings = {
      ...defaultSettings,
      shortcuts: { toggleIsland: "Ctrl+Alt+G", openCenter: "ctrl+alt+g" },
    };
    expect(validateSettings(settings)).toMatch(/different/i);
  });
});
