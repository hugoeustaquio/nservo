use std::collections::BTreeMap;
use std::fs;
use std::path::PathBuf;
use std::sync::atomic::{AtomicU64, Ordering};
use std::time::Instant;

use nservo::core::{
    BrowserAction, BrowserConfig, CompletionSources, ConfigEvent, DEFAULT_USER_AGENT, KeyInput,
    KeyMapper, KeyOutcome, Mode, complete_command_input, parse_command, parse_config_message,
    parse_function_key, resolve_config_path,
};
use nservo::engine::config_page::{
    CONFIG_MESSAGE_HANDLER, config_feedback_script, render_config_html,
};

static COUNTER: AtomicU64 = AtomicU64::new(0);

fn temp_config_path(tag: &str) -> PathBuf {
    let id = COUNTER.fetch_add(1, Ordering::Relaxed);
    let pid = std::process::id();
    let dir =
        PathBuf::from(env!("CARGO_TARGET_TMPDIR")).join(format!("nservo-cfg-{tag}-{pid}-{id}"));
    let _ = fs::remove_dir_all(&dir);
    dir.join("config.json")
}

#[test]
fn config_path_uses_xdg_config_home_then_home() {
    assert_eq!(
        resolve_config_path(Some("/tmp/xdg"), Some("/home/alice")),
        PathBuf::from("/tmp/xdg/nservo/config.json")
    );
    assert_eq!(
        resolve_config_path(None, Some("/home/alice")),
        PathBuf::from("/home/alice/.config/nservo/config.json")
    );
}

#[test]
fn config_command_parses_and_completes() {
    assert_eq!(parse_command(":config"), Ok(BrowserAction::ShowConfig));
    assert_eq!(
        parse_command(":open about:config"),
        Ok(BrowserAction::OpenInCurrentTab("about:config".to_string()))
    );
    let items = complete_command_input("conf", &CompletionSources::default());
    assert!(items.iter().any(|i| i.primary == "config"));
}

#[test]
fn saves_loads_and_applies_custom_single_and_sequence_keybindings() {
    let path = temp_config_path("custom");
    let mut cfg = BrowserConfig::default();
    cfg.keybindings
        .insert("scroll_down".to_string(), "s".to_string());
    cfg.keybindings
        .insert("close_tab".to_string(), "x".to_string());
    cfg.keybindings
        .insert("toggle_inspector".to_string(), "zi".to_string());
    cfg.save(&path).expect("save custom config");

    let loaded = BrowserConfig::load(&path);
    assert_eq!(loaded.key_for("scroll_down"), "s");
    assert_eq!(loaded.key_for("close_tab"), "x");
    assert_eq!(loaded.key_for("toggle_inspector"), "zi");

    let mut mapper = KeyMapper::with_config(loaded);
    let now = Instant::now();
    // Old 'd' no longer closes tab; new 'x' does; counted '3s' scrolls down 3 steps.
    assert_eq!(
        mapper.handle_key(Mode::Normal, KeyInput::Char('d'), now),
        KeyOutcome::Consumed
    );
    assert_eq!(
        mapper.handle_key(Mode::Normal, KeyInput::Char('x'), now),
        KeyOutcome::Action(BrowserAction::CloseTab)
    );
    assert_eq!(
        mapper.handle_key(Mode::Normal, KeyInput::Char('3'), now),
        KeyOutcome::Pending("3".to_string())
    );
    assert_eq!(
        mapper.handle_key(Mode::Normal, KeyInput::Char('s'), now),
        KeyOutcome::Action(BrowserAction::ScrollDown(3))
    );
    // Custom 2-key sequence 'zi' toggles inspector.
    assert_eq!(
        mapper.handle_key(Mode::Normal, KeyInput::Char('z'), now),
        KeyOutcome::Pending("z".to_string())
    );
    assert_eq!(
        mapper.handle_key(Mode::Normal, KeyInput::Char('i'), now),
        KeyOutcome::Action(BrowserAction::ToggleInspector)
    );

    if let Some(dir) = path.parent() {
        let _ = fs::remove_dir_all(dir);
    }
}

