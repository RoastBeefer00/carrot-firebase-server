//! Echo's in-memory rate limiter: a token bucket per client address.

use std::collections::HashMap;
use std::sync::{Mutex, PoisonError};
use std::time::{Duration, Instant};

/// A client unseen for this long is forgotten.
const EXPIRES: Duration = Duration::from_secs(180);

pub(crate) struct RateLimiter {
    per_second: f64,
    burst: f64,
    buckets: Mutex<Buckets>,
}

struct Buckets {
    clients: HashMap<String, (f64, Instant)>,
    cleaned: Instant,
}

impl RateLimiter {
    pub(crate) fn new(per_second: f64, burst: f64) -> Self {
        Self {
            per_second,
            burst,
            buckets: Mutex::new(Buckets {
                clients: HashMap::new(),
                cleaned: Instant::now(),
            }),
        }
    }

    pub(crate) fn allow(&self, client: &str) -> bool {
        self.allow_at(client, Instant::now())
    }

    fn allow_at(&self, client: &str, now: Instant) -> bool {
        let mut buckets = self.buckets.lock().unwrap_or_else(PoisonError::into_inner);
        if now.saturating_duration_since(buckets.cleaned) > EXPIRES {
            buckets
                .clients
                .retain(|_, (_, seen)| now.saturating_duration_since(*seen) <= EXPIRES);
            buckets.cleaned = now;
        }
        let (tokens, seen) = buckets
            .clients
            .entry(client.to_string())
            .or_insert((self.burst, now));
        let earned = now.saturating_duration_since(*seen).as_secs_f64() * self.per_second;
        *tokens = (*tokens + earned).min(self.burst);
        *seen = now;
        let allowed = *tokens >= 1.0;
        if allowed {
            *tokens -= 1.0;
        }
        allowed
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_burst_then_a_steady_rate_per_client() {
        let limiter = RateLimiter::new(20.0, 20.0);
        let start = Instant::now();
        assert!((0..20).all(|_| limiter.allow_at("a", start)));
        assert!(!limiter.allow_at("a", start));
        assert!(limiter.allow_at("b", start));
        assert!(limiter.allow_at("a", start + Duration::from_millis(60)));
        assert!(!limiter.allow_at("a", start + Duration::from_millis(60)));
    }
}
