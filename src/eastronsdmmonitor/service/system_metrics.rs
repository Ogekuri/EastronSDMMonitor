//! @file system_metrics.rs
//! @brief System metrics sampler of the service mode: `CpuMetrics`, `MemoryMetrics`, `SystemMetrics`, and `SystemSampler`.
//! @details Reads the Linux kernel accounting files: `/proc/stat` (aggregate
//!          CPU line, first eight fields), `/proc/loadavg` (one, five, and
//!          fifteen minute averages), and `/proc/meminfo` (`MemTotal`,
//!          `MemAvailable`); CPU usage is the non-idle share of the CPU time
//!          delta between two consecutive samples (REQ-075). The sampler
//!          never panics: every read or parse failure is recorded in
//!          `last_error` and exposed by the REST document while the last
//!          successful metrics stay published. Complexity: O(file size) per
//!          refresh.
//! @satisfies REQ-074 REQ-075 CTN-014

use std::fs;

use crate::eastronsdmmonitor::version_check;

/// @brief Kernel file holding the aggregate CPU time counters.
pub const PROC_STAT: &str = "/proc/stat";

/// @brief Kernel file holding the load averages.
pub const PROC_LOADAVG: &str = "/proc/loadavg";

/// @brief Kernel file holding the memory counters in kibibytes.
pub const PROC_MEMINFO: &str = "/proc/meminfo";

/// @brief Kibibyte to byte conversion factor of `/proc/meminfo` values.
const KIBIBYTE: u64 = 1024;

/// @brief CPU metrics of one sample.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct CpuMetrics {
    /// @brief CPU usage percentage between the two latest samples (`0.0` before the second sample).
    pub usage_percent: f64,
    /// @brief Number of logical CPUs available to the process.
    pub count: u32,
    /// @brief Load averages of the last one, five, and fifteen minutes.
    pub load_average: [f64; 3],
}

/// @brief Memory metrics of one sample in bytes.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct MemoryMetrics {
    /// @brief `MemTotal` in bytes.
    pub total_bytes: u64,
    /// @brief `MemTotal` minus `MemAvailable` in bytes.
    pub used_bytes: u64,
    /// @brief `MemAvailable` in bytes.
    pub available_bytes: u64,
}

/// @brief System metrics of one sample.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct SystemMetrics {
    /// @brief CPU usage, count, and load averages.
    pub cpu: CpuMetrics,
    /// @brief Memory totals in bytes.
    pub memory: MemoryMetrics,
    /// @brief Epoch seconds of the successful sample.
    pub sampled_at_epoch: i64,
}

/// @brief Sequential sampler publishing the latest `SystemMetrics`.
/// @details Holds the previous CPU time counters to compute the usage delta;
///          shared between the REST service loop (writer) and the status
///          handler (reader) through a `Mutex`.
#[derive(Debug)]
pub struct SystemSampler {
    /// @brief CPU time counters of the previous successful sample.
    previous_cpu_times: Option<Vec<u64>>,
    /// @brief Metrics of the latest successful sample.
    metrics: SystemMetrics,
    /// @brief Diagnostic of the latest failed read, empty when the last refresh succeeded.
    last_error: String,
}

impl SystemSampler {
    /// @brief Build a sampler holding the first sample.
    /// @details Reads the three kernel files once; the first CPU usage value
    ///          is `0.0` because no previous counters exist. Complexity:
    ///          O(file size).
    /// @return Sampler with the initial sample.
    pub fn new() -> Self {
        let mut sampler = Self {
            previous_cpu_times: None,
            metrics: SystemMetrics {
                cpu: CpuMetrics {
                    usage_percent: 0.0,
                    count: cpu_count(),
                    load_average: [0.0; 3],
                },
                memory: MemoryMetrics {
                    total_bytes: 0,
                    used_bytes: 0,
                    available_bytes: 0,
                },
                sampled_at_epoch: 0,
            },
            last_error: String::new(),
        };
        let _ = sampler.refresh();
        sampler
    }

    /// @brief Read the kernel files and publish the new sample.
    /// @details Every file is read before any field is mutated, so a failure
    ///          keeps the previous metrics and only records `last_error`.
    ///          Complexity: O(file size).
    /// @return `Ok(())` when the three files were read; `Err(text)` otherwise.
    pub fn refresh(&mut self) -> Result<(), String> {
        let cpu_times = read_cpu_times()?;
        let load_average = read_load_average()?;
        let memory = read_memory()?;
        let usage_percent = match &self.previous_cpu_times {
            Some(previous) => cpu_usage_percent(previous, &cpu_times),
            None => 0.0,
        };
        self.previous_cpu_times = Some(cpu_times);
        self.metrics = SystemMetrics {
            cpu: CpuMetrics {
                usage_percent,
                count: cpu_count(),
                load_average,
            },
            memory,
            sampled_at_epoch: version_check::now_epoch(),
        };
        self.last_error.clear();
        Ok(())
    }

    /// @brief Metrics of the latest successful sample.
    /// @return Copy of the published metrics.
    #[must_use]
    pub fn metrics(&self) -> SystemMetrics {
        self.metrics
    }

    /// @brief Diagnostic of the latest failed read.
    /// @return Error text, empty when the last refresh succeeded.
    #[must_use]
    pub fn last_error(&self) -> &str {
        &self.last_error
    }

