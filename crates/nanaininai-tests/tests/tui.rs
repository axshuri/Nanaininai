//! TUI tests: all 13 screens render with live data from the mocked services,
//! navigation and dialogs work, and elevation/confirmation gates are enforced.

use std::time::Duration;

use crossterm::event::{KeyCode, KeyEvent, KeyModifiers};
use nanaininai_tests::{unhealthy_state, TestEnv};
use nanaininai_tui::app::{App, PendingAction};
use nanaininai_tui::dialogs::Modal;
use nanaininai_tui::draw_app;
use nanaininai_tui::screens::ScreenId;
use ratatui::backend::TestBackend;
use ratatui::Terminal;

fn key(code: KeyCode) -> KeyEvent {
    KeyEvent::new(code, KeyModifiers::NONE)
}

fn wait_for_tasks(app: &mut App) {
    for _ in 0..400 {
        app.poll_messages();
        if app.pending_tasks == 0 {
            break;
        }
        std::thread::sleep(Duration::from_millis(5));
    }
    app.poll_messages();
}

fn draw(app: &App) {
    let mut terminal = Terminal::new(TestBackend::new(140, 45)).unwrap();
    draw_app(app, &mut terminal);
}

#[test]
fn all_thirteen_screens_render_with_live_data() {
    let env = TestEnv::with_state(unhealthy_state());
    let mut app = App::new(env.ctx.clone());
    wait_for_tasks(&mut app);
    assert_eq!(ScreenId::ALL.len(), 13);
    for id in ScreenId::ALL {
        app.set_screen(id);
        wait_for_tasks(&mut app);
        draw(&app);
    }
    // Dashboard data arrived from the background loader.
    assert!(
        app.dashboard.system.is_some(),
        "dashboard should have live system info"
    );
    assert!(
        app.dashboard.health.is_some(),
        "dashboard should have a health score"
    );
    // Diagnostics loaded when the screen was opened.
    assert!(!app.diagnostics.results.is_empty());
    assert!(app.diagnostics.health.is_some());
}

#[test]
fn sidebar_navigation_and_help_modal() {
    let env = TestEnv::healthy();
    let mut app = App::new(env.ctx.clone());
    wait_for_tasks(&mut app);
    assert_eq!(app.active, ScreenId::Dashboard);
    app.handle_key(key(KeyCode::Down));
    app.handle_key(key(KeyCode::Enter));
    assert_eq!(app.active, ScreenId::Network);
    assert!(app.focus_content);
    app.handle_key(key(KeyCode::Tab));
    assert!(!app.focus_content);
    app.handle_key(key(KeyCode::Char('5')));
    assert_eq!(app.active, ScreenId::Diagnostics);
    app.handle_key(key(KeyCode::Char('?')));
    match &app.modal {
        Some(Modal::Help { title, body }) => {
            assert_eq!(title, "Diagnostics");
            assert!(body.contains("DIAGNOSTICS"));
        }
        other => panic!("expected help modal, got {other:?}"),
    }
    app.handle_key(key(KeyCode::Esc));
    assert!(app.modal.is_none());
    app.handle_key(key(KeyCode::Char('q')));
    assert!(matches!(app.modal, Some(Modal::ConfirmQuit)));
    app.handle_key(key(KeyCode::Char('y')));
    assert!(app.should_quit);
}

#[test]
fn network_apply_in_limited_mode_shows_elevation_dialog_and_changes_nothing() {
    let env = TestEnv::healthy();
    env.mock.state().elevated = false;
    let mut app = App::new(env.ctx.clone());
    wait_for_tasks(&mut app);
    app.set_screen(ScreenId::Network);
    wait_for_tasks(&mut app);
    assert!(!app.network.adapters.is_empty(), "adapters should load");
    assert_eq!(app.network.fields[0].value, "192.168.10.10");
    // Move focus to the Apply row (index 9) and activate it.
    app.focus_content = true;
    for _ in 0..9 {
        app.handle_key(key(KeyCode::Down));
    }
    assert_eq!(app.network.focus, 9);
    app.handle_key(key(KeyCode::Enter));
    match &app.modal {
        Some(Modal::Elevation { .. }) => {}
        other => panic!("expected elevation dialog, got {other:?}"),
    }
    assert!(env.mock.state().calls.is_empty());
    // Continue in read-only mode closes the dialog without quitting.
    let modal = app.modal.take().unwrap();
    app.modal = Some(modal);
    app.handle_key(key(KeyCode::Char('c')));
    assert!(app.modal.is_none());
    assert!(!app.should_quit);
    assert!(env.mock.state().calls.is_empty());
}

