//! @brief Read-only RTU measurement transactions carried unchanged by a TCP stream.
//! @satisfies REQ-089 REQ-090 REQ-091
use std::io::{self, Read, Write};
use std::net::TcpStream;
use std::time::{Duration, Instant};

/// @brief Ordered raw record layout: input-register address, display name, unit, multiplier, additive flag.
pub(super) const METRICS: [(u16, &str, &str, f64, bool); 14] = [
    (0, "Voltage", "V", 1., false),
    (6, "Current", "A", 1., true),
    (12, "Active power", "W", 1., true),
    (18, "Apparent power", "VA", 1., false),
    (24, "Reactive power", "var", 1., false),
    (30, "Power factor", "", 1., false),
    (36, "Phase angle", "°", 1., false),
    (70, "Frequency", "Hz", 1., false),
    (72, "Imported active energy", "Wh", 1000., true),
    (74, "Exported active energy", "Wh", 1000., true),
    (76, "Imported reactive energy", "varh", 1000., false),
    (78, "Exported reactive energy", "varh", 1000., false),
    (342, "Total active energy", "Wh", 1000., true),
    (344, "Total reactive energy", "varh", 1000., false),
];

/// @brief Compute the low-byte-first RTU checksum over header and payload.
fn crc(bytes: &[u8]) -> u16 {
    let mut value = 0xffff;
    for &byte in bytes {
        value ^= u16::from(byte);
        for _ in 0..8 {
            value = if value & 1 == 0 {
                value >> 1
            } else {
                (value >> 1) ^ 0xa001
            };
        }
    }
    value
}

/// @brief Accumulate a fragmented reply within one absolute transaction deadline.
fn receive(stream: &mut TcpStream, mut target: &mut [u8], deadline: Instant) -> io::Result<()> {
    while !target.is_empty() {
        let remaining = deadline.saturating_duration_since(Instant::now());
        if remaining.is_zero() {
            return Err(io::ErrorKind::TimedOut.into());
        }
        stream.set_read_timeout(Some(remaining))?;
        let n = stream.read(target)?;
        if n == 0 {
            return Err(io::ErrorKind::UnexpectedEof.into());
        }
        target = &mut target[n..];
    }
    Ok(())
}

/// @brief Read two registers; a valid exception or nonfinite value denotes missing data.
/// @return Native-scale value, or transport/framing error requiring stream disposal.
pub(super) fn read_metric(
    stream: &mut TcpStream,
    unit: u8,
    register: u16,
) -> io::Result<Option<f32>> {
    let deadline = Instant::now() + Duration::from_millis(650);
    let [hi, lo] = register.to_be_bytes();
    let mut request = [unit, 4, hi, lo, 0, 2, 0, 0];
    let checksum = crc(&request[..6]).to_le_bytes();
    request[6..].copy_from_slice(&checksum);
    stream.write_all(&request)?;
    let mut reply = [0; 9];
    receive(stream, &mut reply[..3], deadline)?;
    let size = match (reply[0] == unit, reply[1], reply[2]) {
        (true, 4, 4) => 9,
        (true, 0x84, _) => 5,
        _ => {
            return Err(io::Error::new(
                io::ErrorKind::InvalidData,
                "unexpected RTU header",
            ))
        }
    };
    receive(stream, &mut reply[3..size], deadline)?;
    if crc(&reply[..size]) != 0 {
        return Err(io::Error::new(
            io::ErrorKind::InvalidData,
            "invalid RTU checksum",
        ));
    }
    let value = f32::from_be_bytes([reply[3], reply[4], reply[5], reply[6]]);
    Ok((size == 9 && value.is_finite()).then_some(value))
}
