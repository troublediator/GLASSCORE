import { describe, expect, it } from "vitest";
import { defaultSettings } from "../src/lib/defaults";
import { validateSettings } from "../src/lib/validate";

describe("desktop overlay preferences", () => {
  it("accepts the safe disabled-by-default configuration", () => {
    expect(defaultSettings.desktop.enabled).toBe(false);
    expect(validateSettings(defaultSettings)).toBeNull();
  });

  it("rejects malformed overlay flags", () => {
    const malformed = {
      ...defaultSettings,
      desktop: { ...defaultSettings.desktop, enabled: "yes" },
    } as unknown as typeof defaultSettings;
    expect(validateSettings(malformed)).toBe("Desktop overlay settings must be enabled or disabled.");
  });
});
