//! @file meter.rs
//! @brief Modbus RTU input-register read and single-coil write transactions carried unchanged by a TCP stream.
//! @details Implements the client side of the RTU framing over a byte stream:
//!          function `0x04` (two input registers per meter quantity) and
//!          function `0x05` (Write Single Coil for physical RS-485 alarm control),
//!          with request assembly, CRC-16/MODBUS computation, deadline-bounded
//!          reception of fragmented replies, and strict reply validation
//!          (REQ-089, REQ-090, REQ-107, REQ-108). No Modbus TCP MBAP header is
//!          added or expected: the gateway forwards the RTU frame verbatim. The
//!          transaction table `METRICS` lists every collected quantity with its
//!          register address, display name, unit, display multiplier, and
//!          additive flag (REQ-091). Complexity: O(bytes) per transaction.
//! @satisfies REQ-089 REQ-090 REQ-091 REQ-107 REQ-108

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

/// @brief Modbus RTU coil ON payload (`0xFF00`) for function `0x05` (REQ-107).
pub const COIL_ON: u16 = 0xff00;

/// @brief Modbus RTU coil OFF payload (`0x0000`) for function `0x05` (REQ-108).
pub const COIL_OFF: u16 = 0x0000;

/// @brief Format raw RTU frame bytes as uppercase space-separated hexadecimal octets.
/// @details Used for diagnostic tracing under `DebugSection::Modbus` (REQ-112).
///          Complexity: O(bytes length).
/// @param bytes Frame bytes to format.
/// @return Uppercase hex representation, for example `05 05 00 00 FF 00 8D B2`.
pub fn format_hex(bytes: &[u8]) -> String {
    bytes
        .iter()
        .map(|byte| format!("{byte:02X}"))
        .collect::<Vec<String>>()
        .join(" ")
}

/// @brief Write a single Modbus RTU coil (function `0x05`) on one RS-485 unit.
/// @details Sends `[unit, 0x05, coil_hi, coil_lo, value_hi, value_lo, crc_lo, crc_hi]`
///          where `value` is `0xFF00` when `active` is `true` and `0x0000` otherwise
///          (REQ-107, REQ-108). Reads the reply within `TRANSACTION_TIMEOUT`, validates
///          unit, function (`0x05` echo or `0x85` exception), CRC-16/MODBUS checksum,
///          and exact echoed coil address and value. Any framing, checksum, echo, or
///          exception mismatch returns `Err(InvalidData)` so the shared bus drops and
///          re-establishes the TCP session (REQ-089). Complexity: O(1) per transaction.
/// @param stream Persistent TCP session carrying the RS-485 bus.
/// @param unit Modbus slave address of the physical alarm device (1..=247).
/// @param coil Zero-based Modbus coil address.
/// @param active `true` to energize (`0xFF00`), `false` to de-energize (`0x0000`).
/// @return `Ok(())` when the device echoed the exact write frame with a valid CRC16.
/// @exception io::Error `TimedOut` at deadline, `UnexpectedEof` on close, or `InvalidData`
///            on header, echo, exception, or CRC16 failure.
/// @satisfies REQ-089 REQ-107 REQ-108
pub fn write_single_coil(
    stream: &mut TcpStream,
    unit: u8,
    coil: u16,
    active: bool,
) -> io::Result<()> {
    let deadline = Instant::now() + TRANSACTION_TIMEOUT;
    let [coil_hi, coil_lo] = coil.to_be_bytes();
    let [val_hi, val_lo] = if active { COIL_ON } else { COIL_OFF }.to_be_bytes();
    let mut request = [unit, 5, coil_hi, coil_lo, val_hi, val_lo, 0, 0];
    let checksum = crc(&request[..6]).to_le_bytes();
    request[6..].copy_from_slice(&checksum);
    stream.write_all(&request)?;
    let mut reply = [0_u8; 8];
    receive(stream, &mut reply[..3], deadline)?;
    let size = match (reply[0] == unit, reply[1]) {
        (true, 5) => 8,
        (true, 0x85) => 5,
        _ => {
            return Err(io::Error::new(
                io::ErrorKind::InvalidData,
                "unexpected RTU coil header",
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
    if size == 5 {
        return Err(io::Error::new(
            io::ErrorKind::InvalidData,
            format!("modbus coil exception code {}", reply[2]),
        ));
    }
    if reply[..6] != request[..6] {
        return Err(io::Error::new(
            io::ErrorKind::InvalidData,
            "unexpected RTU coil echo",
        ));
    }
    Ok(())
}
