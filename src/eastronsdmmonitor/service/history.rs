//! @file history.rs
//! @brief In-memory time series of raw meter readings with atomic per-meter UTC-day checkpoints.
//! @details Stores one `Sample` per acquisition in device-indexed day shards (REQ-092), applies
//!          the rolling calendar-month retention window through `cutoff` and `expire`, and mirrors
//!          every modified shard to `<endpoint>_<unit>_<day>.v1` files: big-endian `i64` epoch
//!          followed by `METRICS.len()` big-endian binary32 values per record (REQ-093). Loading
//!          is strict (truncated or misfiled records abort the service instead of overwriting
//!          damaged history) and happens once at runner start (REQ-094). Both the
//!          load and the periodic save observe the runner stop token between two
//!          shard files and abort with `Interrupted`, so the capture runner never
//!          stays unresponsive for more than one shard (DES-114); the final
//!          `commit` ignores the token to guarantee the last checkpoint.
//!          Complexity: O(records) per load or save, O(log records) per insert.
//! @satisfies DES-114 DES-133 REQ-092 REQ-093 REQ-094 REQ-115 REQ-116 REQ-124 REQ-155

use super::meter::METRICS;
use super::supervisor::StopToken;
use crate::eastronsdmmonitor::config::ConfiguredMeter;
use crate::eastronsdmmonitor::version_check::civil_from_days;
use serde_json::{json, Value};
use std::collections::{BTreeMap, VecDeque};
use std::fs::{self, File};
use std::io::{self, BufReader, BufWriter, Read, Write};
use std::net::SocketAddr;
use std::path::{Path, PathBuf};

/// @brief Stable device key: TCP endpoint of the gateway and Modbus unit, independent of order.
pub type Device = (SocketAddr, u8);
/// @brief Native register-pair floats in `METRICS` order; NaN denotes an unavailable channel.
pub type Values = [f32; METRICS.len()];
/// @brief UTC epoch seconds and the unscaled measurements taken at that instant.
pub type Sample = (i64, Values);

/// @brief Seconds of one UTC day; the shard partition granularity.
const DAY: i64 = 86400;
/// @brief Binary record width: eight epoch bytes plus one binary32 per collected quantity.
const WIDTH: usize = 8 + METRICS.len() * 4;
/// @brief File extension of a committed shard checkpoint.
const SHARD_EXTENSION: &str = "v1";
/// @brief File extension of the staging sibling renamed over a committed checkpoint.
const STAGING_EXTENSION: &str = "pending";

/// @brief Maximum number of time buckets returned by `History::query_consumption` (REQ-116).
pub const MAX_HISTORY_BUCKETS: usize = 360;

/// @brief Clean human-readable bucket durations in seconds (REQ-116).
const CLEAN_BUCKET_SECONDS: [i64; 12] = [
    10, 30, 60, 300, 900, 1800, 3600, 10800, 21600, 43200, 86400, 604800,
];

/// @brief Nominal seconds emitted in `bucket_seconds` when `bucket_unit` is `"month"` (REQ-115).
const NOMINAL_MONTH_SECONDS: i64 = 30 * DAY;

/// @brief Caller-requested history aggregation mode (REQ-115, REQ-116).
/// @details `Auto` picks a clean fixed duration clamped to `MAX_HISTORY_BUCKETS`;
///          `Seconds(n)` requests a fixed duration in seconds (`>= 10`); `Month`
///          buckets into UTC calendar months (28..=31 days).
/// @satisfies REQ-115 REQ-116
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum BucketRequest {
    /// @brief Automatic clean fixed-duration bucket selection.
    Auto,
    /// @brief Fixed bucket width in seconds (`>= 10`).
    Seconds(i64),
    /// @brief UTC calendar-month buckets.
    Month,
}

/// @brief Index of `Active power` (W) inside `METRICS`.
const ACTIVE_POWER_IDX: usize = 2;

/// @brief Index of `Imported active energy` (kWh raw -> x1000 Wh) inside `METRICS`.
const IMPORTED_ACTIVE_ENERGY_IDX: usize = 8;

/// @brief Index of `Total active energy` (kWh raw -> x1000 Wh) inside `METRICS`.
const TOTAL_ACTIVE_ENERGY_IDX: usize = 12;

/// @brief Summary of samples removed and shards dirtied by `History::expire` (REQ-092).
/// @details Allows callers to trigger an immediate disk checkpoint whenever retention
///          expiry modifies or schedules deletion of one or more shard files.
/// @satisfies REQ-092
#[derive(Debug, Default, Clone, Copy, PartialEq, Eq)]
pub struct ExpireStats {
    /// @brief Number of expired raw reading samples removed from memory.
    pub expired_samples: usize,
    /// @brief Number of shards newly marked dirty for rewrite or disk deletion.
    pub dirty_shards: usize,
    /// @brief Number of dirtied shards now empty and scheduled for `.v1` file deletion.
    pub emptied_shards: usize,
}

impl ExpireStats {
    /// @brief Report whether expiry removed samples or marked any shard dirty for disk purge.
    /// @return `true` when at least one sample expired or one shard became dirty.
    /// @satisfies REQ-092
    #[must_use]
    pub fn any_changed(&self) -> bool {
        self.expired_samples > 0 || self.dirty_shards > 0
    }
}

/// @brief Detached snapshot of one dirty shard written to disk without holding a `History` lock (DES-133).
#[derive(Debug, Clone)]
pub struct DirtyShardSnapshot {
    /// @brief Device key of the shard.
    pub device: Device,
    /// @brief UTC day number of the shard.
    pub day: i64,
    /// @brief Ordered samples cloned while holding a brief read lock.
    pub rows: Vec<Sample>,
}

