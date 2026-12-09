use std::fs;
use std::path::PathBuf;
use std::sync::atomic::{AtomicU64, Ordering};
use std::time::{Duration, Instant};

use nservo::core::{
    BrowserConfig, ConfigEvent, DEFAULT_USER_AGENT, TAB_BAR_SWITCHING_DURATION, TabBarVisibility,
    TabBarVisibilityState, parse_config_message,
};
use nservo::engine::config_page::render_config_html;

static COUNTER: AtomicU64 = AtomicU64::new(0);

fn temp_config_path(tag: &str) -> PathBuf {
    let id = COUNTER.fetch_add(1, Ordering::Relaxed);
    let pid = std::process::id();
    let dir =
        PathBuf::from(env!("CARGO_TARGET_TMPDIR")).join(format!("nservo-tbv-{tag}-{pid}-{id}"));
    let _ = fs::remove_dir_all(&dir);
    dir.join("config.json")
}

#[test]
fn tab_bar_visibility_parses_serializes_and_defaults_to_always() {
    assert_eq!(TabBarVisibility::default(), TabBarVisibility::Always);
    assert_eq!(
        BrowserConfig::default().tab_bar_visibility,
        TabBarVisibility::Always
    );
    assert_eq!(TAB_BAR_SWITCHING_DURATION, Duration::from_secs(2));

    assert_eq!(TabBarVisibility::Always.as_str(), "always");
    assert_eq!(TabBarVisibility::Never.as_str(), "never");
    assert_eq!(TabBarVisibility::Switching.as_str(), "switching");

    assert_eq!(
        TabBarVisibility::parse("always"),
        Some(TabBarVisibility::Always)
    );
    assert_eq!(
        TabBarVisibility::parse(" NEVER "),
        Some(TabBarVisibility::Never)
    );
    assert_eq!(
        TabBarVisibility::parse("Switching"),
        Some(TabBarVisibility::Switching)
    );
    assert_eq!(TabBarVisibility::parse(""), None);
    assert_eq!(TabBarVisibility::parse("auto"), None);
}

