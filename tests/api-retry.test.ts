import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";

const invoke = vi.fn();
vi.mock("@tauri-apps/api/core", () => ({ invoke: (...args: unknown[]) => invoke(...args) }));

import { api } from "../src/lib/api";

describe("startup bridge calls", () => {
  beforeEach(() => {
    invoke.mockReset();
    vi.useFakeTimers();
    vi.stubGlobal("window", { __TAURI_INTERNALS__: {} });
  });
  afterEach(() => {
    vi.useRealTimers();
    vi.unstubAllGlobals();
  });

  it("retries settings_get while app state is not managed", async () => {
    invoke
      .mockRejectedValueOnce("state not managed for field 'state' on command 'settings_get'")
      .mockResolvedValueOnce({ theme: "dark" });
    const pending = api.settingsGet();
    await vi.advanceTimersByTimeAsync(200);
    await expect(pending).resolves.toEqual({ theme: "dark" });
    expect(invoke).toHaveBeenCalledTimes(2);
  });

  it("does not retry other errors", async () => {
    invoke.mockRejectedValueOnce("denied");
    await expect(api.settingsGet()).rejects.toBe("denied");
    expect(invoke).toHaveBeenCalledTimes(1);
  });
});