/// @brief Convert a UTC civil date `(year, month, day)` into days since Unix epoch 1970-01-01.
/// @details Howard Hinnant's `days_from_civil` inverse of `civil_from_days`. Complexity: O(1).
/// @param year Proleptic Gregorian year.
/// @param month Month in `1..=12`.
/// @param day Day of month in `1..=31`.
/// @return Signed day count since 1970-01-01.
/// @satisfies REQ-116
fn days_from_civil(year: i64, month: u32, day: u32) -> i64 {
    let adjusted_year = if month <= 2 { year - 1 } else { year };
    let era = adjusted_year.div_euclid(400);
    let year_of_era = adjusted_year - era * 400;
    let month_i64 = i64::from(month);
    let day_i64 = i64::from(day);
    let day_of_year =
        (153 * (if month_i64 > 2 { month_i64 - 3 } else { month_i64 + 9 }) + 2) / 5 + day_i64 - 1;
    let day_of_era = year_of_era * 365 + year_of_era / 4 - year_of_era / 100 + day_of_year;
    era * 146_097 + day_of_era - 719_468
}

/// @brief Compute the UTC epoch start (`YYYY-MM-01T00:00:00Z`) for a zero-based month index.
/// @details `month_idx == 0` corresponds to `0000-01-01T00:00:00Z`. Complexity: O(1).
/// @param month_idx Linear month index `year * 12 + (month - 1)`.
/// @return UTC epoch seconds of the first instant of that month.
fn month_start_epoch(month_idx: i64) -> i64 {
    let year = month_idx.div_euclid(12);
    let month = month_idx.rem_euclid(12) as u32 + 1;
    days_from_civil(year, month, 1) * DAY
}

/// @brief Build UTC calendar-month `[start, end)` bucket intervals covering `[from_epoch, to_epoch)` (REQ-116).
/// @details Uses exact UTC month lengths (28..=31 days including leap years) and clamps the
///          number of buckets to at most `MAX_HISTORY_BUCKETS`, retaining the latest months.
///          Complexity: O(buckets).
/// @param from_epoch Inclusive UTC window start epoch seconds.
/// @param to_epoch Exclusive UTC window end epoch seconds (`> from_epoch`).
/// @return Non-empty ordered vector of `(start_epoch, end_epoch)` UTC calendar-month spans.
/// @satisfies REQ-116
fn build_month_buckets(from_epoch: i64, to_epoch: i64) -> Vec<(i64, i64)> {
    let (start_year, start_month, _) = civil_from_days(from_epoch.div_euclid(DAY));
    let (end_year, end_month, _) = civil_from_days((to_epoch - 1).div_euclid(DAY));
    let mut start_idx = start_year * 12 + i64::from(start_month) - 1;
    let end_idx = (end_year * 12 + i64::from(end_month) - 1).max(start_idx);
    let max_buckets = MAX_HISTORY_BUCKETS as i64;
    if end_idx - start_idx + 1 > max_buckets {
        start_idx = end_idx - max_buckets + 1;
    }
    let count = (end_idx - start_idx + 1) as usize;
    let mut ranges = Vec::with_capacity(count);
    for idx in start_idx..=end_idx {
        ranges.push((month_start_epoch(idx), month_start_epoch(idx + 1)));
    }
    ranges
}

/// @brief Compute the retention cutoff `months` calendar months before `now`.
/// @details Subtracts whole UTC calendar months from the civil date of `now`, clamping the day
///          to the last day of the target month (March 31 minus one month yields February 28
///          or 29), and preserves the time of day; `months == 0` returns `now`. The target day
///          is located by binary search over day numbers, so no month-length table exists
///          (REQ-092). Complexity: O(log days).
/// @param now Current UTC epoch seconds.
/// @param months Retention width in calendar months.
/// @return Epoch seconds of the first instant still inside the window.
pub fn cutoff(now: i64, months: u16) -> i64 {
    let today = now.div_euclid(DAY);
    let (year, month, day) = civil_from_days(today);
    let index = year * 12 + i64::from(month) - 1 - i64::from(months);
    let target = (index.div_euclid(12), index.rem_euclid(12) as u32 + 1, day);
    let mut low = today - i64::from(months) * 32 - 32;
    let mut high = today + 1;
    while low + 1 < high {
        let mid = low + (high - low) / 2;
        if civil_from_days(mid) <= target {
            low = mid;
        } else {
            high = mid;
        }
    }
    low * DAY + now.rem_euclid(DAY)
}

/// @brief Checkpoint of one device and UTC day.
/// @details `rows` stays chronologically ordered; `dirty` marks content that differs from the
///          committed file (an empty dirty shard schedules the deletion of its file).
#[derive(Default, Debug)]
struct Shard {
    /// @brief Chronologically ordered samples of the day.
    rows: VecDeque<Sample>,
    /// @brief In-memory content differs from the committed checkpoint.
    dirty: bool,
}

/// @brief Device-indexed day shards owned exclusively by the acquisition thread.
/// @details Key order `(device, day)` makes `latest` a reverse range scan over the days of one
///          device. Only the capture runner mutates a `History`; readers receive projections.
#[derive(Default, Debug)]
pub struct History(BTreeMap<(Device, i64), Shard>);