#[test]
fn tab_bar_visibility_persists_in_config_json_and_handles_partial_or_invalid_files() {
    let path = temp_config_path("persist");

    for visibility in TabBarVisibility::ALL {
        let cfg = BrowserConfig::default().with_tab_bar_visibility(*visibility);
        cfg.save(&path)
            .expect("save config with tab_bar_visibility");
        let loaded = BrowserConfig::load(&path);
        assert_eq!(loaded.tab_bar_visibility, *visibility);
    }

    // Legacy config.json without tab_bar_visibility defaults cleanly to "always".
    fs::write(&path, r#"{"keybindings":{"close_tab":"x"}}"#).expect("write legacy config");
    let legacy = BrowserConfig::load(&path);
    assert_eq!(legacy.tab_bar_visibility, TabBarVisibility::Always);
    assert_eq!(legacy.key_for("close_tab"), "x");

    // Partial config.json with only tab_bar_visibility preserves defaults for everything else.
    fs::write(&path, r#"{"tab_bar_visibility":"switching"}"#).expect("write partial config");
    let partial = BrowserConfig::load(&path);
    assert_eq!(partial.tab_bar_visibility, TabBarVisibility::Switching);
    assert_eq!(partial.user_agent, DEFAULT_USER_AGENT);
    assert_eq!(partial.key_for("reload"), "r");

    // Unknown value falls back cleanly to default config.
    fs::write(&path, r#"{"tab_bar_visibility":"sometimes"}"#).expect("write invalid config");
    let fallback = BrowserConfig::load(&path);
    assert_eq!(fallback.tab_bar_visibility, TabBarVisibility::Always);

    if let Some(dir) = path.parent() {
        let _ = fs::remove_dir_all(dir);
    }
}

#[test]
fn about_config_renders_and_parses_tab_bar_visibility() {
    let path = PathBuf::from("/tmp/xdg/nservo/config.json");
    let cfg = BrowserConfig::default().with_tab_bar_visibility(TabBarVisibility::Switching);
    let html = render_config_html(&cfg, &path, &[]);

    assert!(html.contains(r#"id="tab-bar-visibility""#));
    assert!(html.contains(r#"data-default="always""#));
    assert!(html.contains(r#"data-value="switching""#));
    assert!(html.contains(r#"data-value="always">always</button>"#));
    assert!(html.contains(r#"data-value="never">never</button>"#));
    assert!(html.contains(r#"class="seg-btn active" data-value="switching">switching</button>"#));

    let save_switching =
        r#"{"action":"save","tab_bar_visibility":"switching","keybindings":{"close_tab":"d"}}"#;
    match parse_config_message(save_switching) {
        Some(ConfigEvent::Save(parsed)) => {
            assert_eq!(parsed.tab_bar_visibility, TabBarVisibility::Switching);
        }
        other => panic!("expected Save event, got {other:?}"),
    }

    let save_never =
        r#"{"action":"save","tab_bar_visibility":"never","keybindings":{"close_tab":"d"}}"#;
    match parse_config_message(save_never) {
        Some(ConfigEvent::Save(parsed)) => {
            assert_eq!(parsed.tab_bar_visibility, TabBarVisibility::Never);
        }
        other => panic!("expected Save event, got {other:?}"),
    }

    // Omitting tab_bar_visibility defaults to Always; invalid values are rejected.
    let save_omitted = r#"{"action":"save","keybindings":{"close_tab":"d"}}"#;
    match parse_config_message(save_omitted) {
        Some(ConfigEvent::Save(parsed)) => {
            assert_eq!(parsed.tab_bar_visibility, TabBarVisibility::Always);
        }
        other => panic!("expected Save event, got {other:?}"),
    }
    let save_invalid =
        r#"{"action":"save","tab_bar_visibility":"invalid","keybindings":{"close_tab":"d"}}"#;
    assert_eq!(parse_config_message(save_invalid), None);
}

#[test]
fn visibility_state_always_and_never_respect_fullscreen() {
    let t0 = Instant::now();

    let mut always = TabBarVisibilityState::new(TabBarVisibility::Always);
    assert!(always.is_visible());
    assert!(always.is_visible_at(t0));
    assert!(!always.on_active_tab(Some(1), t0));
    assert!(!always.on_active_tab(Some(2), t0));
    assert!(always.is_visible());
    always.set_fullscreen(true);
    assert!(!always.is_visible());
    always.set_fullscreen(false);
    assert!(always.is_visible());

    let mut never = TabBarVisibilityState::new(TabBarVisibility::Never);
    assert!(!never.is_visible());
    assert!(!never.on_active_tab(Some(1), t0));
    assert!(!never.on_active_tab(Some(2), t0));
    assert!(!never.trigger_switch(t0));
    assert!(!never.is_visible());
    never.set_fullscreen(true);
    never.set_fullscreen(false);
    assert!(!never.is_visible());
}

#[test]
fn visibility_state_switching_reveals_for_exact_two_seconds_on_tab_change() {
    let t0 = Instant::now();
    let mut state = TabBarVisibilityState::new(TabBarVisibility::Switching);

    // Hidden initially and after initial startup tab opens (`None -> Some(1)`).
    assert!(!state.is_visible());
    assert!(!state.on_active_tab(Some(1), t0));
    assert!(!state.is_visible());

    // Re-rendering the same active tab does not trigger a reveal.
    assert!(!state.on_active_tab(Some(1), t0 + Duration::from_millis(100)));
    assert!(!state.is_visible());

    // Switching to another tab reveals the tab bar for exactly 2 seconds.
    let t_switch = t0 + Duration::from_secs(1);
    assert!(state.on_active_tab(Some(2), t_switch));
    assert!(state.is_visible());
    assert!(state.is_visible_at(t_switch));
    assert!(state.is_visible_at(t_switch + Duration::from_millis(1999)));
    assert!(!state.is_visible_at(t_switch + Duration::from_secs(2)));

    // Switching again before expiry extends the 2-second window from the second switch.
    let t_second = t_switch + Duration::from_millis(1200);
    assert!(state.on_active_tab(Some(3), t_second));
    assert!(state.is_visible_at(t_switch + Duration::from_secs(2)));
    assert!(state.is_visible_at(t_second + Duration::from_millis(1999)));
    assert!(!state.is_visible_at(t_second + Duration::from_secs(2)));

    // Timer expiration hides the tab bar.
    state.expire_if_elapsed(t_second + Duration::from_millis(1999));
    assert!(state.is_visible());
    state.expire_if_elapsed(t_second + Duration::from_secs(2));
    assert!(!state.is_visible());

    // Explicit trigger_switch (e.g. `gt` with 1 tab) reveals and expire_reveal hides it.
    let t_single = t_second + Duration::from_secs(5);
    assert!(state.trigger_switch(t_single));
    assert!(state.is_visible());
    state.expire_reveal();
    assert!(!state.is_visible());
}

#[test]
fn visibility_state_live_policy_changes_and_fullscreen_cancel_reveal() {
    let t0 = Instant::now();
    let mut state = TabBarVisibilityState::new(TabBarVisibility::Switching);
    assert!(!state.on_active_tab(Some(1), t0));

    // Reveal during tab switch, then enter fullscreen -> hides and clears reveal.
    assert!(state.on_active_tab(Some(2), t0));
    assert!(state.is_visible());
    state.set_fullscreen(true);
    assert!(!state.is_visible());
    assert!(!state.trigger_switch(t0));
    state.set_fullscreen(false);
    assert!(!state.is_visible());

    // Live policy changes take effect immediately.
    state.set_policy(TabBarVisibility::Always);
    assert!(state.is_visible());
    state.set_policy(TabBarVisibility::Switching);
    assert!(!state.is_visible());
    assert!(state.on_active_tab(Some(3), t0));
    assert!(state.is_visible());
    state.set_policy(TabBarVisibility::Never);
    assert!(!state.is_visible());
}
