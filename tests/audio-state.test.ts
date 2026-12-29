import { describe, expect, it } from "vitest";
import { needsAudioRefresh, withDeviceVolume, withMasterVolume } from "../src/lib/audioState";
import type { AudioSnapshot } from "../src/lib/types";

const snapshot: AudioSnapshot = {
  outputVolume: 0.5,
  outputMuted: false,
  inputVolume: 0.4,
  inputMuted: false,
  defaultOutputId: "out",
  defaultInputId: "in",
  devices: [
    { id: "out", name: "Speakers", flow: "render", state: "active", isDefault: true, volume: 0.5, muted: false },
    { id: "in", name: "Mic", flow: "capture", state: "active", isDefault: true, volume: 0.4, muted: false },
    { id: "other", name: "HDMI", flow: "render", state: "active", isDefault: false, volume: 0.3, muted: false },
  ],
  sessions: [],
  detail: "",
};

describe("audio state", () => {
  it("moves the device row of the default output and input", () => {
    const out = withDeviceVolume(snapshot, "out", 0.8);
    expect(out.outputVolume).toBe(0.8);
    expect(out.devices[0]?.volume).toBe(0.8);
    const mic = withDeviceVolume(snapshot, "in", 0.1);
    expect(mic.inputVolume).toBe(0.1);
    expect(mic.devices[1]?.volume).toBe(0.1);
  });

  it("leaves master levels alone for another device", () => {
    const next = withDeviceVolume(snapshot, "other", 0.9);
    expect(next.devices[2]?.volume).toBe(0.9);
    expect(next.outputVolume).toBe(0.5);
  });

  it("applies external volume and mute to the default device row", () => {
    const next = withMasterVolume(snapshot, { volume: 0.2, muted: true });
    expect(next.devices[0]).toMatchObject({ volume: 0.2, muted: true });
    expect(next.devices[2]).toMatchObject({ volume: 0.3, muted: false });
  });

  it("refreshes when the snapshot is missing, stale, or not polled", () => {
    const event = { volume: 0.6, muted: false };
    expect(needsAudioRefresh(null, event, true)).toBe(true);
    expect(needsAudioRefresh({ ...snapshot, defaultOutputId: null }, event, true)).toBe(true);
    expect(needsAudioRefresh(snapshot, event, false)).toBe(true);
    expect(needsAudioRefresh(snapshot, event, true)).toBe(false);
  });
});
