use std::time::Duration;

/// A bounded token bucket for one application and one direction.
///
/// The bucket deliberately caps burst credit. A long idle period must not
/// let an application spend an unbounded burst that defeats the user's cap.
#[derive(Clone, Debug)]
pub struct TokenBucket {
    rate_bytes_per_second: u64,
    capacity_bytes: u64,
    tokens_bytes: f64,
}

impl TokenBucket {
    pub fn new(rate_bytes_per_second: u64, burst: Duration) -> Self {
        let capacity = ((rate_bytes_per_second as f64) * burst.as_secs_f64()).ceil() as u64;
        let capacity_bytes = capacity.max(1);
        Self {
            rate_bytes_per_second,
            capacity_bytes,
            tokens_bytes: capacity_bytes as f64,
        }
    }

    pub fn rate_bytes_per_second(&self) -> u64 {
        self.rate_bytes_per_second
    }

    pub fn refill(&mut self, elapsed: Duration) {
        if self.rate_bytes_per_second == 0 {
            self.tokens_bytes = 0.0;
            return;
        }
        let added = self.rate_bytes_per_second as f64 * elapsed.as_secs_f64();
        self.tokens_bytes = (self.tokens_bytes + added).min(self.capacity_bytes as f64);
    }

    /// Consume tokens for a packet. Returns the delay before the packet may
    /// be released; zero means it may be released immediately.
    pub fn consume(&mut self, bytes: u64) -> Duration {
        if self.rate_bytes_per_second == 0 {
            return Duration::MAX;
        }
        self.tokens_bytes -= bytes as f64;
        if self.tokens_bytes >= 0.0 {
            Duration::ZERO
        } else {
            Duration::from_secs_f64(-self.tokens_bytes / self.rate_bytes_per_second as f64)
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn burst_credit_is_bounded() {
        let mut bucket = TokenBucket::new(1_000, Duration::from_millis(250));
        assert_eq!(bucket.consume(250), Duration::ZERO);
        bucket.refill(Duration::from_secs(60));
        assert_eq!(bucket.consume(251), Duration::from_millis(1));
    }

    #[test]
    fn zero_rate_never_releases() {
        let mut bucket = TokenBucket::new(0, Duration::from_secs(1));
        assert_eq!(bucket.consume(1), Duration::MAX);
    }
}
