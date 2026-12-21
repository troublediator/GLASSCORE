use std::sync::mpsc::{self, Sender};
use std::thread;
use std::time::Duration;

use serde::Serialize;
use windows::core::{Interface, PCWSTR, PWSTR};
use windows::Win32::Foundation::CloseHandle;
use windows::Win32::Media::Audio::Endpoints::{IAudioEndpointVolume, IAudioMeterInformation};
use windows::Win32::Media::Audio::{
    eCapture, eConsole, eRender, IAudioSessionControl, IAudioSessionControl2,
    IAudioSessionManager2, IMMDevice, IMMDeviceEnumerator, ISimpleAudioVolume, MMDeviceEnumerator,
    DEVICE_STATE, DEVICE_STATE_ACTIVE, DEVICE_STATE_DISABLED, DEVICE_STATE_NOTPRESENT,
    DEVICE_STATE_UNPLUGGED,
};
use windows::Win32::System::Com::{CoCreateInstance, CoInitializeEx, CoTaskMemFree, CLSCTX_ALL, COINIT_MULTITHREADED, STGM_READ};
use windows::Win32::System::Threading::{
    OpenProcess, QueryFullProcessImageNameW, PROCESS_NAME_WIN32, PROCESS_QUERY_LIMITED_INFORMATION,
};