impl History {
    /// @brief Load every committed shard checkpoint of one directory.
    /// @details A missing directory yields an empty history; any other read failure, a file
    ///          name that does not parse as `<endpoint>_<unit>_<day>`, a length that is not a
    ///          multiple of the record width, or a record whose epoch falls outside its day aborts
    ///          with `InvalidData` so damaged history is never overwritten (REQ-094). Files with
    ///          other extensions (staging siblings) are ignored. Complexity: O(records).
    ///          The token is observed before every directory entry and before
    ///          every record of a file; a requested stop aborts with
    ///          `Interrupted` and the partial history is dropped (DES-114).
    /// @param dir History directory.
    /// @param stop Cooperative stop token of the runner.
    /// @return Populated history with every shard marked clean.
    /// @exception io::Error `Interrupted` when the stop is requested, on directory or
    ///            file read failures, and on malformed content.
    pub fn load(dir: &Path, stop: &StopToken) -> io::Result<Self> {
        let mut history = Self::default();
        let entries = match fs::read_dir(dir) {
            Ok(entries) => entries,
            Err(e) if e.kind() == io::ErrorKind::NotFound => return Ok(history),
            Err(e) => return Err(e),
        };
        for entry in entries {
            if stop.is_stopped() {
                return Err(io::ErrorKind::Interrupted.into());
            }
            let path = entry?.path();
            if path.extension().and_then(|v| v.to_str()) != Some(SHARD_EXTENSION) {
                continue;
            }
            let stem = path
                .file_stem()
                .and_then(|v| v.to_str())
                .unwrap_or_default();
            let mut fields = stem.split('_');
            let key = fields
                .next()
                .and_then(|s| s.parse().ok())
                .zip(fields.next().and_then(|s| s.parse().ok()))
                .zip(fields.next().and_then(|s| s.parse().ok()));
            let key = key
                .filter(|_| fields.next().is_none())
                .ok_or(io::ErrorKind::InvalidData)?;
            let file = File::open(path)?;
            let len = file.metadata()?.len();
            if len % WIDTH as u64 != 0 {
                return Err(io::ErrorKind::InvalidData.into());
            }
            let mut reader = BufReader::new(file);
            let shard = history.0.entry(key).or_default();
            for _ in 0..len / WIDTH as u64 {
                if stop.is_stopped() {
                    return Err(io::ErrorKind::Interrupted.into());
                }
                let mut bytes = [0; WIDTH];
                reader.read_exact(&mut bytes)?;
                let epoch = i64::from_be_bytes(bytes[..8].try_into().unwrap());
                if epoch.div_euclid(DAY) != key.1 {
                    return Err(io::ErrorKind::InvalidData.into());
                }
                let mut values = [f32::NAN; METRICS.len()];
                for (value, raw) in values.iter_mut().zip(bytes[8..].as_chunks::<4>().0) {
                    *value = f32::from_be_bytes(*raw);
                }
                shard.rows.push_back((epoch, values));
            }
        }
        Ok(history)
    }

    /// @brief Insert one acquired sample into its device/day shard.
    /// @details Keeps the shard chronologically ordered (binary search, insert after equal
    ///          epochs) and marks it dirty. Complexity: O(log records) plus the shift.
    /// @param device Device that produced the sample.
    /// @param sample Epoch and values to retain.
    pub fn insert(&mut self, device: Device, sample: Sample) {
        let shard = self
            .0
            .entry((device, sample.0.div_euclid(DAY)))
            .or_default();
        let pos = shard.rows.partition_point(|row| row.0 <= sample.0);
        shard.rows.insert(pos, sample);
        shard.dirty = true;
    }

    /// @brief Drop every sample older than the retention cutoff and mark expired shards dirty (REQ-092).
    /// @details Only shards of days at or before the cutoff day can hold expired samples.
    ///          Every shard losing samples, as well as any already-empty clean shard whose
    ///          day is at or before `cutoff.div_euclid(DAY)`, is marked dirty so the next
    ///          checkpoint atomically rewrites partial shards and deletes emptied or
    ///          zero-byte expired `.v1` files. Complexity: O(shards + discarded samples).
    /// @param cutoff First retained instant, as produced by `cutoff`.
    /// @return `ExpireStats` counting removed samples, dirtied shards, and emptied shards.
    /// @satisfies REQ-092
    pub fn expire(&mut self, cutoff: i64) -> ExpireStats {
        let cutoff_day = cutoff.div_euclid(DAY);
        let mut stats = ExpireStats::default();
        for ((_, day), shard) in &mut self.0 {
            if *day <= cutoff_day {
                let mut removed_here = 0_usize;
                while shard.rows.front().is_some_and(|row| row.0 < cutoff) {
                    shard.rows.pop_front();
                    removed_here += 1;
                }
                let newly_marked_empty = shard.rows.is_empty() && !shard.dirty;
                if removed_here > 0 || newly_marked_empty {
                    shard.dirty = true;
                    stats.expired_samples += removed_here;
                    stats.dirty_shards += 1;
                    if shard.rows.is_empty() {
                        stats.emptied_shards += 1;
                    }
                }
            }
        }
        stats
    }

    /// @brief Latest retained sample of one device.
    /// @details Reverse scan over the day shards of `device`; `None` before the first successful
    ///          acquisition or after full expiry. Complexity: O(days of the device).
    /// @param device Device to look up.
    /// @return The newest sample, or `None` when nothing is retained.
    pub fn latest(&self, device: Device) -> Option<&Sample> {
        self.0
            .range((device, i64::MIN)..=(device, i64::MAX))
            .rev()
            .find_map(|(_, shard)| shard.rows.back())
    }

    /// @brief Checkpoint every dirty shard, observing the stop token between two shards.
    /// @details Periodic checkpoint of the capture loop: creates the directory on demand,
    ///          streams each dirty shard to a `.pending` sibling, fsyncs it, and renames it
    ///          over the `.v1` checkpoint (REQ-093); a dirty shard without rows removes its
    ///          checkpoint instead. A requested stop aborts with `Interrupted` before the next
    ///          shard (DES-114); any failure returns at once. Both cases leave the remaining
    ///          dirty flags set, so `commit` retries the same work at the end of the run.
    ///          Complexity: O(records of dirty shards).
    /// @param dir History directory.
    /// @param stop Cooperative stop token observed before every dirty shard.
    /// @return `Ok(())` after every dirty shard is committed.
    /// @exception io::Error `Interrupted` on a requested stop; on directory creation,
    ///            staging write, fsync, rename, or removal failure.
    /// @satisfies DES-114 REQ-093
    pub fn save(&mut self, dir: &Path, stop: &StopToken) -> io::Result<()> {
        for (((endpoint, unit), day), shard) in &mut self.0 {
            if !shard.dirty {
                continue;
            }
            if stop.is_stopped() {
                return Err(io::ErrorKind::Interrupted.into());
            }
            fs::create_dir_all(dir)?;
            let path = dir.join(format!("{endpoint}_{unit}_{day}.{SHARD_EXTENSION}"));
            if shard.rows.is_empty() {
                match fs::remove_file(path) {
                    Err(e) if e.kind() != io::ErrorKind::NotFound => return Err(e),
                    _ => (),
                }
            } else {
                checkpoint(&path, shard)?;
            }
            shard.dirty = false;
        }
        self.0.retain(|_, shard| !shard.rows.is_empty());
        Ok(())
    }

