//! The parts of Go's `services/` that don't cross the bridge: the saved state and
//! dates. Text handling (quantities, groceries, mentions, search) is in
//! `services-rs`.

#![forbid(unsafe_code)]

pub mod days;
pub mod state;
