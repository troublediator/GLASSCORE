use std::time::{Duration, Instant};

use serde::Serialize;
use serde_json::Value;
use sysinfo::{Networks, ProcessesToUpdate, System};
use windows::Win32::System::Performance::{
    PdhAddEnglishCounterW, PdhCloseQuery, PdhCollectQueryData, PdhGetFormattedCounterArrayW,
    PdhOpenQueryW, PDH_FMT_COUNTERVALUE_ITEM_W, PDH_FMT_DOUBLE, PDH_HCOUNTER, PDH_HQUERY,
};
use windows::core::PCWSTR;

use crate::logutil::now_ms;
use crate::pure::is_3d_engine;
use crate::util::powershell;

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct TempReading {
    pub name: String,
    pub celsius: f32,
    pub source: String,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ProcUsage {
    pub name: String,
    pub cpu_percent: f32,
    pub memory: u64,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct PerfSample {
    pub cpu_percent: f32,
    pub ram_used: u64,
    pub ram_total: u64,
    pub gpu_percent: Option<f32>,
    pub gpu_detail: String,
    pub net_down_bps: f64,
    pub net_up_bps: f64,
    pub temperatures: Vec<TempReading>,
    pub temps_detail: String,
    pub temps_checked: bool,
    pub processes: Vec<ProcUsage>,
    pub sampled_at_ms: u64,
}

const TEMPS_TTL: Duration = Duration::from_secs(30);
const GPU_COUNTER: &str = r"\GPU Engine(*)\Utilization Percentage";

pub struct PerfState {
    sys: System,
    nets: Networks,
    primed: bool,
    last_net: Instant,
    gpu: GpuQuery,
    temps: Option<(Instant, Vec<TempReading>, String)>,
}

impl PerfState {
    pub fn new() -> Self {
        let mut sys = System::new();
        sys.refresh_cpu_usage();
        sys.refresh_memory();
        Self {
            sys,
            nets: Networks::new_with_refreshed_list(),
            primed: false,
            last_net: Instant::now(),
            gpu: GpuQuery::new(),
            temps: None,
        }
    }

    pub fn sample(&mut self, processes: bool, temps: bool) -> PerfSample {
        if !self.primed {
            std::thread::sleep(Duration::from_millis(220));
            self.primed = true;
        }
        let elapsed = self.last_net.elapsed().as_secs_f64().max(0.05);
        self.last_net = Instant::now();
        self.sys.refresh_cpu_usage();
        self.sys.refresh_memory();
        self.nets.refresh(false);
        let mut down = 0u64;
        let mut up = 0u64;
        for data in self.nets.values() {
            down = down.saturating_add(data.received());
            up = up.saturating_add(data.transmitted());
        }
        let cpu = self.sys.global_cpu_usage().clamp(0.0, 100.0);
        let ram_total = self.sys.total_memory();
        let ram_used = self.sys.used_memory().min(ram_total);
        let process_list = if processes { top_processes(&mut self.sys) } else { Vec::new() };
        let (gpu_percent, gpu_detail) = self.gpu.read();
        let (temperatures, temps_detail, temps_checked) = if temps {
            // Each probe starts PowerShell, so reuse the reading between samples.
            let stale = self
                .temps
                .as_ref()
                .map_or(true, |(at, _, _)| at.elapsed() >= TEMPS_TTL);
            if stale {
                let (list, detail) = temperatures();
                self.temps = Some((Instant::now(), list, detail));
            }
            let (list, detail) = self
                .temps
                .as_ref()
                .map(|(_, list, detail)| (list.clone(), detail.clone()))
                .unwrap_or_default();
            (list, detail, true)
        } else {
            (Vec::new(), String::new(), false)
        };
        PerfSample {
            cpu_percent: cpu,
            ram_used,
            ram_total,
            gpu_percent,
            gpu_detail,
            net_down_bps: down as f64 / elapsed,
            net_up_bps: up as f64 / elapsed,
            temperatures,
            temps_detail,
            temps_checked,
            processes: process_list,
            sampled_at_ms: now_ms(),
        }
    }
}

impl Default for PerfState {
    fn default() -> Self {
        Self::new()
    }
}

pub fn os_version() -> String {
    System::long_os_version().unwrap_or_else(|| "Windows".into())
}

pub fn probe() -> PerfSample {
    let mut state = PerfState::new();
    // Rate counters need two collections before they report a value.
    let _ = state.gpu.read();
    state.sample(false, true)
}

/// sysinfo reports per-core percent; scale it to the share of the whole machine.
fn machine_percent(per_core: f32, cores: usize) -> f32 {
    if !per_core.is_finite() {
        return 0.0;
    }
    (per_core / cores.max(1) as f32).clamp(0.0, 100.0)
}

fn top_processes(sys: &mut System) -> Vec<ProcUsage> {
    sys.refresh_processes(ProcessesToUpdate::All, true);
    let cores = sys.cpus().len();
    let mut rows: Vec<ProcUsage> = sys
        .processes()
        .values()
        .map(|process| ProcUsage {
            name: process.name().to_string_lossy().into_owned(),
            cpu_percent: machine_percent(process.cpu_usage(), cores),
            memory: process.memory(),
        })
        .filter(|process| process.cpu_percent > 0.05)
        .collect();
    rows.sort_by(|left, right| {
        right
            .cpu_percent
            .partial_cmp(&left.cpu_percent)
            .unwrap_or(std::cmp::Ordering::Equal)
    });
    rows.truncate(5);
    rows
}

fn temperatures() -> (Vec<TempReading>, String) {
    let script = r#"
$ErrorActionPreference = 'Stop'
$rows = @(Get-CimInstance -Namespace root/wmi -ClassName MSAcpi_ThermalZoneTemperature -ErrorAction Stop | Select-Object InstanceName, CurrentTemperature)
if ($rows.Count -eq 0) { '[]' } else { $rows | ConvertTo-Json -Compress }
"#;
    let text = match powershell(script, Duration::from_secs(4)) {
        Ok(text) => text,
        Err(err) => {
            let brief = err
                .lines()
                .next()
                .unwrap_or(err.as_str())
                .split(" : ")
                .last()
                .unwrap_or("not supported")
                .trim();
            return (
                Vec::new(),
                format!("No ACPI thermal zone responded ({brief})."),
            )
        }
    };
    let value: Value = match serde_json::from_str(text.trim()) {
        Ok(value) => value,
        Err(_) => return (Vec::new(), "Windows returned no thermal-zone data.".into()),
    };
    let rows = if let Some(array) = value.as_array() {
        array.clone()
    } else if value.is_object() {
        vec![value]
    } else {
        Vec::new()
    };
    let readings: Vec<TempReading> = rows
        .into_iter()
        .filter_map(|row| {
            let raw = row.get("CurrentTemperature")?.as_f64()?;
            let celsius = (raw / 10.0) - 273.15;
            if !(5.0..=120.0).contains(&celsius) {
                return None;
            }
            let name = row
                .get("InstanceName")
                .and_then(Value::as_str)
                .unwrap_or("Thermal zone")
                .to_string();
            Some(TempReading {
                name,
                celsius: ((celsius * 10.0).round() / 10.0) as f32,
                source: "ACPI thermal zone".into(),
            })
        })
        .collect();
    if readings.is_empty() {
        (
            readings,
            "Windows did not report a plausible ACPI temperature. GLASSCORE does not install a sensor driver.".into(),
        )
    } else {
        (readings, String::new())
    }
}

struct GpuQuery {
    query: Option<PDH_HQUERY>,
    counter: PDH_HCOUNTER,
    primed: bool,
    error: Option<String>,
    retry_at: Instant,
}

impl GpuQuery {
    fn new() -> Self {
        Self {
            query: None,
            counter: PDH_HCOUNTER::default(),
            primed: false,
            error: None,
            retry_at: Instant::now(),
        }
    }

    fn read(&mut self) -> (Option<f32>, String) {
        if let Some(error) = &self.error {
            if Instant::now() < self.retry_at {
                return (None, error.clone());
            }
            self.error = None;
            self.query = None;
            self.primed = false;
        }
        if self.query.is_none() {
            match open_gpu_query() {
                Ok((query, counter)) => {
                    self.query = Some(query);
                    self.counter = counter;
                    self.primed = false;
                }
                Err(err) => {
                    self.error = Some(err.clone());
                    self.retry_at = Instant::now() + Duration::from_secs(60);
                    return (None, err);
                }
            }
        }
        let Some(query) = self.query else {
            return (None, "GPU counters are not open.".into());
        };
        let status = unsafe { PdhCollectQueryData(query) };
        if status != 0 {
            let err = format!("GPU counters returned status {status:#x}.");
            self.error = Some(err.clone());
            self.retry_at = Instant::now() + Duration::from_secs(60);
            unsafe {
                PdhCloseQuery(query);
            }
            self.query = None;
            return (None, err);
        }
        if !self.primed {
            self.primed = true;
            return (None, "Waiting for the next GPU counter sample.".into());
        }
        match read_gpu_peak(self.counter) {
            Ok(Some(value)) => (
                Some(value),
                "Peak 3D-engine utilization from Windows GPU performance counters.".into(),
            ),
            Ok(None) => (
                None,
                "Windows GPU counters are present, but no 3D engine reported a value.".into(),
            ),
            Err(err) => (None, err),
        }
    }
}

impl Drop for GpuQuery {
    fn drop(&mut self) {
        if let Some(query) = self.query.take() {
            unsafe {
                PdhCloseQuery(query);
            }
        }
    }
}

fn open_gpu_query() -> Result<(PDH_HQUERY, PDH_HCOUNTER), String> {
    open_query(GPU_COUNTER)
}

fn open_query(counter_path: &str) -> Result<(PDH_HQUERY, PDH_HCOUNTER), String> {
    unsafe {
        let mut query = PDH_HQUERY::default();
        let open = PdhOpenQueryW(PCWSTR(std::ptr::null()), 0, &mut query);
        if open != 0 {
            return Err(format!(
                "Windows GPU performance counters could not be opened ({open:#x}). This is common in virtual machines."
            ));
        }
        let mut counter = PDH_HCOUNTER::default();
        let path = crate::util::wide(counter_path);
        let added = PdhAddEnglishCounterW(query, PCWSTR(path.as_ptr()), 0, &mut counter);
        if added != 0 {
            PdhCloseQuery(query);
            return Err(
                "Windows did not expose GPU engine counters. This is common in virtual machines and remote sessions."
                    .into(),
            );
        }
        Ok((query, counter))
    }
}

fn read_gpu_peak(counter: PDH_HCOUNTER) -> Result<Option<f32>, String> {
    let best = read_counters(counter)?
        .into_iter()
        .filter(|(name, _)| is_3d_engine(name))
        .map(|(_, value)| value)
        .reduce(f64::max);
    Ok(best.map(|value| value.clamp(0.0, 100.0) as f32))
}

fn read_counters(counter: PDH_HCOUNTER) -> Result<Vec<(String, f64)>, String> {
    unsafe {
        let mut size = 0u32;
        let mut count = 0u32;
        // The sizing call reports only the byte size; the item count stays 0.
        let _ = PdhGetFormattedCounterArrayW(counter, PDH_FMT_DOUBLE, &mut size, &mut count, None);
        if size == 0 {
            return Ok(Vec::new());
        }
        let item_size = std::mem::size_of::<PDH_FMT_COUNTERVALUE_ITEM_W>();
        let mut buffer =
            vec![PDH_FMT_COUNTERVALUE_ITEM_W::default(); (size as usize).div_ceil(item_size)];
        let status = PdhGetFormattedCounterArrayW(
            counter,
            PDH_FMT_DOUBLE,
            &mut size,
            &mut count,
            Some(buffer.as_mut_ptr()),
        );
        if status != 0 {
            return Err(format!("Could not read GPU counters ({status:#x})."));
        }
        let mut rows = Vec::new();
        for item in buffer.iter().take(count as usize) {
            if item.szName.0.is_null() || item.FmtValue.CStatus > 1 {
                continue;
            }
            let value = item.FmtValue.Anonymous.doubleValue;
            if value.is_finite() && value >= 0.0 {
                rows.push((item.szName.to_string().unwrap_or_default(), value));
            }
        }
        Ok(rows)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn gpu_counter_path_has_single_separators() {
        assert_eq!(GPU_COUNTER, "\\GPU Engine(*)\\Utilization Percentage");
    }

    #[test]
    fn wildcard_counter_arrays_return_items() {
        let (query, counter) = open_query(r"\Processor(*)\% Processor Time").expect("processor counters");
        unsafe { PdhCollectQueryData(query) };
        std::thread::sleep(Duration::from_millis(300));
        unsafe { PdhCollectQueryData(query) };
        let rows = read_counters(counter);
        unsafe { PdhCloseQuery(query) };
        assert!(!rows.expect("counter array").is_empty());
    }

    #[test]
    fn process_cpu_is_a_share_of_the_machine() {
        assert_eq!(machine_percent(200.0, 8), 25.0);
        assert_eq!(machine_percent(900.0, 4), 100.0);
        assert_eq!(machine_percent(f32::NAN, 4), 0.0);
    }

    #[test]
    fn performance_sample_stays_inside_real_bounds() {
        let sample = PerfState::new().sample(false, false);
        assert!((0.0..=100.0).contains(&sample.cpu_percent));
        assert!(sample.ram_total > 0);
        assert!(sample.ram_used <= sample.ram_total);
        assert!(sample.net_down_bps >= 0.0);
        assert!(sample.net_up_bps >= 0.0);
        if let Some(gpu) = sample.gpu_percent {
            assert!((0.0..=100.0).contains(&gpu));
        }
        assert!(sample.processes.is_empty());
        assert!(!sample.temps_checked);
    }
}
