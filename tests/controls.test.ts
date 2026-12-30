import { describe, expect, it } from "vitest";
import { initialOf, intervalChanged, isSliderKey, parseInterval } from "../src/lib/controls";
import { explain } from "../src/lib/tauri";

describe("controls", () => {
  it("commits sliders only for adjustment keys", () => {
    expect(isSliderKey("ArrowRight")).toBe(true);
    expect(isSliderKey("End")).toBe(true);
    expect(isSliderKey("Tab")).toBe(false);
    expect(isSliderKey("Shift")).toBe(false);
  });

  it("keeps the saved interval for empty input and clamps the rest", () => {
    expect(parseInterval("", 500, 5000, 1000)).toBe(1000);
    expect(parseInterval("abc", 500, 5000, 1000)).toBe(1000);
    expect(parseInterval("100", 500, 5000, 1000)).toBe(500);
    expect(parseInterval("9000", 500, 5000, 1000)).toBe(5000);
    expect(parseInterval("1500.4", 500, 5000, 1000)).toBe(1500);
  });

  it("commits interval fields only after an edit", () => {
    expect(intervalChanged("1500", 1500)).toBe(false);
    expect(intervalChanged("", 1500)).toBe(false);
    expect(intervalChanged("1200", 2000)).toBe(true);
    expect(intervalChanged("99999", 2000)).toBe(true);
  });

  it("takes a whole character for artwork placeholders", () => {
    expect(initialOf("🎵 Song", "?")).toBe("🎵");
    expect(initialOf("", "G")).toBe("G");
    expect(initialOf(undefined, "—")).toBe("—");
  });

  it("shows string errors returned by Tauri commands", () => {
    expect(explain("Windows did not register Ctrl+Alt+G")).toBe("Windows did not register Ctrl+Alt+G");
    expect(explain(null)).toBe("GLASSCORE could not complete that.");
  });
});
