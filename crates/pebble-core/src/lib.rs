//! Pebble's core: no OS or UI code, so it builds and tests with plain `cargo test`.

pub mod agent;
pub mod command;
pub mod gate;
pub mod observe;
pub mod queue;
pub mod runner;
pub mod state;
pub mod stop;
pub mod trace;

pub use state::State;
