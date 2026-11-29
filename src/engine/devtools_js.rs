use serde_json::Value;

/// `UserContentManager` script message handler for CSP-safe Console REPL & dock sync.
pub const DEVTOOLS_MESSAGE_HANDLER: &str = "nservoDevtools";

/// Bundled CSP- & Trusted-Types-safe DevTools runtime injected on demand (`wi` / `:inspect`).
pub const DEVTOOLS_SOURCE: &str = include_str!("../../assets/devtools.js");

/// Messages posted from the in-page DevTools UI back to `nservo`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum DevtoolsMessage {
    Eval(String),
    DockHeight(i32),
}

/// JavaScript payload evaluated in the active tab to inject or toggle DevTools.
pub fn toggle_devtools_script() -> &'static str {
    DEVTOOLS_SOURCE
}

/// Parse a `nservoDevtools` JSON message (`{"op":"eval","code":...}` or `{"op":"dock","height":...}`).
pub fn parse_devtools_message(body: &str) -> Option<DevtoolsMessage> {
    let val: Value = serde_json::from_str(body).ok()?;
    match val.get("op")?.as_str()? {
        "eval" => {
            let code = val.get("code")?.as_str()?.trim();
            (!code.is_empty()).then(|| DevtoolsMessage::Eval(code.to_string()))
        }
        "dock" => {
            let h = val.get("height")?.as_i64()?;
            Some(DevtoolsMessage::DockHeight(h.clamp(0, 4096) as i32))
        }
        _ => None,
    }
}

/// Build JS that scrolls the DevTools pane under `(x, y)` CSS pixels by `(dx, dy)`.
pub fn scroll_devtools_script(x: f64, y: f64, dx: f64, dy: f64) -> String {
    format!(
        "if (window.__nservoDevtools && window.__nservoDevtools.scrollAt) {{ \
         window.__nservoDevtools.scrollAt({x:.1}, {y:.1}, {dx:.1}, {dy:.1}); }}"
    )
}

/// Build JavaScript evaluated via Servo's embedder `evaluate_javascript` (bypassing
/// page CSP `'unsafe-eval'`) and delivering the formatted result back to DevTools.
pub fn eval_devtools_script(code: &str) -> String {
    let trimmed = code.trim();
    if looks_like_statement(trimmed) {
        format!(
            "(function () {{\n\
  var dt = window.__nservoDevtools;\n\
  if (!dt) return;\n\
  try {{\n\
    {trimmed}\n\
    dt.onEvalResult(true, 'undefined');\n\
  }} catch (__e) {{\n\
    dt.onEvalResult(false, dt.formatValue(__e));\n\
  }}\n\
}})();"
        )
    } else {
        format!(
            "(function () {{\n\
  var dt = window.__nservoDevtools;\n\
  if (!dt) return;\n\
  try {{\n\
    var __res = (\n{trimmed}\n    );\n\
    dt.onEvalResult(true, dt.formatValue(__res));\n\
  }} catch (__e) {{\n\
    dt.onEvalResult(false, dt.formatValue(__e));\n\
  }}\n\
}})();"
        )
    }
}

fn looks_like_statement(code: &str) -> bool {
    const PREFIXES: &[&str] = &[
        "var ",
        "let ",
        "const ",
        "for ",
        "for(",
        "while ",
        "while(",
        "if ",
        "if(",
        "switch ",
        "switch(",
        "try ",
        "try{",
        "throw ",
        "class ",
        "function ",
    ];
    PREFIXES.iter().any(|p| code.starts_with(p)) || code.contains(';')
}