#[test]
fn network_apply_in_admin_mode_requires_confirmation_then_applies() {
    let env = TestEnv::healthy();
    let mut app = App::new(env.ctx.clone());
    wait_for_tasks(&mut app);
    app.set_screen(ScreenId::Network);
    wait_for_tasks(&mut app);
    app.focus_content = true;
    for _ in 0..9 {
        app.handle_key(key(KeyCode::Down));
    }
    app.handle_key(key(KeyCode::Enter));
    match &app.modal {
        Some(Modal::Confirm { title, action, .. }) => {
            assert!(title.contains("Apply"));
            assert!(matches!(action, PendingAction::ApplyIp { .. }));
        }
        other => panic!("expected confirm dialog, got {other:?}"),
    }
    assert!(
        env.mock.state().calls.is_empty(),
        "nothing applied before confirmation"
    );
    app.handle_key(key(KeyCode::Char('n')));
    assert!(
        env.mock.state().calls.is_empty(),
        "declining must not apply"
    );
    // Try again and confirm.
    app.handle_key(key(KeyCode::Enter));
    app.handle_key(key(KeyCode::Char('y')));
    wait_for_tasks(&mut app);
    let state = env.mock.state();
    assert!(
        state
            .calls
            .iter()
            .any(|c| c.starts_with("apply_ip_config:Ethernet")),
        "{:?}",
        state.calls
    );
    assert!(matches!(app.modal, Some(Modal::Message { .. })));
}

#[test]
fn network_dry_run_from_tui_never_mutates() {
    let env = TestEnv::healthy();
    let mut app = App::new(env.ctx.clone());
    wait_for_tasks(&mut app);
    app.set_screen(ScreenId::Network);
    wait_for_tasks(&mut app);
    app.focus_content = true;
    for _ in 0..10 {
        app.handle_key(key(KeyCode::Down));
    }
    assert_eq!(app.network.focus, 10, "dry run row");
    app.handle_key(key(KeyCode::Enter));
    wait_for_tasks(&mut app);
    assert!(
        env.mock.state().calls.is_empty(),
        "dry run recorded calls: {:?}",
        env.mock.state().calls
    );
    assert_eq!(
        env.mock.state().ip_configs["Ethernet"].address.as_deref(),
        Some("192.168.10.10")
    );
}

#[test]
fn network_edit_field_and_validate() {
    let env = TestEnv::healthy();
    let mut app = App::new(env.ctx.clone());
    wait_for_tasks(&mut app);
    app.set_screen(ScreenId::Network);
    wait_for_tasks(&mut app);
    app.focus_content = true;
    // Focus field 1 (IPv4 address) and clear it.
    app.handle_key(key(KeyCode::Down));
    app.handle_key(key(KeyCode::Enter));
    assert!(app.network.editing);
    for _ in 0..20 {
        app.handle_key(key(KeyCode::Backspace));
    }
    for c in "192.168.10.0".chars() {
        app.handle_key(key(KeyCode::Char(c)));
    }
    app.handle_key(key(KeyCode::Enter));
    assert!(!app.network.editing);
    // Validate with the 'v' shortcut: network address must be rejected.
    app.handle_key(key(KeyCode::Char('v')));
    let validation = app.network.validation.as_ref().expect("validation result");
    assert!(!validation.is_valid());
    assert!(
        validation
            .errors
            .iter()
            .any(|e| e.contains("network or broadcast")),
        "{:?}",
        validation.errors
    );
    assert!(env.mock.state().calls.is_empty());
}

#[test]
fn firewall_tui_requires_confirmation_for_master_switch() {
    use nanaininai_tui::components::field_spans;
    use nanaininai_tui::theme;
    let _ = theme::base();
    let _ = field_spans(&Default::default(), false);
    let env = TestEnv::healthy();
    let mut app = App::new(env.ctx.clone());
    wait_for_tasks(&mut app);
    app.set_screen(ScreenId::Firewall);
    wait_for_tasks(&mut app);
    assert!(!app.firewall.rules.is_empty());
    app.focus_content = true;
    app.handle_key(key(KeyCode::Char('m')));
    match &app.modal {
        Some(Modal::Confirm { title, .. }) => {
            assert!(title.contains("Disable firewall"), "{title}")
        }
        other => panic!("expected confirm dialog, got {other:?}"),
    }
    app.handle_key(key(KeyCode::Esc));
    assert!(env.mock.state().calls.is_empty());
    assert!(env.mock.state().firewall.private_enabled);
}