    /// @brief Final checkpoint of a run: commit every dirty shard regardless of any stop.
    /// @details Equal to `save` with a token that is never stopped, so the last
    ///          checkpoint of the capture runner always completes (REQ-093); its
    ///          duration is bounded by the dirty shards of one poll period.
    ///          Complexity: O(records of dirty shards).
    /// @param dir History directory.
    /// @return `Ok(())` after every dirty shard is committed.
    /// @exception io::Error On directory creation, staging write, fsync, rename, or removal failure.
    pub fn commit(&mut self, dir: &Path) -> io::Result<()> {
        self.save(dir, &StopToken::new())
    }

    /// @brief Snapshot every dirty shard under a read lock so disk `fsync` runs lock-free (DES-133).
    /// @details Complexity: O(records of dirty shards).
    /// @return Detached copies of every dirty shard.
    /// @satisfies DES-133
    #[must_use]
    pub fn snapshot_dirty_shards(&self) -> Vec<DirtyShardSnapshot> {
        self.0
            .iter()
            .filter(|(_, shard)| shard.dirty)
            .map(|(&(device, day), shard)| DirtyShardSnapshot {
                device,
                day,
                rows: shard.rows.iter().copied().collect(),
            })
            .collect()
    }

    /// @brief Mark previously checkpointed shards clean if untouched by concurrent inserts (DES-133).
    /// @details Compares row count and latest sample epoch against the committed snapshot so
    ///          any sample inserted while disk I/O was running remains dirty for the next save.
    ///          Complexity: O(committed shards).
    /// @param committed Snapshots successfully written to disk.
    /// @satisfies DES-133
    pub fn mark_snapshots_clean(&mut self, committed: &[DirtyShardSnapshot]) {
        for snap in committed {
            if let Some(shard) = self.0.get_mut(&(snap.device, snap.day)) {
                let same_len = shard.rows.len() == snap.rows.len();
                let same_tail = shard.rows.back().map(|r| r.0) == snap.rows.last().map(|r| r.0);
                let same_head = shard.rows.front().map(|r| r.0) == snap.rows.first().map(|r| r.0);
                if same_len && same_tail && same_head {
                    shard.dirty = false;
                }
            }
        }
        self.0.retain(|_, shard| !shard.rows.is_empty() || shard.dirty);
    }

    /// @brief Compute earliest and latest retained sample epochs across all stored devices (REQ-115).
    /// @details Complexity: O(number of shards).
    /// @return `(earliest_epoch, latest_epoch)` or `(None, None)` when empty.
    /// @satisfies REQ-115
    #[must_use]
    pub fn available_range(&self) -> (Option<i64>, Option<i64>) {
        let mut earliest: Option<i64> = None;
        let mut latest: Option<i64> = None;
        for shard in self.0.values() {
            if let Some(first) = shard.rows.front() {
                earliest = Some(earliest.map_or(first.0, |prev| prev.min(first.0)));
            }
            if let Some(last) = shard.rows.back() {
                latest = Some(latest.map_or(last.0, |prev| prev.max(last.0)));
            }
        }
        (earliest, latest)
    }

    /// @brief Compute maximum combined active power across `configured_meters` within `[from_epoch, to_epoch]` (REQ-124, REQ-155).
    /// @details Seeds each configured device from its latest finite reading strictly before
    ///          `from_epoch` (matching live `publish` semantics), collects all in-window
    ///          finite `Active power` readings, and aligns sequential multi-meter samples from
    ///          the same acquisition sweep before summing so load transfers inside one sweep
    ///          do not fabricate phantom spikes. Equal peaks prefer the latest epoch so
    ///          window eviction tracks the most recent occurrence. Complexity: O(samples in window x log(samples)).
    /// @param from_epoch Inclusive UTC start epoch seconds.
    /// @param to_epoch Inclusive UTC end epoch seconds.
    /// @param configured_meters Ordered list of configured meters.
    /// @param poll_seconds Configured acquisition period in seconds used to bound sweep alignment.
    /// @return `Some((peak_watts, peak_epoch))` rounded to two decimals, or `None` when empty or incomplete.
    /// @satisfies DES-133 REQ-124 REQ-155
    #[must_use]
    pub fn peak_active_power(
        &self,
        from_epoch: i64,
        to_epoch: i64,
        configured_meters: &[ConfiguredMeter],
        poll_seconds: u16,
    ) -> Option<(f64, i64)> {
        if configured_meters.is_empty() || from_epoch > to_epoch {
            return None;
        }
        let from_day = from_epoch.div_euclid(DAY);
        let to_day = to_epoch.div_euclid(DAY);
        let device_count = configured_meters.len();
        let mut current: Vec<Option<f64>> = vec![None; device_count];
        let mut events: Vec<(i64, usize, f64)> = Vec::new();

        for (idx, meter) in configured_meters.iter().enumerate() {
            let device = (meter.socket, meter.unit);
            for (_, shard) in self.0.range((device, i64::MIN)..=(device, from_day)).rev() {
                if let Some(&(_, values)) = shard
                    .rows
                    .iter()
                    .rev()
                    .find(|&&(epoch, values)| epoch < from_epoch && values[ACTIVE_POWER_IDX].is_finite())
                {
                    current[idx] = Some(f64::from(values[ACTIVE_POWER_IDX]));
                    break;
                }
            }
            for (_, shard) in self.0.range((device, from_day)..=(device, to_day)) {
                for &(epoch, values) in &shard.rows {
                    if epoch < from_epoch {
                        continue;
                    }
                    if epoch > to_epoch {
                        break;
                    }
                    let power = values[ACTIVE_POWER_IDX];
                    if power.is_finite() {
                        events.push((epoch, idx, f64::from(power)));
                    }
                }
            }
        }

        if events.is_empty() {
            return None;
        }
        events.sort_by_key(|&(epoch, idx, _)| (epoch, idx));

        let max_sweep_gap = i64::from(poll_seconds).saturating_sub(1).min(2);
        let mut seen = vec![false; device_count];
        let mut group_start: Option<i64> = None;
        let mut group_end: i64 = 0;
        let mut best: Option<(f64, i64)> = None;

        let flush = |state: &[Option<f64>], epoch: i64, best: &mut Option<(f64, i64)>| {
            if state.iter().all(Option::is_some) {
                let sum: f64 = state.iter().filter_map(|&v| v).sum();
                if best.is_none_or(|(prev, _)| sum >= prev) {
                    *best = Some((sum, epoch));
                }
            }
        };

        for (epoch, idx, power) in events {
            if group_start.is_some_and(|start| seen[idx] || epoch - start > max_sweep_gap) {
                flush(&current, group_end, &mut best);
                seen.fill(false);
                group_start = None;
            }
            if group_start.is_none() {
                group_start = Some(epoch);
            }
            group_end = epoch;
            seen[idx] = true;
            current[idx] = Some(power);
        }
        if group_start.is_some() {
            flush(&current, group_end, &mut best);
        }

        best.map(|(watts, epoch)| (round2(watts), epoch))
    }

