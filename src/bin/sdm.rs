//! @file sdm.rs
//! @brief Binary entry of the `sdm` short-name target.
//! @details Invokes the shared library dispatch of
//!          `eastronsdmmonitor::core::run`, the identical entry of the
//!          long-name binary `src/main.rs`, so the deployed `sdm`
//!          binary behaves exactly like `eastronsdmmonitor` (DES-003,
//!          REQ-048, A-11).
//! @satisfies DES-003 REQ-048

/// @brief Execute the `sdm` CLI with the process arguments.
/// @details Delegates to `eastronsdmmonitor::core::run`; the process never
///          returns from this function because it terminates through
///          `std::process::exit` with the dispatch exit code.
/// @return Never returns normally; the process exit status is the CLI exit code.
/// @satisfies DES-003 REQ-048
fn main() {
    std::process::exit(eastronsdmmonitor::core::run());
}
