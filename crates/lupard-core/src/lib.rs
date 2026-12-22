//! Shared Lupard policy core.
//!
//! This crate intentionally has no operating-system dependencies so the same
//! rule, quota, and rate-limiting logic can be tested on any platform and
//! reused by the Windows service and the future Android engine.

pub mod policy;
pub mod quota;
pub mod token_bucket;

pub use policy::{AccessMode, AppId, AppRule, Direction, QuotaAction, QuotaPeriod, QuotaRule};
pub use quota::{QuotaDecision, QuotaTracker};
pub use token_bucket::TokenBucket;
