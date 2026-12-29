import type { AudioSnapshot, VolumeEvent } from "./types";

/** Apply a level to every place the snapshot reports that device. */
export function withDeviceVolume(current: AudioSnapshot, deviceId: string, volume: number): AudioSnapshot {
  return {
    ...current,
    outputVolume: deviceId === current.defaultOutputId ? volume : current.outputVolume,
    inputVolume: deviceId === current.defaultInputId ? volume : current.inputVolume,
    devices: current.devices.map((device) => (device.id === deviceId ? { ...device, volume } : device)),
  };
}

export function withMasterVolume(current: AudioSnapshot, event: VolumeEvent): AudioSnapshot {
  return {
    ...current,
    outputVolume: event.volume,
    outputMuted: event.muted,
    devices: current.devices.map((device) =>
      device.id === current.defaultOutputId ? { ...device, volume: event.volume, muted: event.muted } : device,
    ),
  };
}

/**
 * A volume event carries no device id. Windows that do not poll audio need a
 * fresh snapshot so their controls keep targeting the default output.
 */
export function needsAudioRefresh(current: AudioSnapshot | null, event: VolumeEvent, polls: boolean): boolean {
  if (!current) return true;
  if ((current.defaultOutputId == null) !== (event.volume == null)) return true;
  return !polls;
}
