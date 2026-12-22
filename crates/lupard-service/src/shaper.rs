//! Aggregate per-app shaping decisions and byte accounting.
//! Pure logic: the Windows layer feeds packets in and releases them when
//! this module says so, which keeps the policy testable on any platform.

use crate::packet::Direction;
use crate::protocol::normalize_path;
use lupard_core::TokenBucket;
use std::collections::HashMap;
use std::time::{Duration, Instant};

pub const MAX_QUEUE_BYTES: usize = 4 * 1024 * 1024;
pub const MAX_DELAY: Duration = Duration::from_secs(2);

#[derive(Default, Clone, Copy, Debug)]
pub struct Counters {
    pub download_bytes: u64,
    pub upload_bytes: u64,
    pub window_download: u64,
    pub window_upload: u64,
}

pub struct Shaper {
    buckets: HashMap<(String, bool), TokenBucket>,
    rates: HashMap<(String, bool), u64>,
    pub counters: HashMap<String, Counters>,
    queued_bytes: usize,
    last_refill: Instant,
    window_start: Instant,
}

impl Shaper {
    pub fn new() -> Self {
        Self { buckets: HashMap::new(), rates: HashMap::new(), counters: HashMap::new(),
               queued_bytes: 0, last_refill: Instant::now(), window_start: Instant::now() }
    }

    pub fn set_limit(&mut self, path: &str, direction: Direction, bits_per_second: Option<u64>) {
        let key = (normalize_path(path), direction == Direction::Download);
        match bits_per_second {
            Some(bps) if bps > 0 => {
                let bytes = (bps / 8).max(1);
                if self.rates.get(&key) != Some(&bytes) {
                    self.rates.insert(key.clone(), bytes);
                    self.buckets.insert(key, TokenBucket::new(bytes, Duration::from_millis(250)));
                }
            }
            _ => { self.rates.remove(&key); self.buckets.remove(&key); }
        }
    }

    pub fn has_limits(&self) -> bool { !self.rates.is_empty() }

    pub fn seed_usage(&mut self, totals: &HashMap<String, u64>) {
        for (path, total) in totals {
            self.counters.entry(path.clone()).or_default().download_bytes = *total;
        }
    }

    /// Record a packet and return how long to hold it before reinjection.
    /// `None` means drop it (queue full or delay beyond the bound) so a
    /// stalled app can never grow memory without limit.
    pub fn admit(&mut self, path: &str, direction: Direction, bytes: usize) -> Option<Duration> {
        let now = Instant::now();
        let elapsed = now.duration_since(self.last_refill);
        self.last_refill = now;
        for bucket in self.buckets.values_mut() { bucket.refill(elapsed); }

        let key_path = normalize_path(path);
        let counter = self.counters.entry(key_path.clone()).or_default();
        match direction {
            Direction::Download => { counter.download_bytes += bytes as u64; counter.window_download += bytes as u64; }
            Direction::Upload => { counter.upload_bytes += bytes as u64; counter.window_upload += bytes as u64; }
        }

        let key = (key_path, direction == Direction::Download);
        let Some(bucket) = self.buckets.get_mut(&key) else { return Some(Duration::ZERO) };
        let delay = bucket.consume(bytes as u64);
        if delay == Duration::ZERO { return Some(Duration::ZERO); }
        if delay > MAX_DELAY || self.queued_bytes + bytes > MAX_QUEUE_BYTES { return None; }
        self.queued_bytes += bytes;
        Some(delay)
    }

    pub fn released(&mut self, bytes: usize) {
        self.queued_bytes = self.queued_bytes.saturating_sub(bytes);
    }

    /// Bits per second over the last accounting window; resets the window.
    pub fn take_rates(&mut self) -> HashMap<String, (u64, u64, u64)> {
        let secs = self.window_start.elapsed().as_secs_f64().max(0.001);
        self.window_start = Instant::now();
        self.counters.iter_mut().map(|(path, c)| {
            let down = ((c.window_download as f64 * 8.0) / secs) as u64;
            let up = ((c.window_upload as f64 * 8.0) / secs) as u64;
            let total = c.download_bytes + c.upload_bytes;
            c.window_download = 0; c.window_upload = 0;
            (path.clone(), (down, up, total))
        }).collect()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn unlimited_app_passes_and_counts() {
        let mut s = Shaper::new();
        assert_eq!(s.admit(r"C:\A.exe", Direction::Download, 1000), Some(Duration::ZERO));
        let rates = s.take_rates();
        assert_eq!(rates[r"c:\a.exe"].2, 1000);
    }
    #[test]
    fn limited_app_is_delayed_after_burst() {
        let mut s = Shaper::new();
        s.set_limit(r"C:\A.exe", Direction::Download, Some(8_000)); // 1000 B/s
        assert_eq!(s.admit(r"C:\A.exe", Direction::Download, 250), Some(Duration::ZERO));
        let delay = s.admit(r"C:\A.exe", Direction::Download, 500).unwrap();
        assert!(delay > Duration::ZERO);
    }
    #[test]
    fn directions_are_independent() {
        let mut s = Shaper::new();
        s.set_limit(r"C:\A.exe", Direction::Download, Some(8_000));
        assert_eq!(s.admit(r"C:\A.exe", Direction::Upload, 100_000), Some(Duration::ZERO));
    }
}
