//! Application services: diagnostics, fixes, Prepare-PC, Check LAN, discovery
//! safety and the composition root (`AgentContext`).
//!
//! The CLI and the TUI use the same services and the same `AgentContext`.

pub mod agent_context;
pub mod check_lan;
pub mod diagnostic_engine;
pub mod discovery;
pub mod fix_service;
pub mod mock;
pub mod platform;
pub mod prepare_pc;

pub use agent_context::{AgentContext, PlatformBundle};
pub use check_lan::{CheckLanService, LanReport};
pub use diagnostic_engine::DiagnosticService;
pub use discovery::{sanitize_scan_cidr, scan_subnet};
pub use fix_service::FixService;
pub use platform::Platform;
pub use prepare_pc::{PrepareOutcome, PrepareResult, PrepareWorkflow};