#[test]
fn firewall_tui_enable_single_rule() {
    let env = TestEnv::with_state(unhealthy_state());
    let mut app = App::new(env.ctx.clone());
    wait_for_tasks(&mut app);
    app.set_screen(ScreenId::Firewall);
    wait_for_tasks(&mut app);
    app.focus_content = true;
    // Select the disabled SMB-In rule.
    let idx = app
        .firewall
        .rules
        .iter()
        .position(|(_, r)| r.as_ref().map(|r| !r.enabled).unwrap_or(false))
        .expect("a disabled required rule");
    for _ in 0..idx {
        app.handle_key(key(KeyCode::Down));
    }
    app.handle_key(key(KeyCode::Char('e')));
    assert!(matches!(app.modal, Some(Modal::Confirm { .. })));
    app.handle_key(key(KeyCode::Char('y')));
    wait_for_tasks(&mut app);
    let state = env.mock.state();
    assert!(
        state.firewall.domain_enabled
            && state.firewall.private_enabled
            && state.firewall.public_enabled
    );
    assert_eq!(state.calls.len(), 1);
    assert!(state.calls[0].starts_with("enable_rule:"));
}

#[test]
fn planner_creates_and_plans_edited_profile() {
    let env = TestEnv::healthy();
    let mut app = App::new(env.ctx.clone());
    wait_for_tasks(&mut app);
    app.set_screen(ScreenId::Planner);
    assert!(!app.planner.profiles.is_empty());
    assert!(app
        .planner
        .plan
        .as_ref()
        .map(|p| p.is_valid())
        .unwrap_or(false));
    app.focus_content = true;
    app.handle_key(key(KeyCode::Char('e')));
    assert!(app.planner.editing);
    // Change the PC count field (index 4) to 20.
    for _ in 0..4 {
        app.handle_key(key(KeyCode::Down));
    }
    app.handle_key(key(KeyCode::Backspace));
    app.handle_key(key(KeyCode::Backspace));
    app.handle_key(key(KeyCode::Char('2')));
    app.handle_key(key(KeyCode::Char('0')));
    app.handle_key(key(KeyCode::Esc));
    assert!(!app.planner.editing);
    let profile = app.planner.build_profile().expect("profile builds");
    assert_eq!(profile.pc_count, 20);
    app.handle_key(key(KeyCode::Char('s')));
    match &app.modal {
        Some(Modal::Confirm { action, .. }) => match action {
            PendingAction::SaveProfile { profile } => assert_eq!(profile.pc_count, 20),
            other => panic!("expected SaveProfile, got {other:?}"),
        },
        other => panic!("expected confirm dialog, got {other:?}"),
    }
}

#[test]
fn naming_screen_rejects_invalid_name() {
    let env = TestEnv::healthy();
    let mut app = App::new(env.ctx.clone());
    wait_for_tasks(&mut app);
    app.set_screen(ScreenId::Naming);
    wait_for_tasks(&mut app);
    assert!(app.naming.info.is_some());
    app.focus_content = true;
    app.handle_key(key(KeyCode::Char('e')));
    app.naming.new_name.set("-bad name");
    app.handle_key(key(KeyCode::Enter));
    match &app.modal {
        Some(Modal::Message { error, .. }) => assert!(*error),
        other => panic!("expected error message, got {other:?}"),
    }
    assert!(env.mock.state().calls.is_empty());
}

#[test]
fn settings_toggle_changes_behaviour() {
    let env = TestEnv::healthy();
    let mut app = App::new(env.ctx.clone());
    wait_for_tasks(&mut app);
    app.set_screen(ScreenId::Settings);
    app.focus_content = true;
    let before = app.settings.scan_timeout_ms;
    app.handle_key(key(KeyCode::Enter));
    assert_ne!(app.settings.scan_timeout_ms, before);
    app.handle_key(key(KeyCode::Down));
    app.handle_key(key(KeyCode::Enter));
    assert!(!app.settings.auto_load);
    app.handle_key(key(KeyCode::Down));
    app.handle_key(key(KeyCode::Enter));
    assert_eq!(
        app.settings.log_level,
        Some(nanaininai_core::models::LogEventLevel::Info)
    );
}

#[test]
fn qr_help_is_context_sensitive_for_every_screen() {
    for id in ScreenId::ALL {
        assert!(!id.title().is_empty());
        assert!(!id.subtitle().is_empty());
        assert!(!id.help().is_empty());
    }
}
