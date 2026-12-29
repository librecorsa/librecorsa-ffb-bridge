// SPDX-License-Identifier: LicenseRef-MIT-Credit

//! Lock-free hand-over from the simulation (or WebSocket bridge) to the real-time force loop: an
//! `rtrb` single-producer single-consumer ring of [`FfbSample`]s. The producer never blocks (a full
//! ring drops the sample); the consumer drains everything queued each tick and keeps the newest,
//! preserving every one-shot flag along the way.

#![forbid(unsafe_code)]

use rtrb::{Consumer, Producer, RingBuffer};

use crate::protocol::MAX_SUBFRAMES;

/// One force sample. `force` is −1..1 (+ = turn the rim right; the loop clamps whatever comes),
/// `kerb` and `abs` are 0..1. Optional physics subframes (`subframes[..subframe_count]`) are played
/// out one per RT tick before settling on `force`.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct FfbSample {
    pub force: f32,
    pub kerb: f32,
    pub abs: f32,
    /// Rev LED bits, lowest LED first
    pub rev_leds: u16,
    /// [`FfbSample::FLAG_TEST`] and the rest
    pub flags: u16,
    /// Number of valid entries in [`FfbSample::subframes`] (at most [`MAX_SUBFRAMES`])
    pub subframe_count: u8,
    /// Physics subframes since the previous message, oldest first
    pub subframes: [f32; MAX_SUBFRAMES],
}

impl Default for FfbSample {
    fn default() -> Self {
        Self { force: 0.0, kerb: 0.0, abs: 0.0, rev_leds: 0, flags: 0, subframe_count: 0, subframes: [0.0; MAX_SUBFRAMES] }
    }
}

impl FfbSample {
    /// Start the direction test
    pub const FLAG_TEST: u16 = 1;
    /// With [`FfbSample::FLAG_TEST`]: the inverted test (left first)
    pub const FLAG_TEST_INVERTED: u16 = 2;
    /// Forget the force now (`Z`)
    pub const FLAG_ZERO: u16 = 4;
    /// The flags that act once and must not be lost when samples are merged
    pub const ONE_SHOT: u16 = Self::FLAG_TEST | Self::FLAG_TEST_INVERTED | Self::FLAG_ZERO;

    /// A plain force sample with no subframes.
    #[must_use]
    pub const fn force(force: f32, kerb: f32, abs: f32) -> Self {
        Self { force, kerb, abs, rev_leds: 0, flags: 0, subframe_count: 0, subframes: [0.0; MAX_SUBFRAMES] }
    }

    /// A force sample carrying up to [`MAX_SUBFRAMES`] physics subframes.
    #[must_use]
    pub fn with_subframes(force: f32, kerb: f32, abs: f32, sub: &[f64]) -> Self {
        let mut s = Self::force(force, kerb, abs);
        let n = sub.len().min(MAX_SUBFRAMES);
        #[allow(clippy::cast_possible_truncation)]
        {
            s.subframe_count = n as u8;
            for (dst, &src) in s.subframes.iter_mut().zip(sub.iter().take(n)) {
                *dst = src as f32;
            }
        }
        s
    }

    /// Valid physics subframes carried by this sample.
    #[must_use]
    pub fn subframe_slice(&self) -> &[f32] {
        &self.subframes[..usize::from(self.subframe_count).min(MAX_SUBFRAMES)]
    }
}

/// The producing end.
pub struct FfbProducer(Producer<FfbSample>);

/// The consuming end (owned by the force loop).
pub struct FfbConsumer(Consumer<FfbSample>);

/// A ring of `capacity` samples.
#[must_use]
pub fn ffb_ring(capacity: usize) -> (FfbProducer, FfbConsumer) {
    let (p, c) = RingBuffer::new(capacity.max(1));
    (FfbProducer(p), FfbConsumer(c))
}

impl FfbProducer {
    /// Queues a sample; false when the ring is full (the sample is dropped: the loop is behind, and
    /// the next one is newer anyway).
    pub fn push(&mut self, sample: FfbSample) -> bool {
        self.0.push(sample).is_ok()
    }

    /// True once the consumer is gone.
    #[must_use]
    pub fn is_abandoned(&self) -> bool {
        self.0.is_abandoned()
    }
}

impl FfbConsumer {
    /// Takes every queued sample and returns the newest, carrying the one-shot flags of all of
    /// them; `None` when the ring was empty.
    pub fn drain_latest(&mut self) -> Option<FfbSample> {
        let mut latest: Option<FfbSample> = None;
        let mut flags = 0;
        while let Ok(s) = self.0.pop() {
            flags |= s.flags & FfbSample::ONE_SHOT;
            latest = Some(s);
        }
        latest.map(|mut s| {
            s.flags |= flags;
            s
        })
    }

    /// True once the producer is gone.
    #[must_use]
    pub fn is_abandoned(&self) -> bool {
        self.0.is_abandoned()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn drains_to_the_newest_keeping_one_shot_flags() {
        let (mut p, mut c) = ffb_ring(8);
        assert_eq!(c.drain_latest(), None);
        assert!(p.push(FfbSample { flags: FfbSample::FLAG_TEST, ..FfbSample::force(0.1, 0.0, 0.0) }));
        assert!(p.push(FfbSample { rev_leds: 3, ..FfbSample::with_subframes(0.2, 0.5, 0.0, &[0.12, 0.18]) }));
        let s = c.drain_latest().expect("two queued");
        assert_eq!((s.force, s.kerb, s.rev_leds), (0.2, 0.5, 3));
        assert_eq!(s.subframe_slice(), &[0.12_f32, 0.18_f32]);
        assert_eq!(s.flags, FfbSample::FLAG_TEST);
        assert_eq!(c.drain_latest(), None);
    }

    #[test]
    fn a_full_ring_drops_without_blocking() {
        let (mut p, mut c) = ffb_ring(2);
        assert!(p.push(FfbSample::force(0.1, 0.0, 0.0)));
        assert!(p.push(FfbSample::force(0.2, 0.0, 0.0)));
        assert!(!p.push(FfbSample::force(0.3, 0.0, 0.0)));
        assert_eq!(c.drain_latest().map(|s| s.force), Some(0.2));
        drop(p);
        assert!(c.is_abandoned());
    }
}