#[test]
fn validates_duplicate_prefix_and_digit_conflicts() {
    let mut dup = BrowserConfig::default();
    dup.keybindings
        .insert("close_tab".to_string(), "j".to_string());
    assert!(dup.validate().is_err());

    let mut prefix_clash = BrowserConfig::default();
    prefix_clash
        .keybindings
        .insert("close_tab".to_string(), "g".to_string());
    assert!(prefix_clash.validate().is_err());

    let mut digit = BrowserConfig::default();
    digit
        .keybindings
        .insert("close_tab".to_string(), "5".to_string());
    assert!(digit.validate().is_err());

    let mut too_long = BrowserConfig::default();
    too_long
        .keybindings
        .insert("close_tab".to_string(), "xyz".to_string());
    assert!(too_long.validate().is_err());
}

#[test]
fn about_config_renders_options_and_parses_save_and_reset_messages() {
    let path = PathBuf::from("/tmp/xdg/nservo/config.json");
    let mut cfg = BrowserConfig::default();
    cfg.keybindings
        .insert("close_tab".to_string(), "x".to_string());

    let html = render_config_html(&cfg, &path, &[]);
    assert!(html.contains("/tmp/xdg/nservo/config.json"));
    assert!(html.contains(CONFIG_MESSAGE_HANDLER));
    assert!(html.contains(r#"data-id="close_tab""#));
    assert!(html.contains(r#"value="x""#));
    assert!(
        config_feedback_script(true, "Saved").contains("__nservoConfigStatus(true, \"Saved\")")
    );

    let save_msg = r#"{"action":"save","keybindings":{"close_tab":"x"},"plugin_keybindings":{"readability":"zr"}}"#;
    match parse_config_message(save_msg) {
        Some(ConfigEvent::Save(parsed)) => {
            assert_eq!(parsed.key_for("close_tab"), "x");
            assert_eq!(parsed.key_for("scroll_down"), "j");
            assert_eq!(parsed.plugin_key_for("readability"), "zr");
        }
        other => panic!("expected Save event, got {other:?}"),
    }
    assert_eq!(
        parse_config_message(r#"{"action":"reset"}"#),
        Some(ConfigEvent::Reset)
    );
    assert_eq!(parse_config_message(r#"{"action":"unknown"}"#), None);

    // Partial on-disk config merges cleanly with defaults.
    let mut partial = BTreeMap::new();
    partial.insert("close_tab".to_string(), "x".to_string());
    let merged = BrowserConfig::merge_with_defaults(partial, BTreeMap::new());
    assert_eq!(merged.key_for("close_tab"), "x");
    assert_eq!(merged.key_for("reload"), "r");
    assert_eq!(merged.user_agent, DEFAULT_USER_AGENT);
}

#[test]
fn user_agent_defaults_to_nservo_version_and_supports_override() {
    let path = temp_config_path("ua");
    let def = BrowserConfig::default();
    assert_eq!(
        def.user_agent,
        format!("NServo {} powered by Servo", env!("CARGO_PKG_VERSION"))
    );
    assert_eq!(def.user_agent, DEFAULT_USER_AGENT);

    let custom_ua = "Mozilla/5.0 (X11; Linux x86_64; rv:138.0) Gecko/20100101 Firefox/138.0";
    let cfg = BrowserConfig::default().with_user_agent(Some(custom_ua));
    cfg.save(&path).expect("save custom user_agent");
    let loaded = BrowserConfig::load(&path);
    assert_eq!(loaded.user_agent, custom_ua);

    // Partial config.json containing only user_agent still loads and applies cleanly.
    fs::write(&path, format!(r#"{{"user_agent":"{custom_ua}"}}"#)).expect("write partial");
    let partial_loaded = BrowserConfig::load(&path);
    assert_eq!(partial_loaded.user_agent, custom_ua);
    assert_eq!(partial_loaded.key_for("reload"), "r");

    let html = render_config_html(&loaded, &path, &[]);
    assert!(html.contains(r#"id="ua-input""#));
    assert!(html.contains(DEFAULT_USER_AGENT));
    assert!(html.contains(custom_ua));

    let save_msg = format!(
        r#"{{"action":"save","user_agent":"{custom_ua}","keybindings":{{"close_tab":"d"}}}}"#
    );
    match parse_config_message(&save_msg) {
        Some(ConfigEvent::Save(parsed)) => assert_eq!(parsed.user_agent, custom_ua),
        other => panic!("expected Save event, got {other:?}"),
    }

    // Blank user_agent falls back to default; control/non-ASCII chars fail validation.
    let blank_msg = r#"{"action":"save","user_agent":"   ","keybindings":{"close_tab":"d"}}"#;
    match parse_config_message(blank_msg) {
        Some(ConfigEvent::Save(parsed)) => assert_eq!(parsed.user_agent, DEFAULT_USER_AGENT),
        other => panic!("expected Save event, got {other:?}"),
    }
    assert!(
        BrowserConfig::default()
            .with_user_agent(Some("Bad\r\nHeader"))
            .validate()
            .is_err()
    );
    assert!(
        BrowserConfig::default()
            .with_user_agent(Some("NServo café"))
            .validate()
            .is_err()
    );

    if let Some(dir) = path.parent() {
        let _ = fs::remove_dir_all(dir);
    }
}

#[test]
fn fullscreen_shortcut_defaults_to_f11_and_supports_function_key_or_sequence_overrides() {
    let path = temp_config_path("fullscreen");
    let def = BrowserConfig::default();
    assert_eq!(def.key_for("fullscreen"), "F11");
    assert!(def.validate().is_ok());
    assert_eq!(parse_function_key("F11"), Some(11));
    assert_eq!(parse_function_key("f1"), Some(1));
    assert_eq!(parse_function_key("F0"), None);
    assert_eq!(parse_function_key("F13"), None);

    // about:config renders the fullscreen option with maxlength="3" and default F11.
    let html = render_config_html(&def, &path, &[]);
    assert!(html.contains(r#"data-id="fullscreen""#));
    assert!(html.contains(r#"data-default="F11""#));
    assert!(html.contains(r#"maxlength="3""#));

    // Lowercase function keys canonicalize cleanly via about:config save message.
    let save_msg = r#"{"action":"save","keybindings":{"fullscreen":"f10"}}"#;
    let parsed = match parse_config_message(save_msg) {
        Some(ConfigEvent::Save(cfg)) => cfg,
        other => panic!("expected Save event, got {other:?}"),
    };
    assert_eq!(parsed.key_for("fullscreen"), "F10");
    parsed.save(&path).expect("save F10 fullscreen override");
    let reloaded = BrowserConfig::load(&path);
    assert_eq!(reloaded.key_for("fullscreen"), "F10");

    // Duplicate function keys (even differing in case) and out-of-range keys fail validation.
    let mut dup_fn = BrowserConfig::default();
    dup_fn
        .keybindings
        .insert("toggle_inspector".to_string(), "f11".to_string());
    assert!(dup_fn.validate().is_err());

    let mut invalid_fn = BrowserConfig::default();
    invalid_fn
        .keybindings
        .insert("fullscreen".to_string(), "F13".to_string());
    assert!(invalid_fn.validate().is_err());

    // Function keys (e.g. F5) never collide with single-char 'F' (hints_new_tab).
    let mut f5_cfg = BrowserConfig::default();
    f5_cfg
        .keybindings
        .insert("fullscreen".to_string(), "F5".to_string());
    assert!(f5_cfg.validate().is_ok());

    // Rebinding fullscreen to a Normal-mode 2-char chord works and releases F11.
    let mut seq_cfg = BrowserConfig::default();
    seq_cfg
        .keybindings
        .insert("fullscreen".to_string(), "wf".to_string());
    assert!(seq_cfg.validate().is_ok());
    let mut mapper = KeyMapper::with_config(seq_cfg);
    let now = Instant::now();
    assert_eq!(
        mapper.handle_key(Mode::Normal, KeyInput::Function(11), now),
        KeyOutcome::Consumed
    );
    assert_eq!(
        mapper.handle_key(Mode::Normal, KeyInput::Char('w'), now),
        KeyOutcome::Pending("w".to_string())
    );
    assert_eq!(
        mapper.handle_key(Mode::Normal, KeyInput::Char('f'), now),
        KeyOutcome::Action(BrowserAction::ToggleFullscreen)
    );

    if let Some(dir) = path.parent() {
        let _ = fs::remove_dir_all(dir);
    }
}
