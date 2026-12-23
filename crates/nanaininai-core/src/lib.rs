//! Platform-independent core of Nanaininai.
//!
//! This crate contains no Windows-specific code. It provides the domain models,
//! IPv4/CIDR mathematics, validation rules, the LAN planner, the transparent
//! health scorer, structured JSONL logging and the service abstraction traits
//! that the Windows platform layer implements.

pub mod abstractions;
pub mod configuration;
pub mod diagnostics;
pub mod error;
pub mod logging;
pub mod models;
pub mod network;
pub mod version;

pub use error::{CoreError, CoreResult};