    /// @brief Select a clean bucket duration in seconds clamped to `MAX_HISTORY_BUCKETS` (REQ-116).
    /// @details Honors `requested` when `>= 10` and the window span fits within
    ///          `MAX_HISTORY_BUCKETS` buckets (including unaligned 6h/60s windows fitting
    ///          in 360 buckets); otherwise picks the smallest duration from
    ///          `CLEAN_BUCKET_SECONDS` (or whole-day multiple) fitting within
    ///          `MAX_HISTORY_BUCKETS`. Complexity: O(1).
    /// @param from_epoch Window start epoch seconds.
    /// @param to_epoch Window end epoch seconds (`> from_epoch`).
    /// @param requested Optional caller-requested bucket size in seconds.
    /// @return Selected bucket width in seconds (`>= 10`).
    /// @satisfies REQ-116
    #[must_use]
    pub fn select_bucket_seconds(from_epoch: i64, to_epoch: i64, requested: Option<i64>) -> i64 {
        let max_buckets = MAX_HISTORY_BUCKETS as i64;
        let span = (to_epoch - from_epoch).max(1);
        let fits = |bucket: i64| -> bool {
            if bucket < 10 {
                return false;
            }
            let min_buckets = (span + bucket - 1).div_euclid(bucket);
            min_buckets <= max_buckets
        };
        if let Some(req) = requested {
            if fits(req) {
                return req;
            }
        }
        for candidate in CLEAN_BUCKET_SECONDS {
            if fits(candidate) {
                return candidate;
            }
        }
        let clamped_span = span.max(DAY);
        let days = ((clamped_span + max_buckets - 1) / max_buckets + DAY - 1) / DAY;
        (days.max(1) * DAY).max(604_800)
    }

    /// @brief Aggregate time-bucketed per-meter energy and power consumption over `[from_epoch, to_epoch]` (REQ-115, REQ-116).
    /// @details Convenience wrapper around `query_consumption_with_labels` treating configured devices as unlabeled.
    ///          Complexity: O(samples in window + devices x buckets).
    /// @param from_epoch Inclusive UTC start epoch seconds.
    /// @param to_epoch Exclusive/inclusive UTC end epoch seconds.
    /// @param requested_bucket_seconds Optional requested bucket width in seconds.
    /// @param configured_devices Ordered list of configured meters; history devices are appended when empty.
    /// @return JSON document matching the `GET /api/history` schema.
    /// @satisfies REQ-115 REQ-116
    #[must_use]
    pub fn query_consumption(
        &self,
        from_epoch: i64,
        to_epoch: i64,
        requested_bucket_seconds: Option<i64>,
        configured_devices: &[Device],
    ) -> Value {
        let meters: Vec<ConfiguredMeter> = configured_devices
            .iter()
            .map(|&(socket, unit)| ConfiguredMeter {
                socket,
                unit,
                label: None,
            })
            .collect();
        self.query_consumption_with_labels(from_epoch, to_epoch, requested_bucket_seconds, &meters)
    }

    /// @brief Aggregate time-bucketed per-meter energy and power consumption with optional meter labels (REQ-087, REQ-115, REQ-116).
    /// @details Delegates to `query_consumption_with_bucket` converting `Option<i64>` into
    ///          `BucketRequest::Seconds` or `BucketRequest::Auto`. Complexity: O(samples in window + devices x buckets).
    /// @param from_epoch Inclusive UTC start epoch seconds.
    /// @param to_epoch Exclusive/inclusive UTC end epoch seconds.
    /// @param requested_bucket_seconds Optional requested bucket width in seconds.
    /// @param configured_meters Ordered list of configured meters with optional labels.
    /// @return JSON document matching the `GET /api/history` schema.
    /// @satisfies REQ-087 REQ-115 REQ-116
    #[must_use]
    pub fn query_consumption_with_labels(
        &self,
        from_epoch: i64,
        to_epoch: i64,
        requested_bucket_seconds: Option<i64>,
        configured_meters: &[ConfiguredMeter],
    ) -> Value {
        let bucket_request = match requested_bucket_seconds {
            Some(seconds) => BucketRequest::Seconds(seconds),
            None => BucketRequest::Auto,
        };
        self.query_consumption_with_bucket(from_epoch, to_epoch, bucket_request, configured_meters)
    }