    /// @brief Record a failed refresh without altering the published metrics.
    /// @details Called by the REST loop when `refresh` returned `Err`.
    /// @param error Diagnostic of the failed read.
    pub fn record_failure(&mut self, error: String) {
        self.last_error = error;
    }
}

impl Default for SystemSampler {
    /// @brief Build the default sampler.
    /// @return Result of `SystemSampler::new`.
    fn default() -> Self {
        Self::new()
    }
}

/// @brief Compute the CPU usage percentage between two counter samples.
/// @details Idle time is `idle + iowait`; usage is the non-idle share of the
///          total delta, clamped to zero when the counters were reset.
///          Complexity: O(number of counters).
/// @param previous Counter sample of the previous read.
/// @param current Counter sample of the latest read.
/// @return Usage percentage in `0.0..=100.0`.
#[must_use]
fn cpu_usage_percent(previous: &[u64], current: &[u64]) -> f64 {
    let idle =
        |times: &[u64]| times.get(3).copied().unwrap_or(0) + times.get(4).copied().unwrap_or(0);
    let total = |times: &[u64]| {
        times
            .iter()
            .fold(0_u64, |sum, value| sum.saturating_add(*value))
    };
    let delta_total = total(current).saturating_sub(total(previous));
    let delta_idle = idle(current).saturating_sub(idle(previous));
    if delta_total == 0 {
        return 0.0;
    }
    let usage = (delta_total.saturating_sub(delta_idle) as f64 / delta_total as f64) * 100.0;
    usage.clamp(0.0, 100.0)
}

/// @brief Read the aggregate CPU time counters.
/// @details Parses the first line of `/proc/stat` starting with `cpu ` into
///          its first eight counters. Complexity: O(file size).
/// @return Counter vector, or `Err(text)` when the file is unreadable or malformed.
fn read_cpu_times() -> Result<Vec<u64>, String> {
    let text = fs::read_to_string(PROC_STAT).map_err(|error| format!("{PROC_STAT}: {error}"))?;
    let line = text
        .lines()
        .find(|line| line.starts_with("cpu "))
        .ok_or_else(|| format!("{PROC_STAT}: aggregate CPU line absent"))?;
    let times: Vec<u64> = line["cpu ".len()..]
        .split_whitespace()
        .filter_map(|field| field.parse().ok())
        .take(8)
        .collect();
    if times.len() < 5 {
        return Err(format!(
            "{PROC_STAT}: aggregate CPU line holds fewer than five counters"
        ));
    }
    Ok(times)
}

/// @brief Read the one, five, and fifteen minute load averages.
/// @details Parses the first three fields of `/proc/loadavg`. Complexity:
///          O(file size).
/// @return Load averages, or `Err(text)` when the file is unreadable or malformed.
fn read_load_average() -> Result<[f64; 3], String> {
    let text =
        fs::read_to_string(PROC_LOADAVG).map_err(|error| format!("{PROC_LOADAVG}: {error}"))?;
    let mut fields = text.split_whitespace();
    let mut load_average = [0.0; 3];
    for (index, slot) in load_average.iter_mut().enumerate() {
        *slot = fields
            .next()
            .and_then(|field| field.parse().ok())
            .ok_or_else(|| format!("{PROC_LOADAVG}: load average {index} absent"))?;
    }
    Ok(load_average)
}

/// @brief Read the memory counters.
/// @details Parses `MemTotal` and `MemAvailable` (kibibytes) from
///          `/proc/meminfo`; used memory is the saturated difference.
///          Complexity: O(file size).
/// @return Memory metrics, or `Err(text)` when a counter is unreadable.
fn read_memory() -> Result<MemoryMetrics, String> {
    let text =
        fs::read_to_string(PROC_MEMINFO).map_err(|error| format!("{PROC_MEMINFO}: {error}"))?;
    let total = memory_field(&text, "MemTotal")?;
    let available = memory_field(&text, "MemAvailable")?;
    Ok(MemoryMetrics {
        total_bytes: total * KIBIBYTE,
        used_bytes: total.saturating_sub(available) * KIBIBYTE,
        available_bytes: available * KIBIBYTE,
    })
}

/// @brief Extract one kibibyte counter of `/proc/meminfo`.
/// @details Matches `Name:  <value> kB` line prefixes. Complexity: O(file
///          size).
/// @param text Content of `/proc/meminfo`.
/// @param name Counter name.
/// @return Value in kibibytes, or `Err(text)` when absent or non-numeric.
fn memory_field(text: &str, name: &str) -> Result<u64, String> {
    let prefix = format!("{name}:");
    text.lines()
        .find(|line| line.starts_with(&prefix))
        .and_then(|line| line[prefix.len()..].split_whitespace().next())
        .and_then(|field| field.parse().ok())
        .ok_or_else(|| format!("{PROC_MEMINFO}: counter {name} absent"))
}

/// @brief Count the logical CPUs available to the process.
/// @details Falls back to `1` when the operating system reports nothing.
/// @return Logical CPU count, at least `1`.
#[must_use]
fn cpu_count() -> u32 {
    std::thread::available_parallelism()
        .map(|count| count.get() as u32)
        .unwrap_or(1)
}
