//! @file meter.rs
//! @brief Read-only Modbus RTU input-register transactions carried unchanged by a TCP stream.
//! @details Implements the client side of the RTU framing over a byte stream (function `0x04`,
//!          two registers per transaction): request assembly, CRC-16/MODBUS computation,
//!          deadline-bounded reception of fragmented replies, and the validation chain
//!          unit -> function -> byte count -> CRC16 -> finite binary32 (REQ-089, REQ-090).
//!          No Modbus TCP MBAP header is added or expected: the gateway forwards the RTU
//!          frame verbatim. The transaction table `METRICS` lists every collected quantity with
//!          its register address, display name, unit, display multiplier, and additive flag
//!          (REQ-091). Complexity: O(bytes) per transaction.
//! @satisfies REQ-089 REQ-090 REQ-091

use std::io::{self, Read, Write};
use std::net::TcpStream;
use std::time::{Duration, Instant};

/// @brief Ordered transaction table of the collected quantities (REQ-091).
/// @details Tuple layout: `(input-register address, display name, unit label, display
///          multiplier, additive flag)`. Addresses follow the Eastron SDM input-register
///          map; energies are stored by the meter in kWh and scaled to Wh (or varh) by the
///          multiplier; only additive quantities take part in cross-meter totals (REQ-097).
///          The index of an entry is the position of its value inside a history record.
pub const METRICS: [(u16, &str, &str, f64, bool); 14] = [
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

/// @brief Absolute budget of one request/response transaction.
/// @details Covers the request write, the meter turn-around, and the full reply; a reply
///          that is incomplete at the deadline is a transport error.
pub const TRANSACTION_TIMEOUT: Duration = Duration::from_millis(650);

/// @brief Compute the CRC-16/MODBUS checksum of a frame.
/// @details Polynomial `0xA001` (reflected `0x8005`), initial value `0xFFFF`, no final XOR;
///          the caller appends the result low byte first (REQ-090). Complexity: O(length).
/// @param bytes Frame bytes covered by the checksum (everything except the checksum itself).
/// @return Checksum value; the check value of the ASCII string `123456789` is `0x4B37`.
pub fn crc(bytes: &[u8]) -> u16 {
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

/// @brief Accumulate a possibly fragmented reply within one absolute transaction deadline.
/// @details Each read is bounded by the time left before `deadline`; the socket read timeout
///          expires as `WouldBlock` on Linux and is normalized to `TimedOut` so every platform
///          reports one deadline kind; a peer that closes the stream yields `UnexpectedEof`.
///          Complexity: O(target length).
/// @param stream Session carrying the reply; its read timeout is updated per call.
/// @param target Destination buffer, consumed from the front as bytes arrive.
/// @param deadline Instant after which the incomplete reply is abandoned.
/// @return `Ok(())` once `target` is filled.
/// @exception io::Error `TimedOut` at the deadline, or the read failure of the stream.
fn receive(stream: &mut TcpStream, mut target: &mut [u8], deadline: Instant) -> io::Result<()> {
    while !target.is_empty() {
        let remaining = deadline.saturating_duration_since(Instant::now());
        if remaining.is_zero() {
            return Err(io::ErrorKind::TimedOut.into());
        }
        stream.set_read_timeout(Some(remaining))?;
        let n = match stream.read(target) {
            Ok(n) => n,
            Err(e) if e.kind() == io::ErrorKind::WouldBlock => {
                return Err(io::ErrorKind::TimedOut.into());
            }
            Err(e) => return Err(e),
        };
        if n == 0 {
            return Err(io::ErrorKind::UnexpectedEof.into());
        }
        target = &mut target[n..];
    }
    Ok(())
}

/// @brief Read one two-register quantity from one meter unit.
/// @details Sends `unit, 0x04, address, 0x0002, CRC16`, then validates the reply in order:
/// echoed unit and function, byte count (`4`) or exception function (`0x84`), CRC16 over the
/// whole frame, and finiteness of the big-endian binary32 value (REQ-090). A valid exception
/// reply or a non-finite value yields `Ok(None)` (quantity unavailable); every other
/// mismatch yields `Err(InvalidData)`, signalling that the session is desynchronized and
/// must be discarded by the caller (REQ-089). Complexity: O(1) per transaction.
/// @param stream Persistent session of the endpoint carrying the unit.
/// @param unit Modbus slave address of the meter (1..=247).
/// @param register Input-register address of the quantity.
/// @return `Ok(Some(value))` in native register scale, `Ok(None)` when unavailable.
/// @exception io::Error `TimedOut` when the reply is incomplete at the deadline,
///            `UnexpectedEof` when the peer closes, `InvalidData` on unit, function,
///            or CRC16 mismatch.
/// @satisfies REQ-089 REQ-090
pub fn read_metric(stream: &mut TcpStream, unit: u8, register: u16) -> io::Result<Option<f32>> {
    let deadline = Instant::now() + TRANSACTION_TIMEOUT;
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
