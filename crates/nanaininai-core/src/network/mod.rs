//! IPv4 / CIDR mathematics, validation, planning and strict input rules.

pub mod ip_math;
pub mod ip_planner;
pub mod ip_validator;
pub mod strict_input;

pub use ip_math::IpMath;
pub use ip_planner::{AllocationEntry, AllocationPlan, IpPlanner};
pub use ip_validator::{IpValidator, ValidationResult};
pub use strict_input::StrictInput;

/// Maximum scan size: a /22 (1,022 usable addresses). Scanning is never wider.
pub const MAX_SCAN_PREFIX: u8 = 22;