    /// @brief Aggregate time-bucketed per-meter energy and power consumption for fixed or UTC-month buckets (REQ-087, REQ-115, REQ-116).
    /// @details Supports automatic/fixed second buckets (aligning the grid end upward when an
    ///          unaligned span such as 6h/60s would otherwise cross 361 aligned buckets) and
    ///          exact UTC calendar-month buckets (`BucketRequest::Month`, 28..=31 days). Uses
    ///          monotonic positive deltas of `Imported active energy` (falling back to
    ///          `Total active energy`) per bucket and falls back to active-power integration
    ///          across adjacent bucket boundaries when coarse counter resolution yields zero
    ///          delta despite positive active power. Complexity: O(samples in window + devices x buckets).
    /// @param from_epoch Inclusive UTC start epoch seconds.
    /// @param to_epoch Exclusive/inclusive UTC end epoch seconds.
    /// @param requested_bucket Caller bucket mode (`Auto`, `Seconds(n)`, or `Month`).
    /// @param configured_meters Ordered list of configured meters with optional labels.
    /// @return JSON document matching the `GET /api/history` schema including `bucket_unit`.
    /// @satisfies REQ-087 REQ-115 REQ-116
    #[must_use]
    pub fn query_consumption_with_bucket(
        &self,
        from_epoch: i64,
        to_epoch: i64,
        requested_bucket: BucketRequest,
        configured_meters: &[ConfiguredMeter],
    ) -> Value {
        let (available_from, available_to) = self.available_range();
        let effective_to = to_epoch.max(from_epoch + 60);
        let (bucket_ranges, bucket_seconds, bucket_unit) = match requested_bucket {
            BucketRequest::Month => {
                let ranges = build_month_buckets(from_epoch, effective_to);
                (ranges, NOMINAL_MONTH_SECONDS, "month")
            }
            BucketRequest::Auto | BucketRequest::Seconds(_) => {
                let req = match requested_bucket {
                    BucketRequest::Seconds(v) => Some(v),
                    BucketRequest::Auto | BucketRequest::Month => None,
                };
                let bucket_sec = Self::select_bucket_seconds(from_epoch, effective_to, req);
                let aligned_start = from_epoch.div_euclid(bucket_sec) * bucket_sec;
                let aligned_end =
                    ((effective_to + bucket_sec - 1).div_euclid(bucket_sec)) * bucket_sec;
                let aligned_count = (aligned_end - aligned_start).div_euclid(bucket_sec);
                let (grid_start, bucket_count) = if aligned_count <= MAX_HISTORY_BUCKETS as i64 {
                    (aligned_start, aligned_count.max(1) as usize)
                } else {
                    let count = MAX_HISTORY_BUCKETS;
                    (aligned_end - (count as i64) * bucket_sec, count)
                };
                let ranges: Vec<(i64, i64)> = (0..bucket_count)
                    .map(|idx| {
                        let start = grid_start + (idx as i64) * bucket_sec;
                        (start, start + bucket_sec)
                    })
                    .collect();
                (ranges, bucket_sec, "seconds")
            }
        };

        let bucket_count = bucket_ranges.len();
        let grid_start = bucket_ranges[0].0;
        let grid_end = bucket_ranges[bucket_count - 1].1;

        let mut meters: Vec<ConfiguredMeter> = configured_meters.to_vec();
        for &(device, _) in self.0.keys() {
            if !meters.iter().any(|m| (m.socket, m.unit) == device) {
                meters.push(ConfiguredMeter {
                    socket: device.0,
                    unit: device.1,
                    label: None,
                });
            }
        }

        let lookback_seconds = bucket_seconds.min(DAY);
        let carry_max_gap = bucket_seconds.saturating_mul(2).clamp(600, DAY);
        let integration_max_gap = bucket_seconds.clamp(600, DAY);
        let start_day = (grid_start - lookback_seconds).div_euclid(DAY);
        let end_day = grid_end.div_euclid(DAY);

        // Per-device bucket accumulation.
        let mut device_series: Vec<(String, Option<String>, Vec<BucketResult>, f64)> =
            Vec::with_capacity(meters.len());
        let mut grand_total_wh = 0.0_f64;

        for meter in &meters {
            let device = (meter.socket, meter.unit);
            let device_id = format!("{}/{}", device.0, device.1);
            let mut accs = vec![BucketAcc::default(); bucket_count];
            let mut prev_sample: Option<PrevSample> = None;
            let mut bucket_cursor = 0usize;

            for (_, shard) in self.0.range((device, start_day)..=(device, end_day)) {
                for &(epoch, values) in &shard.rows {
                    if epoch >= grid_end {
                        break;
                    }
                    let power_w = finite_f64(values[ACTIVE_POWER_IDX]);
                    let imp_kwh = finite_f64(values[IMPORTED_ACTIVE_ENERGY_IDX]);
                    let tot_kwh = finite_f64(values[TOTAL_ACTIVE_ENERGY_IDX]);

                    if epoch < grid_start {
                        if grid_start - epoch <= carry_max_gap {
                            prev_sample = Some(PrevSample {
                                epoch,
                                power_w: power_w.unwrap_or(0.0),
                                imported_kwh: imp_kwh,
                                total_kwh: tot_kwh,
                                bucket_idx: None,
                            });
                        }
                        continue;
                    }

                    let idx = if bucket_unit == "seconds" {
                        ((epoch - grid_start) / bucket_seconds) as usize
                    } else {
                        if bucket_cursor < bucket_count && epoch < bucket_ranges[bucket_cursor].0 {
                            bucket_cursor =
                                bucket_ranges.partition_point(|&(_, end)| end <= epoch);
                        }
                        while bucket_cursor < bucket_count && epoch >= bucket_ranges[bucket_cursor].1
                        {
                            bucket_cursor += 1;
                        }
                        bucket_cursor
                    };
                    if idx >= bucket_count {
                        continue;
                    }

                    if let Some(p) = power_w {
                        if let Some(prev) = prev_sample {
                            let dt = epoch - prev.epoch;
                            if dt > 0 && dt <= integration_max_gap {
                                let avg_p = ((prev.power_w + p) * 0.5).max(0.0);
                                if let Some(prev_idx) = prev.bucket_idx {
                                    if prev_idx + 1 == idx {
                                        let boundary = bucket_ranges[prev_idx].1;
                                        let tail_dt = (boundary - prev.epoch).max(0) as f64;
                                        if tail_dt > 0.0 {
                                            accs[prev_idx].integrated_wh +=
                                                avg_p * (tail_dt / 3600.0);
                                            accs[prev_idx].integrated_seconds += tail_dt;
                                        }
                                    }
                                }
                                let bucket_start_t = bucket_ranges[idx].0;
                                let eff_start = prev.epoch.max(bucket_start_t);
                                let eff_dt = (epoch - eff_start).max(0) as f64;
                                accs[idx].integrated_wh += avg_p * (eff_dt / 3600.0);
                                accs[idx].integrated_seconds += eff_dt;
                            }
                        }
                    }

                    let acc = &mut accs[idx];
                    acc.samples += 1;

                    if acc.samples == 1 {
                        if let Some(prev) = prev_sample {
                            if epoch - prev.epoch <= carry_max_gap {
                                acc.carry_imported_kwh = prev.imported_kwh;
                                acc.carry_total_kwh = prev.total_kwh;
                            }
                        }
                    }

                    if let Some(v) = imp_kwh {
                        if acc.first_imported_kwh.is_none() {
                            acc.first_imported_kwh = Some(v);
                        }
                        acc.last_imported_kwh = Some(v);
                    }
                    if let Some(v) = tot_kwh {
                        if acc.first_total_kwh.is_none() {
                            acc.first_total_kwh = Some(v);
                        }
                        acc.last_total_kwh = Some(v);
                    }
                    if let Some(p) = power_w {
                        acc.power_sum_w += p;
                        acc.power_count += 1;
                        if p > acc.peak_power_w {
                            acc.peak_power_w = p;
                        }
                    }

                    prev_sample = Some(PrevSample {
                        epoch,
                        power_w: power_w.unwrap_or(0.0),
                        imported_kwh: imp_kwh,
                        total_kwh: tot_kwh,
                        bucket_idx: Some(idx),
                    });
                }
            }

            let mut results = Vec::with_capacity(bucket_count);
            let mut device_total_wh = 0.0_f64;
            for (acc, &(b_start, b_end)) in accs.iter().zip(&bucket_ranges) {
                let result = acc.finalize(b_end - b_start);
                device_total_wh += result.energy_wh;
                results.push(result);
            }
            grand_total_wh += device_total_wh;
            device_series.push((device_id, meter.label.clone(), results, device_total_wh));
        }

        let devices_json: Vec<Value> = device_series
            .iter()
            .enumerate()
            .map(|(index, (id, label, _, total_wh))| {
                json!({
                    "id": id,
                    "label": label,
                    "index": index,
                    "total_energy_wh": round2(*total_wh),
                })
            })
            .collect();

        let mut buckets_json = Vec::with_capacity(bucket_count);
        for (idx, &(start, end)) in bucket_ranges.iter().enumerate() {
            let mut by_device = serde_json::Map::new();
            let mut total_energy_wh = 0.0_f64;
            let mut total_avg_power_w = 0.0_f64;
            let mut total_peak_power_w = 0.0_f64;
            for (device_id, _, results, _) in &device_series {
                let r = &results[idx];
                total_energy_wh += r.energy_wh;
                total_avg_power_w += r.avg_power_w;
                total_peak_power_w += r.peak_power_w;
                by_device.insert(
                    device_id.clone(),
                    json!({
                        "energy_wh": round2(r.energy_wh),
                        "avg_power_w": round2(r.avg_power_w),
                        "peak_power_w": round2(r.peak_power_w),
                        "samples": r.samples,
                    }),
                );
            }
            buckets_json.push(json!({
                "start": start,
                "end": end,
                "total_energy_wh": round2(total_energy_wh),
                "total_avg_power_w": round2(total_avg_power_w),
                "total_peak_power_w": round2(total_peak_power_w),
                "by_device": by_device,
            }));
        }

        json!({
            "from": grid_start,
            "to": grid_end,
            "bucket_seconds": bucket_seconds,
            "bucket_unit": bucket_unit,
            "available_from": available_from,
            "available_to": available_to,
            "total_energy_wh": round2(grand_total_wh),
            "devices": devices_json,
            "buckets": buckets_json,
        })
    }
}

