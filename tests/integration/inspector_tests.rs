use nservo::engine::devtools_js::{
    DEVTOOLS_MESSAGE_HANDLER, DEVTOOLS_SOURCE, DevtoolsMessage, eval_devtools_script,
    parse_devtools_message, scroll_devtools_script, toggle_devtools_script,
};

#[test]
fn devtools_bundle_is_csp_and_trusted_types_safe() {
    let src = toggle_devtools_script();
    assert_eq!(src, DEVTOOLS_SOURCE);
    assert!(src.contains("window.__nservoDevtools"));
    assert!(src.contains("__nservoNativeConsoleLog"));
    assert!(src.contains(DEVTOOLS_MESSAGE_HANDLER));
    // Must never use Trusted-Types-blocked HTML sinks or `new Function`.
    assert!(!src.contains("innerHTML"));
    assert!(!src.contains("outerHTML"));
    assert!(!src.contains("document.write"));
    assert!(!src.contains("new Function"));
    // Must render custom visible scrollbars, dock/scroll coordination, 1200-node limit,
    // bottom clearance spacer, and the JavaScript tab for Servo.
    assert!(src.contains("makeScrollPane"));
    assert!(src.contains("scrollAt"));
    assert!(src.contains("op: 'dock'"));
    assert!(src.contains("nservo-devtools-spacer"));
    assert!(src.contains("var MAX_NODES = 1200;"));
    assert!(src.contains("makeBtn('JavaScript')"));
    assert!(src.contains("renderScripts"));
}

#[test]
fn devtools_bridge_parses_eval_and_dock_messages_and_formats_scripts() {
    assert_eq!(
        parse_devtools_message(r#"{"op":"eval","code":"  document.title  "}"#),
        Some(DevtoolsMessage::Eval("document.title".to_string()))
    );
    assert_eq!(
        parse_devtools_message(r#"{"op":"eval","code":"   "}"#),
        None
    );
    assert_eq!(
        parse_devtools_message(r#"{"op":"dock","height":300}"#),
        Some(DevtoolsMessage::DockHeight(300))
    );
    assert_eq!(
        parse_devtools_message(r#"{"op":"dock","height":-50}"#),
        Some(DevtoolsMessage::DockHeight(0))
    );
    assert_eq!(parse_devtools_message(r#"{"op":"other","code":"1"}"#), None);

    let scroll = scroll_devtools_script(400.0, 620.0, 0.0, 60.0);
    assert!(scroll.contains("scrollAt(400.0, 620.0, 0.0, 60.0)"));

    let expr = eval_devtools_script("1 + 2");
    assert!(expr.contains("var __res = ("));
    assert!(expr.contains("1 + 2"));
    assert!(expr.contains("dt.onEvalResult(true, dt.formatValue(__res))"));

    let stmt = eval_devtools_script("let x = 1; console.log(x);");
    assert!(!stmt.contains("var __res = ("));
    assert!(stmt.contains("let x = 1; console.log(x);"));
}
