use std::sync::atomic::{AtomicBool, Ordering};
use std::time::Duration;

use serde::Serialize;
use serde_json::Value;
use windows::Win32::Devices::Display::{
    DestroyPhysicalMonitors, GetMonitorBrightness, GetNumberOfPhysicalMonitorsFromHMONITOR,
    GetPhysicalMonitorsFromHMONITOR, SetMonitorBrightness, PHYSICAL_MONITOR,
};
use windows::Win32::Foundation::{LPARAM, RECT};
use windows::Win32::Graphics::Gdi::{
    EnumDisplayDevicesW, EnumDisplayMonitors, GetMonitorInfoW, HDC, HMONITOR, MONITORINFO,
    MONITORINFOEXW,
};
use windows::core::PCWSTR;

use crate::pure::{bounded_id, map_percent_to_range, range_to_percent};
use crate::util::{powershell, utf16_buf, wide, with_timeout};

static DDC_STOPPED: AtomicBool = AtomicBool::new(false);
// Commands run off the main thread; monitors handle one request at a time.
static DDC_LOCK: std::sync::Mutex<()> = std::sync::Mutex::new(());

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct MonitorInfo {
    pub id: String,
    pub name: String,
    pub adapter: String,
    pub source: String,
    pub supported: bool,
    pub percent: Option<u32>,
    pub min: Option<u32>,
    pub max: Option<u32>,
    pub detail: String,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct BrightnessReport {
    pub monitors: Vec<MonitorInfo>,
    pub detail: String,
}

struct GdiDisplay {
    raw: usize,
    device: String,
    friendly: String,
}

pub fn recheck() -> BrightnessReport {
    let _guard = crate::util::lock(&DDC_LOCK);
    DDC_STOPPED.store(false, Ordering::Relaxed);
    list_locked()
}

pub fn list_monitors() -> BrightnessReport {
    let _guard = crate::util::lock(&DDC_LOCK);
    list_locked()
}

fn list_locked() -> BrightnessReport {
    let displays = match enumerate_displays() {
        Ok(displays) => displays,
        Err(err) => {
            return BrightnessReport {
                monitors: Vec::new(),
                detail: err,
            }
        }
    };
    let mut monitors = Vec::new();
    let mut used_wmi = Vec::new();
    let wmi = wmi_brightness();
    for display in &displays {
        if DDC_STOPPED.load(Ordering::Relaxed) {
            monitors.push(unsupported_display(display, "Direct brightness queries were stopped after a display stopped responding."));
            continue;
        }
        let raw = display.raw;
        match with_timeout(Duration::from_millis(1200), move || unsafe { query_ddc(raw) }) {
            Ok(Ok((min, current, max, desc))) => {
                let percent = range_to_percent(current, min, max);
                let name = if desc.is_empty() { display.friendly.clone() } else { desc };
                monitors.push(MonitorInfo {
                    id: format!("ddc:{}", display.device),
                    name,
                    adapter: display.device.clone(),
                    source: "DDC/CI".into(),
                    supported: max > min,
                    percent: Some(percent),
                    min: Some(min),
                    max: Some(max),
                    detail: "Brightness is controlled with DDC/CI.".into(),
                });
            }
            Ok(Err(err)) => {
                monitors.push(unsupported_display(
                    display,
                    "This display does not accept DDC/CI brightness.",
                ));
                let _ = err;
            }
            Err(_) => {
                DDC_STOPPED.store(true, Ordering::Relaxed);
                monitors.push(unsupported_display(
                    display,
                    "This display stopped responding to DDC/CI. GLASSCORE stopped further direct monitor commands for this session.",
                ));
            }
        }
    }
    for (index, (name, percent)) in wmi.iter().enumerate() {
        let already = monitors.iter().any(|monitor| monitor.supported && monitor_matches_wmi(monitor, name));
        if already {
            used_wmi.push(index);
            continue;
        }
        if let Some(monitor) = monitors.iter_mut().find(|monitor| !monitor.supported && monitor.source != "internal panel") {
            monitor.id = format!("wmi:{index}");
            monitor.source = "internal panel".into();
            monitor.supported = true;
            monitor.percent = Some(*percent);
            monitor.min = Some(0);
            monitor.max = Some(100);
            monitor.detail = "Brightness comes from the Windows internal-panel interface.".into();
            if monitor.name.is_empty() {
                monitor.name = name.clone();
            }
            used_wmi.push(index);
        }
    }
    for (index, (name, percent)) in wmi.iter().enumerate() {
        if used_wmi.contains(&index) {
            continue;
        }
        monitors.push(MonitorInfo {
            id: format!("wmi:{index}"),
            name: name.clone(),
            adapter: name.clone(),
            source: "internal panel".into(),
            supported: true,
            percent: Some(*percent),
            min: Some(0),
            max: Some(100),
            detail: "Brightness comes from the Windows internal-panel interface.".into(),
        });
    }
    let detail = if monitors.is_empty() {
        "Windows did not report any displays.".into()
    } else if monitors.iter().all(|monitor| !monitor.supported) {
        "No display accepted brightness control. External monitors need DDC/CI. Laptop panels need the Windows brightness class.".into()
    } else {
        String::new()
    };
    BrightnessReport { monitors, detail }
}

pub fn set_brightness(id: &str, percent: u32) -> Result<BrightnessReport, String> {
    let _guard = crate::util::lock(&DDC_LOCK);
    bounded_id(id, "display")?;
    if percent > 100 {
        return Err("Brightness must be from 0 to 100.".into());
    }
    if let Some(index) = id.strip_prefix("wmi:") {
        let index: usize = index
            .parse()
            .map_err(|_| "That display id is not valid.".to_string())?;
        if index > 16 {
            return Err("That display id is not valid.".into());
        }
        set_wmi(index, percent)?;
        return Ok(list_locked());
    }
    let Some(device) = id.strip_prefix("ddc:") else {
        return Err("That display id is not valid.".into());
    };
    if DDC_STOPPED.load(Ordering::Relaxed) {
        return Err("Direct monitor commands were stopped after a display stopped responding.".into());
    }
    let displays = enumerate_displays()?;
    let display = displays
        .into_iter()
        .find(|display| display.device == device)
        .ok_or_else(|| "That display is no longer connected.".to_string())?;
    let raw = display.raw;
    let result = with_timeout(Duration::from_millis(1500), move || unsafe { set_ddc(raw, percent) });
    match result {
        Ok(Ok(())) => Ok(list_locked()),
        Ok(Err(err)) => Err(err),
        Err(_) => {
            DDC_STOPPED.store(true, Ordering::Relaxed);
            Err("The display stopped responding while changing brightness. Further direct commands were stopped.".into())
        }
    }
}

fn unsupported_display(display: &GdiDisplay, detail: &str) -> MonitorInfo {
    MonitorInfo {
        id: format!("display:{}", display.device),
        name: display.friendly.clone(),
        adapter: display.device.clone(),
        source: "none".into(),
        supported: false,
        percent: None,
        min: None,
        max: None,
        detail: detail.into(),
    }
}

fn monitor_matches_wmi(monitor: &MonitorInfo, wmi_name: &str) -> bool {
    let left = monitor.name.to_ascii_lowercase();
    let right = wmi_name.to_ascii_lowercase();
    !left.is_empty() && (right.contains(&left) || left.contains(&right))
}

fn enumerate_displays() -> Result<Vec<GdiDisplay>, String> {
    let mut handles = Vec::new();
    let ok = unsafe {
        EnumDisplayMonitors(
            None,
            None,
            Some(enum_proc),
            LPARAM(&mut handles as *mut Vec<HMONITOR> as isize),
        )
    };
    if !ok.as_bool() {
        return Err("Could not list displays.".into());
    }
    let mut displays = Vec::new();
    for handle in handles {
        let mut info: MONITORINFOEXW = unsafe { std::mem::zeroed() };
        info.monitorInfo.cbSize = std::mem::size_of::<MONITORINFOEXW>() as u32;
        let ok = unsafe { GetMonitorInfoW(handle, &mut info as *mut MONITORINFOEXW as *mut MONITORINFO) };
        if !ok.as_bool() {
            continue;
        }
        let device = utf16_buf(&info.szDevice);
        if device.is_empty() {
            continue;
        }
        displays.push(GdiDisplay {
            raw: handle.0 as usize,
            friendly: friendly_device(&device).unwrap_or_else(|| device.clone()),
            device,
        });
    }
    Ok(displays)
}

unsafe extern "system" fn enum_proc(
    monitor: HMONITOR,
    _hdc: HDC,
    _rect: *mut RECT,
    data: LPARAM,
) -> windows::core::BOOL {
    let list = &mut *(data.0 as *mut Vec<HMONITOR>);
    list.push(monitor);
    windows::core::BOOL(1)
}

fn friendly_device(device: &str) -> Option<String> {
    unsafe {
        let wide_name = wide(device);
        let mut info: windows::Win32::Graphics::Gdi::DISPLAY_DEVICEW = std::mem::zeroed();
        info.cb = std::mem::size_of::<windows::Win32::Graphics::Gdi::DISPLAY_DEVICEW>() as u32;
        let ok = EnumDisplayDevicesW(PCWSTR(wide_name.as_ptr()), 0, &mut info, 0);
        if !ok.as_bool() {
            return None;
        }
        let name = utf16_buf(&info.DeviceString);
        if name.is_empty() { None } else { Some(name) }
    }
}

unsafe fn query_ddc(raw: usize) -> Result<(u32, u32, u32, String), String> {
    let monitor = HMONITOR(raw as *mut _);
    let mut count = 0u32;
    GetNumberOfPhysicalMonitorsFromHMONITOR(monitor, &mut count)
        .map_err(|err| format!("No physical monitor handle: {err}"))?;
    if count == 0 {
        return Err("Windows did not expose a physical monitor.".into());
    }
    let mut monitors = vec![PHYSICAL_MONITOR::default(); count as usize];
    GetPhysicalMonitorsFromHMONITOR(monitor, &mut monitors)
        .map_err(|err| format!("Could not open the physical monitor: {err}"))?;
    let description_units = monitors[0].szPhysicalMonitorDescription;
    let description = utf16_buf(&description_units);
    let handle = monitors[0].hPhysicalMonitor;
    let mut min = 0u32;
    let mut current = 0u32;
    let mut max = 0u32;
    let read = GetMonitorBrightness(handle, &mut min, &mut current, &mut max);
    let _ = DestroyPhysicalMonitors(&monitors);
    if read == 0 {
        return Err("DDC/CI brightness is not supported.".into());
    }
    Ok((min, current, max, description))
}

unsafe fn set_ddc(raw: usize, percent: u32) -> Result<(), String> {
    let (min, _current, max, _) = query_ddc(raw)?;
    let monitor = HMONITOR(raw as *mut _);
    let mut count = 0u32;
    GetNumberOfPhysicalMonitorsFromHMONITOR(monitor, &mut count).map_err(|err| err.to_string())?;
    if count == 0 {
        return Err("Windows did not expose a physical monitor.".into());
    }
    let mut monitors = vec![PHYSICAL_MONITOR::default(); count as usize];
    GetPhysicalMonitorsFromHMONITOR(monitor, &mut monitors).map_err(|err| err.to_string())?;
    let value = map_percent_to_range(percent, min, max);
    let handle = monitors[0].hPhysicalMonitor;
    let result = SetMonitorBrightness(handle, value);
    let _ = DestroyPhysicalMonitors(&monitors);
    if result == 0 {
        return Err("The display rejected the brightness change.".into());
    }
    Ok(())
}

fn wmi_brightness() -> Vec<(String, u32)> {
    let script = r#"
$ErrorActionPreference = 'Stop'
$rows = @(Get-CimInstance -Namespace root/WMI -ClassName WmiMonitorBrightness -ErrorAction Stop | Select-Object InstanceName, CurrentBrightness)
if ($rows.Count -eq 0) { '[]' } else { $rows | ConvertTo-Json -Compress }
"#;
    let Ok(text) = powershell(script, Duration::from_secs(4)) else {
        return Vec::new();
    };
    parse_wmi(&text)
}

fn set_wmi(index: usize, percent: u32) -> Result<(), String> {
    let script = format!(
        r#"
$ErrorActionPreference = 'Stop'
$methods = @(Get-CimInstance -Namespace root/WMI -ClassName WmiMonitorBrightnessMethods -ErrorAction Stop)
if ($methods.Count -le {index}) {{ throw 'That internal panel is not available.' }}
Invoke-CimMethod -InputObject $methods[{index}] -MethodName WmiSetBrightness -Arguments @{{ Timeout = 1; Brightness = {percent} }} | Out-Null
"#
    );
    powershell(&script, Duration::from_secs(6)).map(|_| ())
}

fn parse_wmi(text: &str) -> Vec<(String, u32)> {
    let value: Value = match serde_json::from_str(text.trim()) {
        Ok(value) => value,
        Err(_) => return Vec::new(),
    };
    let rows = if let Some(array) = value.as_array() {
        array.clone()
    } else if value.is_object() {
        vec![value]
    } else {
        return Vec::new();
    };
    rows.into_iter()
        .filter_map(|row| {
            let name = row.get("InstanceName").and_then(Value::as_str).unwrap_or("Internal panel").to_string();
            let percent = row.get("CurrentBrightness").and_then(Value::as_u64)?;
            if percent > 100 {
                return None;
            }
            let percent = percent as u32;
            Some((name, percent))
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn wmi_rows_outside_range_are_dropped() {
        let rows = parse_wmi(
            r#"[{"InstanceName":"a","CurrentBrightness":40},{"InstanceName":"b","CurrentBrightness":4294967300}]"#,
        );
        assert_eq!(rows, vec![("a".to_string(), 40)]);
        assert_eq!(parse_wmi(r#"{"CurrentBrightness":7}"#).len(), 1);
        assert!(parse_wmi("garbage").is_empty());
    }

    #[test]
    fn invalid_brightness_requests_are_rejected() {
        assert!(set_brightness("wmi:0", 101).is_err());
        assert!(set_brightness("wmi:x", 50).is_err());
        assert!(set_brightness("other:1", 50).is_err());
    }

    #[test]
    fn brightness_report_is_honest() {
        let report = list_monitors();
        assert!(report.monitors.len() < 32);
        for monitor in &report.monitors {
            if let Some(percent) = monitor.percent {
                assert!(percent <= 100);
            }
            if monitor.supported {
                assert!(monitor.percent.is_some());
            }
        }
    }
}
