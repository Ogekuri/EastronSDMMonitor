//! @file history.rs
//! @brief In-memory time series of raw meter readings with atomic per-meter UTC-day checkpoints.
//! @details Stores one `Sample` per acquisition in device-indexed day shards (REQ-092), applies
//!          the rolling calendar-month retention window through `cutoff` and `expire`, and mirrors
//!          every modified shard to `<endpoint>_<unit>_<day>.v1` files: big-endian `i64` epoch
//!          followed by `METRICS.len()` big-endian binary32 values per record (REQ-093). Loading
//!          is strict (truncated or misfiled records abort the service instead of overwriting
//!          damaged history) and happens once at runner start (REQ-094). Complexity:
//!          O(records) per load or save, O(log records) per insert.
//! @satisfies REQ-092 REQ-093 REQ-094

use super::meter::METRICS;
use crate::eastronsdmmonitor::version_check::civil_from_days;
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
#[derive(Default)]
struct Shard {
    /// @brief Chronologically ordered samples of the day.
    rows: VecDeque<Sample>,
    /// @brief In-memory content differs from the committed checkpoint.
    dirty: bool,
}

/// @brief Device-indexed day shards owned exclusively by the acquisition thread.
/// @details Key order `(device, day)` makes `latest` a reverse range scan over the days of one
///          device. Only the capture runner mutates a `History`; readers receive projections.
#[derive(Default)]
pub struct History(BTreeMap<(Device, i64), Shard>);

impl History {
    /// @brief Load every committed shard checkpoint of one directory.
    /// @details A missing directory yields an empty history; any other read failure, a file
    ///          name that does not parse as `<endpoint>_<unit>_<day>`, a length that is not a
    ///          multiple of the record width, or a record whose epoch falls outside its day aborts
    ///          with `InvalidData` so damaged history is never overwritten (REQ-094). Files with
    ///          other extensions (staging siblings) are ignored. Complexity: O(records).
    /// @param dir History directory.
    /// @return Populated history with every shard marked clean.
    /// @exception io::Error On directory or file read failures and on malformed content.
    pub fn load(dir: &Path) -> io::Result<Self> {
        let mut history = Self::default();
        let entries = match fs::read_dir(dir) {
            Ok(entries) => entries,
            Err(e) if e.kind() == io::ErrorKind::NotFound => return Ok(history),
            Err(e) => return Err(e),
        };
        for entry in entries {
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

    /// @brief Drop every sample older than the retention cutoff.
    /// @details Only shards of days at or before the cutoff day can hold expired samples; each
    ///          touched shard is marked dirty so the next `save` rewrites or deletes its file
    ///          (REQ-092). Complexity: O(discarded samples).
    /// @param cutoff First retained instant, as produced by `cutoff`.
    pub fn expire(&mut self, cutoff: i64) {
        for ((_, day), shard) in &mut self.0 {
            if *day <= cutoff.div_euclid(DAY) {
                while shard.rows.front().is_some_and(|row| row.0 < cutoff) {
                    shard.rows.pop_front();
                    shard.dirty = true;
                }
            }
        }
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

    /// @brief Commit every dirty shard and drop emptied shards from memory.
    /// @details Creates the directory on demand, streams each dirty shard to a `.pending`
    ///          sibling, fsyncs it, and renames it over the `.v1` checkpoint (REQ-093); a dirty
    ///          shard without rows removes its checkpoint instead. A failure returns at once and
    ///          leaves the remaining dirty flags set, so a later `save` retries the same work.
    ///          Complexity: O(records of dirty shards).
    /// @param dir History directory.
    /// @return `Ok(())` after every dirty shard is committed.
    /// @exception io::Error On directory creation, staging write, fsync, rename, or removal failure.
    pub fn save(&mut self, dir: &Path) -> io::Result<()> {
        for (((endpoint, unit), day), shard) in &mut self.0 {
            if !shard.dirty {
                continue;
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