/// @brief Write detached dirty shard snapshots to disk without holding any `History` lock (DES-133).
/// @details Observes `stop` between shard files; returns the subset of snapshots that
///          succeeded before completion or interruption so the caller can mark only those clean.
///          Complexity: O(records of snapshots).
/// @param dir History directory.
/// @param snapshots Detached snapshots produced by `History::snapshot_dirty_shards`.
/// @param stop Cooperative stop token.
/// @return `(committed_snapshots, optional_io_error)`.
/// @satisfies DES-114 DES-133 REQ-092 REQ-093
pub fn write_dirty_snapshots(
    dir: &Path,
    snapshots: &[DirtyShardSnapshot],
    stop: &StopToken,
) -> (Vec<DirtyShardSnapshot>, Option<io::Error>) {
    let mut committed = Vec::new();
    for snap in snapshots {
        if stop.is_stopped() {
            return (committed, Some(io::ErrorKind::Interrupted.into()));
        }
        if let Err(error) = fs::create_dir_all(dir) {
            return (committed, Some(error));
        }
        let (endpoint, unit) = snap.device;
        let path = dir.join(format!("{endpoint}_{unit}_{}.{SHARD_EXTENSION}", snap.day));
        let result = if snap.rows.is_empty() {
            match fs::remove_file(&path) {
                Err(e) if e.kind() != io::ErrorKind::NotFound => Err(e),
                _ => Ok(()),
            }
        } else {
            checkpoint_rows(&path, &snap.rows)
        };
        match result {
            Ok(()) => committed.push(snap.clone()),
            Err(error) => return (committed, Some(error)),
        }
    }
    (committed, None)
}

