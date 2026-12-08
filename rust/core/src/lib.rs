//! The parts of Go's `services/` that don't cross the bridge: the saved state and
//! dates. Text handling (quantities, groceries, mentions, search) is the
//! `carrot-text` crate, re-exported as [`text`].

#![forbid(unsafe_code)]

pub mod days;
pub mod state;
pub use carrot_text as text;
