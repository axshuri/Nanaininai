//! Shared test fixtures: a fully mocked `AgentContext` backed by a real
//! `LogService` and `ProfileStore` in an isolated temporary directory.

use std::path::PathBuf;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::Arc;

use nanaininai_core::configuration::ProfileStore;
use nanaininai_core::logging::{LogService, LogSink};
use nanaininai_services::mock::{MockPlatform, MockState};
use nanaininai_services::{AgentContext, PlatformBundle};

static COUNTER: AtomicUsize = AtomicUsize::new(0);

/// Creates a fresh unique temporary directory for a test.
pub fn temp_dir(tag: &str) -> PathBuf {
    let n = COUNTER.fetch_add(1, Ordering::SeqCst);
    let dir = std::env::temp_dir().join("nanaininai-tests").join(format!(
        "{}-{}-{}",
        std::process::id(),
        tag,
        n
    ));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).expect("create temp test directory");
    dir
}

/// Isolated application context around a mock platform.
pub struct TestEnv {
    pub ctx: Arc<AgentContext>,
    pub mock: MockPlatform,
    pub dir: PathBuf,
    pub log: Arc<LogService>,
}

impl TestEnv {
    /// Builds a context from the given mock state.
    pub fn with_state(state: MockState) -> Self {
        let dir = temp_dir("env");
        let log = Arc::new(LogService::new(Some(&dir)));
        let profiles = Arc::new(ProfileStore::open_at(dir.join("profiles.json")));
        let mock = MockPlatform::new(state);
        let log_sink: Arc<dyn LogSink> = log.clone();
        let bundle: PlatformBundle = mock.bundle_with_log(Some(log_sink.clone()));
        let ctx = AgentContext::with_profiles(bundle, log_sink, profiles);
        Self {
            ctx,
            mock,
            dir,
            log,
        }
    }

    /// Builds a healthy single-PC LAN fixture (192.168.10.10/24, gateway .1).
    pub fn healthy() -> Self {
        Self::with_state(MockState::healthy_lan())
    }
}

/// A healthy fixture with several problems that Prepare-PC can fix.
pub fn unhealthy_state() -> MockState {
    let mut s = MockState::healthy_lan();
    s.smb.server_running = false;
    s.smb.file_sharing_enabled = Some(false);
    s.smb.network_discovery_enabled = Some(false);
    s.smb.smb1_supported = false;
    if let Some(rule) = s
        .required_rules
        .iter_mut()
        .find(|(display, _)| display.contains("SMB-In"))
        .and_then(|(_, r)| r.as_mut())
    {
        rule.enabled = false;
    }
    if let Some(adapter) = s.system_info.adapters.iter_mut().find(|a| a.is_primary) {
        adapter.network_category = Some("Public".into());
    }
    s
}
