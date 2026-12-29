// SPDX-License-Identifier: LicenseRef-MIT-Credit

//! Standalone force-feedback WebSocket bridge (`ws://127.0.0.1:18500`) and UDP telemetry relay.

#![deny(unsafe_code)]

pub mod cli;
pub mod inspect;
pub mod relay;
pub mod wheel;

/// Package version printed by `--version`.
pub const VERSION: &str = env!("CARGO_PKG_VERSION");