use crate::pure::{bounded_id, finite_unit};
use crate::util::wide;

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct AudioDevice {
    pub id: String,
    pub name: String,
    pub flow: String,
    pub state: String,
    pub is_default: bool,
    pub volume: Option<f32>,
    pub muted: Option<bool>,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct AudioSession {
    pub id: String,
    pub name: String,
    pub volume: f32,
    pub muted: bool,
    pub pid: u32,
    pub system: bool,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct AudioSnapshot {
    pub output_volume: Option<f32>,
    pub output_muted: Option<bool>,
    pub input_volume: Option<f32>,
    pub input_muted: Option<bool>,
    pub default_output_id: Option<String>,
    pub default_input_id: Option<String>,
    pub devices: Vec<AudioDevice>,
    pub sessions: Vec<AudioSession>,
    pub detail: String,
}

impl AudioSnapshot {
    fn empty(detail: String) -> Self {
        Self {
            output_volume: None,
            output_muted: None,
            input_volume: None,
            input_muted: None,
            default_output_id: None,
            default_input_id: None,
            devices: Vec::new(),
            sessions: Vec::new(),
            detail,
        }
    }
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct AudioPeaks {
    pub output: Option<f32>,
    pub input: Option<f32>,
    pub detail: String,
}

#[derive(Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct VolumeEvent {
    pub volume: Option<f32>,
    pub muted: Option<bool>,
}

enum Cmd {
    Snapshot(Sender<AudioSnapshot>),
    Peaks(Sender<AudioPeaks>),
    Master(Sender<(Option<f32>, Option<bool>)>),
    SetVolume(String, f32, Sender<Result<(), String>>),
    SetMute(String, bool, Sender<Result<(), String>>),
    SetSessionVolume(String, f32, Sender<Result<(), String>>),
    SetSessionMute(String, bool, Sender<Result<(), String>>),
}

#[derive(Clone)]
pub struct AudioHandle {
    tx: Sender<Cmd>,
}

impl AudioHandle {
    pub fn spawn() -> Self {
        let (tx, rx) = mpsc::channel();
        thread::Builder::new()
            .name("glasscore-audio".into())
            .spawn(move || {
                ensure_com();
                while let Ok(cmd) = rx.recv() {
                    match cmd {
                        Cmd::Snapshot(reply) => {
                            let _ = reply.send(read_snapshot());
                        }
                        Cmd::Peaks(reply) => {
                            let _ = reply.send(read_peaks());
                        }
                        Cmd::Master(reply) => {
                            let _ = reply.send(read_master());
                        }
                        Cmd::SetVolume(id, volume, reply) => {
                            let _ = reply.send(set_endpoint_volume(&id, volume));
                        }
                        Cmd::SetMute(id, muted, reply) => {
                            let _ = reply.send(set_endpoint_mute(&id, muted));
                        }
                        Cmd::SetSessionVolume(id, volume, reply) => {
                            let _ = reply.send(set_session_volume(&id, volume));
                        }
                        Cmd::SetSessionMute(id, muted, reply) => {
                            let _ = reply.send(set_session_mute(&id, muted));
                        }
                    }
                }
            })
            .ok();
        Self { tx }
    }

    pub fn snapshot(&self) -> Result<AudioSnapshot, String> {
        self.call(|reply| Cmd::Snapshot(reply), "Audio")
    }

    pub fn peaks(&self) -> Result<AudioPeaks, String> {
        self.call(|reply| Cmd::Peaks(reply), "Audio")
    }

    pub fn master(&self) -> Result<(Option<f32>, Option<bool>), String> {
        self.call(|reply| Cmd::Master(reply), "Audio")
    }

    pub fn set_volume(&self, id: String, volume: f32) -> Result<(), String> {
        finite_unit(volume)?;
        bounded_id(&id, "audio device")?;
        self.call(|reply| Cmd::SetVolume(id, volume, reply), "Audio")?
    }

    pub fn set_mute(&self, id: String, muted: bool) -> Result<(), String> {
        bounded_id(&id, "audio device")?;
        self.call(|reply| Cmd::SetMute(id, muted, reply), "Audio")?
    }

    pub fn set_session_volume(&self, id: String, volume: f32) -> Result<(), String> {
        finite_unit(volume)?;
        bounded_id(&id, "audio session")?;
        self.call(|reply| Cmd::SetSessionVolume(id, volume, reply), "Audio")?
    }

    pub fn set_session_mute(&self, id: String, muted: bool) -> Result<(), String> {
        bounded_id(&id, "audio session")?;
        self.call(|reply| Cmd::SetSessionMute(id, muted, reply), "Audio")?
    }

    fn call<T: Send + 'static>(
        &self,
        make: impl FnOnce(Sender<T>) -> Cmd,
        label: &str,
    ) -> Result<T, String> {
        let (tx, rx) = mpsc::channel();
        self.tx
            .send(make(tx))
            .map_err(|_| format!("{label} service stopped."))?;
        rx.recv_timeout(Duration::from_secs(4))
            .map_err(|_| format!("{label} did not respond in time."))
    }
}

pub fn probe() -> AudioSnapshot {
    ensure_com();
    read_snapshot()
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct MasterVolume {
    pub command: String,
    pub available: bool,
    pub volume: Option<f32>,
    pub muted: Option<bool>,
    pub device_id: Option<String>,
    pub detail: String,
}

pub fn get_volume() -> MasterVolume {
    ensure_com();
    let snap = read_snapshot();
    let available = snap.output_volume.is_some();
    MasterVolume {
        command: "get_volume".into(),
        available,
        volume: snap.output_volume,
        muted: snap.output_muted,
        device_id: snap.default_output_id,
        detail: if available {
            String::new()
        } else if snap.detail.is_empty() {
            "No default playback device is available.".into()
        } else {
            snap.detail
        },
    }
}

pub fn set_volume_and_read(volume: f32) -> MasterVolume {
    ensure_com();
    if let Err(err) = finite_unit(volume) {
        return MasterVolume {
            command: "get_volume".into(),
            available: false,
            volume: None,
            muted: None,
            device_id: None,
            detail: err,
        };
    }
    let before = read_snapshot();
    let Some(id) = before.default_output_id.clone() else {
        return MasterVolume {
            command: "get_volume".into(),
            available: false,
            volume: None,
            muted: None,
            device_id: None,
            detail: if before.detail.is_empty() {
                "No default playback device is available.".into()
            } else {
                before.detail
            },
        };
    };
    if let Err(err) = set_endpoint_volume(&id, volume) {
        return MasterVolume {
            command: "get_volume".into(),
            available: false,
            volume: None,
            muted: None,
            device_id: Some(id),
            detail: err,
        };
    }
    let after = get_volume();
    MasterVolume {
        detail: format!("Requested {volume:.3}. get_volume read the endpoint again."),
        ..after
    }
}

fn ensure_com() {
    unsafe {
        let _ = CoInitializeEx(None, COINIT_MULTITHREADED);
    }
}

fn read_snapshot() -> AudioSnapshot {
    let enumerator = match enumerator() {
        Ok(value) => value,
        Err(err) => return AudioSnapshot::empty(err),
    };
    let mut notes = Vec::new();
    let default_output = match default_id(&enumerator, eRender) {
        Ok(id) => Some(id),
        Err(err) => {
            notes.push(err);
            None
        }
    };
    let default_input = match default_id(&enumerator, eCapture) {
        Ok(id) => Some(id),
        Err(err) => {
            notes.push(err);
            None
        }
    };
    let (output_volume, output_muted) = default_output
        .as_deref()
        .and_then(|id| endpoint_volume(&enumerator, id).ok())
        .map(|(volume, muted)| (Some(volume), Some(muted)))
        .unwrap_or((None, None));
    let (input_volume, input_muted) = default_input
        .as_deref()
        .and_then(|id| endpoint_volume(&enumerator, id).ok())
        .map(|(volume, muted)| (Some(volume), Some(muted)))
        .unwrap_or((None, None));
    let mut devices = Vec::new();
    match list_devices(&enumerator, eRender, "render", default_output.as_deref()) {
        Ok(list) => devices.extend(list),
        Err(err) => notes.push(err),
    }
    match list_devices(&enumerator, eCapture, "capture", default_input.as_deref()) {
        Ok(list) => devices.extend(list),
        Err(err) => notes.push(err),
    }
    let sessions = if let Some(id) = default_output.as_deref() {
        match read_sessions(&enumerator, id) {
            Ok(list) => list,
            Err(err) => {
                notes.push(format!("Per-app volume is unavailable: {err}"));
                Vec::new()
            }
        }
    } else {
        Vec::new()
    };
    AudioSnapshot {
        output_volume,
        output_muted,
        input_volume,
        input_muted,
        default_output_id: default_output,
        default_input_id: default_input,
        devices,
        sessions,
        detail: notes.join(" "),
    }
}

fn read_peaks() -> AudioPeaks {
    let enumerator = match enumerator() {
        Ok(value) => value,
        Err(err) => {
            return AudioPeaks {
                output: None,
                input: None,
                detail: err,
            }
        }
    };
    let output = default_id(&enumerator, eRender)
        .ok()
        .and_then(|id| peak(&enumerator, &id).ok());
    let input = default_id(&enumerator, eCapture)
        .ok()
        .and_then(|id| peak(&enumerator, &id).ok());
    AudioPeaks {
        output,
        input,
        detail: String::new(),
    }
}

fn read_master() -> (Option<f32>, Option<bool>) {
    let Ok(enumerator) = enumerator() else {
        return (None, None);
    };
    let Ok(id) = default_id(&enumerator, eRender) else {
        return (None, None);
    };
    endpoint_volume(&enumerator, &id)
        .map(|(volume, muted)| (Some(volume), Some(muted)))
        .unwrap_or((None, None))
}

fn set_endpoint_volume(id: &str, volume: f32) -> Result<(), String> {
    let enumerator = enumerator()?;
    let device = device_by_id(&enumerator, id)?;
    let endpoint = volume_control(&device)?;
    unsafe { endpoint.SetMasterVolumeLevelScalar(volume, std::ptr::null()) }
        .map_err(|err| format!("Could not set volume: {err}"))
}

fn set_endpoint_mute(id: &str, muted: bool) -> Result<(), String> {
    let enumerator = enumerator()?;
    let device = device_by_id(&enumerator, id)?;
    let endpoint = volume_control(&device)?;
    unsafe { endpoint.SetMute(muted, std::ptr::null()) }
        .map_err(|err| format!("Could not change mute: {err}"))
}

fn set_session_volume(id: &str, volume: f32) -> Result<(), String> {
    let (simple, _) = find_session(id)?;
    unsafe { simple.SetMasterVolume(volume, std::ptr::null()) }
        .map_err(|err| format!("Could not set the app volume: {err}"))
}

fn set_session_mute(id: &str, muted: bool) -> Result<(), String> {
    let (simple, _) = find_session(id)?;
    unsafe { simple.SetMute(muted, std::ptr::null()) }
        .map_err(|err| format!("Could not mute that app: {err}"))
}

fn find_session(id: &str) -> Result<(ISimpleAudioVolume, bool), String> {
    let enumerator = enumerator()?;
    let output = default_id(&enumerator, eRender)?;
    let device = device_by_id(&enumerator, &output)?;
    let manager: IAudioSessionManager2 = activate(&device)?;
    let sessions = unsafe { manager.GetSessionEnumerator() }
        .map_err(|err| format!("Could not list audio sessions: {err}"))?;
    let count = unsafe { sessions.GetCount() }.map_err(|err| err.to_string())?;
    for index in 0..count {
        let Ok(control) = (unsafe { sessions.GetSession(index) }) else {
            continue;
        };
        let Ok(simple) = control.cast::<ISimpleAudioVolume>() else {
            continue;
        };
        let session_id = session_id(&control, index);
        if session_id == id {
            return Ok((simple, false));
        }
    }
    Err("That audio session is no longer playing.".into())
}

fn enumerator() -> Result<IMMDeviceEnumerator, String> {
    unsafe { CoCreateInstance(std::ptr::from_ref(&MMDeviceEnumerator), None, CLSCTX_ALL) }
        .map_err(|err| format!("Core Audio is unavailable: {err}"))
}

fn default_id(
    enumerator: &IMMDeviceEnumerator,
    flow: windows::Win32::Media::Audio::EDataFlow,
) -> Result<String, String> {
    let device = unsafe { enumerator.GetDefaultAudioEndpoint(flow, eConsole) }.map_err(|err| {
        if flow == eRender {
            format!("No default playback device is available: {err}")
        } else {
            format!("No default recording device is available: {err}")
        }
    })?;
    device_id(&device)
}

fn list_devices(
    enumerator: &IMMDeviceEnumerator,
    flow: windows::Win32::Media::Audio::EDataFlow,
    flow_name: &str,
    default: Option<&str>,
) -> Result<Vec<AudioDevice>, String> {
    let collection = unsafe { enumerator.EnumAudioEndpoints(flow, DEVICE_STATE(15)) }
        .map_err(|err| format!("Could not list {flow_name} devices: {err}"))?;
    let count = unsafe { collection.GetCount() }.map_err(|err| err.to_string())?;
    let mut devices = Vec::new();
    for index in 0..count {
        let Ok(device) = (unsafe { collection.Item(index) }) else {
            continue;
        };
        let Ok(id) = device_id(&device) else {
            continue;
        };
        let state = unsafe { device.GetState() }
            .map(state_name)
            .unwrap_or("unknown");
        let active = state == "active";
        let (volume, muted) = if active {
            endpoint_volume(enumerator, &id)
                .map(|(volume, muted)| (Some(volume), Some(muted)))
                .unwrap_or((None, None))
        } else {
            (None, None)
        };
        devices.push(AudioDevice {
            name: friendly_name(&device).unwrap_or_else(|| "Audio device".into()),
            flow: flow_name.into(),
            state: state.into(),
            is_default: default == Some(id.as_str()),
            volume,
            muted,
            id,
        });
    }
    Ok(devices)
}

fn read_sessions(enumerator: &IMMDeviceEnumerator, id: &str) -> Result<Vec<AudioSession>, String> {
    let device = device_by_id(enumerator, id)?;
    let manager: IAudioSessionManager2 = activate(&device)?;
    let sessions = unsafe { manager.GetSessionEnumerator() }
        .map_err(|err| err.to_string())?;
    let count = unsafe { sessions.GetCount() }.map_err(|err| err.to_string())?;
    let mut list = Vec::new();
    for index in 0..count {
        let Ok(control) = (unsafe { sessions.GetSession(index) }) else {
            continue;
        };
        let Ok(simple) = control.cast::<ISimpleAudioVolume>() else {
            continue;
        };
        let pid = control
            .cast::<IAudioSessionControl2>()
            .and_then(|control| unsafe { control.GetProcessId() })
            .unwrap_or(0);
        let system = pid == 0;
        let volume = unsafe { simple.GetMasterVolume() }
            .unwrap_or(0.0)
            .clamp(0.0, 1.0);
        let muted = unsafe { simple.GetMute() }
            .map(|value| value.as_bool())
            .unwrap_or(false);
        let name = process_name(pid).unwrap_or_else(|| {
            if system {
                "System sounds".into()
            } else {
                display_name(&control).unwrap_or_else(|| format!("Process {pid}"))
            }
        });
        list.push(AudioSession {
            id: session_id(&control, index),
            name,
            volume,
            muted,
            pid,
            system,
        });
    }
    Ok(list)
}

fn session_id(control: &IAudioSessionControl, index: i32) -> String {
    if let Ok(control2) = control.cast::<IAudioSessionControl2>() {
        if let Ok(value) = unsafe { control2.GetSessionInstanceIdentifier() } {
            let text = take_pwstr(value);
            if !text.is_empty() && text.len() <= 500 {
                return text;
            }
        }
    }
    format!("session:{index}")
}

fn endpoint_volume(enumerator: &IMMDeviceEnumerator, id: &str) -> Result<(f32, bool), String> {
    let device = device_by_id(enumerator, id)?;
    let endpoint = volume_control(&device)?;
    let volume = unsafe { endpoint.GetMasterVolumeLevelScalar() }
        .map_err(|err| err.to_string())?
        .clamp(0.0, 1.0);
    let muted = unsafe { endpoint.GetMute() }
        .map(|value| value.as_bool())
        .unwrap_or(false);
    Ok((volume, muted))
}

fn peak(enumerator: &IMMDeviceEnumerator, id: &str) -> Result<f32, String> {
    let device = device_by_id(enumerator, id)?;
    let meter: IAudioMeterInformation = activate(&device)?;
    let value = unsafe { meter.GetPeakValue() }.map_err(|err| err.to_string())?;
    Ok(value.clamp(0.0, 1.0))
}

fn volume_control(device: &IMMDevice) -> Result<IAudioEndpointVolume, String> {
    activate(device)
}

fn activate<T: Interface>(device: &IMMDevice) -> Result<T, String> {
    unsafe { device.Activate(CLSCTX_ALL, None) }.map_err(|err| err.to_string())
}

fn device_by_id(enumerator: &IMMDeviceEnumerator, id: &str) -> Result<IMMDevice, String> {
    let wide = wide(id);
    unsafe { enumerator.GetDevice(PCWSTR(wide.as_ptr())) }
        .map_err(|err| format!("That audio device is no longer available: {err}"))
}

fn device_id(device: &IMMDevice) -> Result<String, String> {
    let value = unsafe { device.GetId() }.map_err(|err| err.to_string())?;
    Ok(take_pwstr(value))
}

fn friendly_name(device: &IMMDevice) -> Option<String> {
    unsafe {
        let store = device.OpenPropertyStore(STGM_READ).ok()?;
        let key = windows::Win32::Devices::FunctionDiscovery::PKEY_Device_FriendlyName;
        let value = store.GetValue(std::ptr::from_ref(&key)).ok()?;
        let text = windows::Win32::System::Com::StructuredStorage::PropVariantToStringAlloc(std::ptr::from_ref(&value)).ok()?;
        let name = text.to_string().ok()?;
        CoTaskMemFree(Some(text.0 as *const _));
        if name.trim().is_empty() {
            None
        } else {
            Some(name)
        }
    }
}

fn display_name(control: &IAudioSessionControl) -> Option<String> {
    let value = unsafe { control.GetDisplayName() }.ok()?;
    let name = take_pwstr(value);
    if name.trim().is_empty() {
        None
    } else {
        Some(name)
    }
}

fn process_name(pid: u32) -> Option<String> {
    if pid == 0 {
        return None;
    }
    unsafe {
        let handle = OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, false, pid).ok()?;
        let mut buffer = [0u16; 520];
        let mut length = buffer.len() as u32;
        let result = QueryFullProcessImageNameW(
            handle,
            PROCESS_NAME_WIN32,
            PWSTR(buffer.as_mut_ptr()),
            &mut length,
        );
        let _ = CloseHandle(handle);
        result.ok()?;
        let path = String::from_utf16_lossy(&buffer[..length as usize]);
        path.rsplit(['\\', '/']).next().map(str::to_string)
    }
}

fn state_name(state: DEVICE_STATE) -> &'static str {
    let state = state.0;
    if state & DEVICE_STATE_ACTIVE.0 != 0 {
        "active"
    } else if state & DEVICE_STATE_DISABLED.0 != 0 {
        "disabled"
    } else if state & DEVICE_STATE_NOTPRESENT.0 != 0 {
        "notPresent"
    } else if state & DEVICE_STATE_UNPLUGGED.0 != 0 {
        "unplugged"
    } else {
        "unknown"
    }
}

fn take_pwstr(value: PWSTR) -> String {
    unsafe {
        if value.0.is_null() {
            return String::new();
        }
        let text = value.to_string().unwrap_or_default();
        CoTaskMemFree(Some(value.0 as *const _));
        text
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn audio_probe_reports_real_ranges() {
        let snapshot = probe();
        if let Some(volume) = snapshot.output_volume {
            assert!((0.0..=1.0).contains(&volume));
        }
        if let Some(volume) = snapshot.input_volume {
            assert!((0.0..=1.0).contains(&volume));
        }
        for device in &snapshot.devices {
            assert!(!device.id.is_empty());
            if let Some(volume) = device.volume {
                assert!((0.0..=1.0).contains(&volume));
            }
        }
        for session in &snapshot.sessions {
            assert!((0.0..=1.0).contains(&session.volume));
            assert!(!session.id.is_empty());
        }
    }
}
