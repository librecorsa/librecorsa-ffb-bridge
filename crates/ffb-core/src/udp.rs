// SPDX-License-Identifier: LicenseRef-MIT-Credit

//! Telemetry out: one page packet → one UDP datagram to a local or private LAN port.
//!
//! Browsers stream flat JSON telemetry around 60 Hz; [`TelemetrySender`] forwards each object byte
//! for byte to `<host>:<port>` (`127.0.0.1` unless `FFB_TELEMETRY_HOST` / `--telemetry-host` names
//! a private LAN IPv4 address), through a token bucket of [`TEL_RATE_PER_S`] tokens/s and as deep,
//! so a flooding page is capped at 120 datagrams/s. The UDP socket opens lazily on first send.

#![forbid(unsafe_code)]

use std::io;
use std::net::{Ipv4Addr, SocketAddrV4, UdpSocket};
use std::time::Instant;

use serde_json::Value;

use crate::protocol::{TEL_RATE_PER_S, parse_telemetry_host, telemetry_payload_of};

/// Outcome of one telemetry send attempt.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum TelemetrySend {
    /// Sent to this port.
    Sent(u16),
    /// Invalid port, or body is not a JSON object within the size cap.
    Invalid,
    /// Exceeded the 120/s rate bucket; dropped.
    RateLimited,
    /// Socket creation or send failed.
    Failed,
}

/// Token bucket: [`TEL_RATE_PER_S`] tokens/s, capacity equal to one second; starts full.
#[derive(Clone, Copy, Debug)]
pub struct TokenBucket {
    tokens: f64,
    rate_per_s: f64,
    last: Option<Instant>,
}

impl Default for TokenBucket {
    fn default() -> Self {
        Self::new(TEL_RATE_PER_S)
    }
}

impl TokenBucket {
    /// A full bucket of `rate_per_s` tokens refilled at that rate.
    #[must_use]
    pub const fn new(rate_per_s: f64) -> Self {
        Self { tokens: rate_per_s, rate_per_s, last: None }
    }

    /// Consumes one token at `now`; returns `false` when empty.
    pub fn take(&mut self, now: Instant) -> bool {
        if let Some(last) = self.last {
            let dt = now.saturating_duration_since(last).as_secs_f64();
            self.tokens = (self.tokens + dt * self.rate_per_s).min(self.rate_per_s);
        }
        self.last = Some(now);
        if self.tokens < 1.0 {
            return false;
        }
        self.tokens -= 1.0;
        true
    }
}

/// Forwards validated JSON telemetry objects over UDP.
#[derive(Debug)]
pub struct TelemetrySender {
    host: Ipv4Addr,
    socket: Option<UdpSocket>,
    bucket: TokenBucket,
    last_port: Option<u16>,
    errors_logged: bool,
}

impl TelemetrySender {
    /// Builds a sender from a raw `FFB_TELEMETRY_HOST` string; the returned `bool` is `true` when
    /// the host was rejected (falling back to `127.0.0.1`).
    #[must_use]
    pub fn from_env_value(raw: &str) -> (Self, bool) {
        let (host, rejected) = parse_telemetry_host(raw);
        (Self::new(host.parse().unwrap_or(Ipv4Addr::LOCALHOST)), rejected)
    }

    /// Builds a sender targeting `host`.
    #[must_use]
    pub const fn new(host: Ipv4Addr) -> Self {
        Self { host, socket: None, bucket: TokenBucket::new(TEL_RATE_PER_S), last_port: None, errors_logged: false }
    }

    /// Destination IPv4 address.
    #[must_use]
    pub const fn host(&self) -> Ipv4Addr {
        self.host
    }

    /// Last destination port sent to (useful for logging changes once).
    #[must_use]
    pub const fn last_port(&self) -> Option<u16> {
        self.last_port
    }

    /// Forwards one telemetry message (`port` as JSON value, `body` as raw JSON object string) at `now`.
    pub fn send_at(&mut self, now: Instant, port: &Value, body: &str) -> TelemetrySend {
        let Some((p, body)) = telemetry_payload_of(port, body) else { return TelemetrySend::Invalid };
        if !self.bucket.take(now) {
            return TelemetrySend::RateLimited;
        }
        match self.send_raw(p, body.as_bytes()) {
            Ok(()) => {
                self.last_port = Some(p);
                TelemetrySend::Sent(p)
            }
            Err(_) => {
                self.errors_logged = true;
                TelemetrySend::Failed
            }
        }
    }

    /// Forwards one telemetry message at `Instant::now()`.
    pub fn send(&mut self, port: &Value, body: &str) -> TelemetrySend {
        self.send_at(Instant::now(), port, body)
    }

    fn send_raw(&mut self, port: u16, body: &[u8]) -> io::Result<()> {
        if self.socket.is_none() {
            self.socket = Some(UdpSocket::bind(SocketAddrV4::new(Ipv4Addr::UNSPECIFIED, 0))?);
        }
        let socket = self.socket.as_ref().ok_or_else(|| io::Error::other("no socket"))?;
        socket.send_to(body, SocketAddrV4::new(self.host, port)).map(|_| ())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::time::Duration;

    #[test]
    fn bucket_refills_at_its_rate() {
        let t0 = Instant::now();
        let mut b = TokenBucket::default();
        let burst = (0..200).filter(|_| b.take(t0)).count();
        assert_eq!(burst, 120);
        let later = t0 + Duration::from_millis(500);
        let refill = (0..200).filter(|_| b.take(later)).count();
        assert_eq!(refill, 60);
        // A steady 60 Hz page never hits the cap
        let mut steady = TokenBucket::default();
        assert!((0..600u32).all(|i| steady.take(t0 + Duration::from_micros(u64::from(i) * 16_667))));
    }
}
