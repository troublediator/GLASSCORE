import { describe, expect, it } from "vitest";
import { resolveTheme } from "../src/lib/theme";

describe("resolveTheme", () => {
  it("maps system to the platform preference", () => {
    expect(resolveTheme("system", true)).toBe("dark");
    expect(resolveTheme("system", false)).toBe("light");
  });

  it("keeps an explicit theme", () => {
    expect(resolveTheme("midnight", false)).toBe("midnight");
    expect(resolveTheme("pure", true)).toBe("pure");
    expect(resolveTheme("light", true)).toBe("light");
  });
});
