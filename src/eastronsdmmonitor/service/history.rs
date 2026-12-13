//! @brief In-memory time series with atomic per-meter UTC-day checkpoints.
//! @satisfies REQ-092 REQ-093 REQ-094
use super::meter::METRICS;
use crate::eastronsdmmonitor::version_check::civil_from_days;
use std::collections::{BTreeMap, VecDeque};
use std::fs::{self, File};
use std::io::{self, BufReader, BufWriter, Read, Write};
use std::net::SocketAddr;
use std::path::{Path, PathBuf};

/// @brief Stable device key, independent of display order.
pub(super) type Device = (SocketAddr, u8);
/// @brief Native register-pair floats; NaN denotes an unavailable channel.
pub(super) type Values = [f32; METRICS.len()];
/// @brief UTC epoch and unscaled measurements.
pub(super) type Sample = (i64, Values);
/// @brief Seconds per UTC day.
const DAY: i64 = 86400;
/// @brief Binary record width: big-endian timestamp followed by ordered binary32 values.
const WIDTH: usize = 8 + METRICS.len() * 4;

/// @brief Subtract calendar months in UTC, clamping the day to the destination month's end.
pub(super) fn cutoff(now: i64, months: u16) -> i64 {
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

/// @brief Checkpoint unit; empty dirty shards are pending deletions.
#[derive(Default)]
struct Shard {
    /// @brief Chronologically ordered samples.
    rows: VecDeque<Sample>,
    /// @brief In-memory content differs from disk.
    dirty: bool,
}

/// @brief Device-indexed day shards; only the acquisition thread owns historical data.
#[derive(Default)]
pub(super) struct History(BTreeMap<(Device, i64), Shard>);

impl History {
    /// @brief Load versioned shard files; reject truncated records rather than overwriting damaged history.
    pub(super) fn load(dir: &Path) -> io::Result<Self> {
        let mut history = Self::default();
        let entries = match fs::read_dir(dir) {
            Ok(entries) => entries,
            Err(e) if e.kind() == io::ErrorKind::NotFound => return Ok(history),
            Err(e) => return Err(e),
        };
        for entry in entries {
            let path = entry?.path();
            if path.extension().and_then(|v| v.to_str()) != Some("v1") {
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

    /// @brief Insert an acquired sample into its device/day partition.
    pub(super) fn insert(&mut self, device: Device, sample: Sample) {
        let shard = self
            .0
            .entry((device, sample.0.div_euclid(DAY)))
            .or_default();
        let pos = shard.rows.partition_point(|row| row.0 <= sample.0);
        shard.rows.insert(pos, sample);
        shard.dirty = true;
    }

    /// @brief Remove expired samples and schedule affected files for replacement or deletion.
    pub(super) fn expire(&mut self, cutoff: i64) {
        for ((_, day), shard) in &mut self.0 {
            if *day <= cutoff.div_euclid(DAY) {
                while shard.rows.front().is_some_and(|row| row.0 < cutoff) {
                    shard.rows.pop_front();
                    shard.dirty = true;
                }
            }
        }
    }

    /// @brief Latest retained observation or None before first successful acquisition.
    pub(super) fn latest(&self, device: Device) -> Option<&Sample> {
        self.0
            .range((device, i64::MIN)..=(device, i64::MAX))
            .rev()
            .find_map(|(_, shard)| shard.rows.back())
    }

    /// @brief Replace dirty files only; failure preserves dirty flags for retry.
    pub(super) fn save(&mut self, dir: &Path) -> io::Result<()> {
        for (((endpoint, unit), day), shard) in &mut self.0 {
            if !shard.dirty {
                continue;
            }
            fs::create_dir_all(dir)?;
            let path = dir.join(format!("{endpoint}_{unit}_{day}.v1"));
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

/// @brief Stream one shard to a sibling file, sync and atomically replace its checkpoint.
fn checkpoint(path: &Path, shard: &Shard) -> io::Result<()> {
    let staging: PathBuf = path.with_extension("pending");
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