/// @brief Preceding sample retained across bucket boundaries during aggregation.
#[derive(Debug, Clone, Copy)]
struct PrevSample {
    /// @brief Sample UTC epoch seconds.
    epoch: i64,
    /// @brief Active power in Watts (zero when unavailable).
    power_w: f64,
    /// @brief Imported active energy counter in kWh, if finite.
    imported_kwh: Option<f64>,
    /// @brief Total active energy counter in kWh, if finite.
    total_kwh: Option<f64>,
    /// @brief Index of the bucket containing this sample, or `None` when prior to `grid_start`.
    bucket_idx: Option<usize>,
}

/// @brief Per-bucket running accumulator for one device during `query_consumption`.
#[derive(Debug, Default, Clone)]
struct BucketAcc {
    /// @brief Carried-over imported energy (kWh) from the sample immediately preceding this bucket.
    carry_imported_kwh: Option<f64>,
    /// @brief First imported energy (kWh) inside this bucket.
    first_imported_kwh: Option<f64>,
    /// @brief Last imported energy (kWh) inside this bucket.
    last_imported_kwh: Option<f64>,
    /// @brief Carried-over total energy (kWh) from the sample immediately preceding this bucket.
    carry_total_kwh: Option<f64>,
    /// @brief First total energy (kWh) inside this bucket.
    first_total_kwh: Option<f64>,
    /// @brief Last total energy (kWh) inside this bucket.
    last_total_kwh: Option<f64>,
    /// @brief Sum of finite active power samples (W).
    power_sum_w: f64,
    /// @brief Count of finite active power samples.
    power_count: u32,
    /// @brief Peak active power sample (W).
    peak_power_w: f64,
    /// @brief Trapezoidally integrated active energy (Wh) for fallback.
    integrated_wh: f64,
    /// @brief Seconds covered by trapezoidal integration.
    integrated_seconds: f64,
    /// @brief Total samples falling in this bucket.
    samples: u32,
}

/// @brief Finalized energy and power metrics of one device in one bucket.
#[derive(Debug, Default, Clone, Copy)]
struct BucketResult {
    /// @brief Bucket energy consumption in Watt-hours (Wh).
    energy_wh: f64,
    /// @brief Mean active power in Watts (W).
    avg_power_w: f64,
    /// @brief Peak active power in Watts (W).
    peak_power_w: f64,
    /// @brief Number of valid samples in the bucket.
    samples: u32,
}

impl BucketAcc {
    /// @brief Finalize energy (counter delta or power-integration fallback) and power statistics (REQ-116).
    /// @param bucket_seconds Width of the bucket in seconds.
    /// @return Finalized `BucketResult`.
    fn finalize(&self, bucket_seconds: i64) -> BucketResult {
        let avg_power_w = if self.power_count > 0 {
            self.power_sum_w / f64::from(self.power_count)
        } else {
            0.0
        };
        let counter_delta = |carry: Option<f64>, first: Option<f64>, last: Option<f64>| {
            let start = carry.or(first)?;
            let end = last?;
            let diff = end - start;
            (diff.is_finite() && diff >= 0.0).then_some(diff * 1000.0)
        };
        let imported_wh = counter_delta(
            self.carry_imported_kwh,
            self.first_imported_kwh,
            self.last_imported_kwh,
        );
        let total_wh = counter_delta(
            self.carry_total_kwh,
            self.first_total_kwh,
            self.last_total_kwh,
        );
        let counter_wh = imported_wh.or(total_wh);
        let energy_wh = match counter_wh {
            Some(wh) if wh > 0.0 => wh,
            _ if self.power_count > 0 && avg_power_w > 0.0 => {
                if self.integrated_wh > 0.0 && self.integrated_seconds > 0.0 {
                    self.integrated_wh
                } else {
                    avg_power_w * (bucket_seconds as f64 / 3600.0)
                }
            }
            Some(wh) => wh,
            None => 0.0,
        };
        BucketResult {
            energy_wh: energy_wh.max(0.0),
            avg_power_w: avg_power_w.max(0.0),
            peak_power_w: self.peak_power_w.max(0.0),
            samples: self.samples,
        }
    }
}

/// @brief Convert a finite `f32` measurement to `Some(f64)`, or `None` for NaN/Inf.
fn finite_f64(value: f32) -> Option<f64> {
    value.is_finite().then_some(f64::from(value))
}

/// @brief Round a float to two decimal places for compact JSON output.
fn round2(value: f64) -> f64 {
    (value * 100.0).round() / 100.0
}

/// @brief Stream one slice of samples to a staging sibling, fsync it, and rename it over the checkpoint.
/// @param path Committed checkpoint path.
/// @param rows Ordered samples to write.
/// @return `Ok(())` after the atomic rename.
/// @exception io::Error On staging creation, write, flush, fsync, or rename failure.
fn checkpoint_rows(path: &Path, rows: &[Sample]) -> io::Result<()> {
    let staging: PathBuf = path.with_extension(STAGING_EXTENSION);
    let mut writer = BufWriter::new(File::create(&staging)?);
    for (epoch, values) in rows {
        writer.write_all(&epoch.to_be_bytes())?;
        for value in values {
            writer.write_all(&value.to_be_bytes())?;
        }
    }
    writer.flush()?;
    writer.get_ref().sync_all()?;
    fs::rename(staging, path)
}

/// @brief Stream one shard to a staging sibling, fsync it, and rename it over the checkpoint.
/// @details `File::create` truncates any leftover staging file; the rename is atomic within the
///          directory, so a reader of `path` observes either the previous or the new content.
///          Complexity: O(records).
/// @param path Committed checkpoint path.
/// @param shard Shard whose rows are written.
/// @return `Ok(())` after the rename.
/// @exception io::Error On staging creation, write, flush, fsync, or rename failure.
fn checkpoint(path: &Path, shard: &Shard) -> io::Result<()> {
    let staging: PathBuf = path.with_extension(STAGING_EXTENSION);
    let mut writer = BufWriter::new(File::create(&staging)?);
    for (epoch, values) in &shard.rows {
        writer.write_all(&epoch.to_be_bytes())?;
        for value in values {
            writer.write_all(&value.to_be_bytes())?;
        }
    }
    writer.flush()?;
    writer.get_ref().sync_all()?;
    fs::rename(staging, path)
}
