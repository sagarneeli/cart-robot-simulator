//! Everything the cart knows and decides.
//!
//! This crate must never depend on `sim`: that is what stops a driver from
//! reading where the shopper really is.

pub mod bug2;
pub mod drivers;
pub mod grid;
pub mod localize;
pub mod math;
pub mod robot;
pub mod safety;
pub mod search;
pub mod track;
pub mod types;
pub mod wriggle;

pub use types::*;
