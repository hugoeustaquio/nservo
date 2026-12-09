use std::fmt::Write;
use std::path::Path;

use crate::core::{
    BrowserConfig, DEFAULT_USER_AGENT, InstalledPlugin, SHORTCUT_SPECS, TabBarVisibility,
    default_config_path, default_plugins_dir, discover_plugins,
};

/// Built-in URL for the interactive configuration & keyboard-shortcuts editor.
pub const CONFIG_PAGE_URL: &str = "about:config";

/// `UserContentManager` script message handler used by `about:config`.
pub const CONFIG_MESSAGE_HANDLER: &str = "nservoConfig";

/// Render `about:config` for the currently active `config`, installed plugins, and default config path.
pub fn render_default_config_html(config: &BrowserConfig) -> String {
    let plugins = discover_plugins(&default_plugins_dir());
    render_config_html(config, &default_config_path(), &plugins)
}

/// Render the Tokyo Night-styled interactive `about:config` HTML page.
pub fn render_config_html(
    config: &BrowserConfig,
    config_path: &Path,
    plugins: &[InstalledPlugin],
) -> String {
    let path_html = escape_html(&config_path.display().to_string());
    let ua_cur = escape_html(&config.user_agent);
    let ua_def = escape_html(DEFAULT_USER_AGENT);
    let ua_mod = opt_cls(config.user_agent != DEFAULT_USER_AGENT, " modified");
    let ua_search = escape_html(
        &format!(
            "user_agent network user agent {} {}",
            config.user_agent, DEFAULT_USER_AGENT
        )
        .to_ascii_lowercase(),
    );
    let tbv_cur = config.tab_bar_visibility.as_str();
    let tbv_def = TabBarVisibility::default().as_str();
    let tbv_mod = opt_cls(
        config.tab_bar_visibility != TabBarVisibility::default(),
        " modified",
    );
    let tbv_btns: String = TabBarVisibility::ALL
        .iter()
        .map(|opt| {
            let val = opt.as_str();
            let active = opt_cls(*opt == config.tab_bar_visibility, " active");
            format!(
                r#"<button type="button" class="seg-btn{active}" data-value="{val}">{val}</button>"#
            )
        })
        .collect();
    let mut rows = format!(
        r#"<tr class="cat-row"><td colspan="4">Interface</td></tr>
<tr class="cfg-row{tbv_mod}" data-search="tab_bar_visibility interface tab bar visibility always never switching {tbv_cur}">
  <td class="id-col"><code>tab_bar_visibility</code></td>
  <td class="desc-col">Show tab bar always, never, or for 2 seconds when switching tabs</td>
  <td class="def-col"><code>{tbv_def}</code></td>
  <td class="val-col"><div id="tab-bar-visibility" class="seg-group" data-default="{tbv_def}" data-value="{tbv_cur}">{tbv_btns}</div></td>
</tr>
<tr class="cat-row"><td colspan="4">Network</td></tr>
<tr class="cfg-row{ua_mod}" data-search="{ua_search}">
  <td class="id-col"><code>user_agent</code></td>
  <td class="desc-col">HTTP &amp; JS User-Agent (applies to new tabs; leave blank for default)</td>
  <td class="def-col"><code>{ua_def}</code></td>
  <td class="val-col"><input id="ua-input" class="text-input" type="text" data-default="{ua_def}" value="{ua_cur}"></td>
</tr>"#
    );
    let mut last_cat = "";

    for spec in SHORTCUT_SPECS {
        if spec.category != last_cat {
            let cat = escape_html(spec.category);
            let _ = write!(
                &mut rows,
                r#"<tr class="cat-row"><td colspan="4">{cat}</td></tr>"#
            );
            last_cat = spec.category;
        }
        let id = escape_html(spec.id);
        let desc = escape_html(spec.description);
        let def = escape_html(spec.default_key);
        let cur = escape_html(config.key_for(spec.id));
        let modified_cls = opt_cls(config.key_for(spec.id) != spec.default_key, " modified");
        let search_key = escape_html(
            &format!("{} {} {} {}", spec.id, spec.category, spec.description, cur)
                .to_ascii_lowercase(),
        );
        let _ = write!(
            &mut rows,
            r#"<tr class="cfg-row{modified_cls}" data-search="{search_key}">
  <td class="id-col"><code>{id}</code></td>
  <td class="desc-col">{desc}</td>
  <td class="def-col"><code>{def}</code></td>
  <td class="val-col"><input class="key-input" type="text" maxlength="3" data-id="{id}" data-default="{def}" value="{cur}"></td>
</tr>"#
        );
    }

    if !plugins.is_empty() {
        rows.push_str(r#"<tr class="cat-row"><td colspan="4">Plugins</td></tr>"#);
        for p in plugins {
            let id = escape_html(&p.manifest.name);
            let desc = escape_html(&p.manifest.description);
            let def_raw = p.manifest.default_shortcut.as_deref().unwrap_or("");
            let def = escape_html(def_raw);
            let cur_raw = config.plugin_key_for(&p.manifest.name);
            let cur = escape_html(cur_raw);
            let modified_cls = if cur_raw != def_raw { " modified" } else { "" };
            let search_key = escape_html(
                &format!(
                    "plugin {} {} {}",
                    p.manifest.name, p.manifest.description, cur_raw
                )
                .to_ascii_lowercase(),
            );
            let _ = write!(
                &mut rows,
                r#"<tr class="cfg-row{modified_cls}" data-search="{search_key}">
  <td class="id-col"><code>plugin:{id}</code></td>
  <td class="desc-col">{desc}</td>
  <td class="def-col"><code>{def}</code></td>
  <td class="val-col"><input class="key-input plugin-key-input" type="text" maxlength="3" data-plugin="{id}" data-default="{def}" value="{cur}"></td>
</tr>"#
            );
        }
    }

    format!(
        r#"<!DOCTYPE html>
<html lang="en">
<head>
<meta charset="utf-8">
<title>nservo — Config</title>
<style>
  :root {{ color-scheme: dark; }}
  body {{
    margin: 0; padding: 2.5rem 2rem 5rem; background: #1a1b26; color: #c0caf5;
    font-family: "JetBrains Mono", "Fira Code", monospace; line-height: 1.55;
  }}
  main {{ max-width: 900px; margin: 0 auto; }}
  h1 {{ color: #7aa2f7; font-size: 1.75rem; margin: 0 0 0.25rem; }}
  .subtitle {{ color: #787c99; margin: 0 0 1.25rem; font-size: 0.88rem; }}
  .toolbar {{ display: flex; gap: 0.6rem; align-items: center; margin-bottom: 1rem; flex-wrap: wrap; }}
  .filter {{
    flex: 1; min-width: 220px; background: #24283b; color: #c0caf5;
    border: 1px solid #3b4261; border-radius: 5px; padding: 0.45rem 0.75rem; font: inherit;
  }}
  .btn {{
    background: #7aa2f7; color: #16161e; border: none; border-radius: 5px;
    padding: 0.48rem 1rem; font: inherit; font-weight: bold; cursor: pointer;
  }}
  .btn:hover {{ background: #89b4fa; }}
  .btn.secondary {{ background: #292e42; color: #c0caf5; }}
  .btn.secondary:hover {{ background: #3b4261; }}
  #banner {{
    display: none; padding: 0.55rem 0.85rem; border-radius: 5px; margin-bottom: 1rem;
    font-size: 0.9rem; font-weight: bold;
  }}
  #banner.ok {{ display: block; background: #22372c; color: #9ece6a; border: 1px solid #9ece6a; }}
  #banner.err {{ display: block; background: #3b2029; color: #f7768e; border: 1px solid #f7768e; }}
  table {{ width: 100%; border-collapse: collapse; }}
  th {{ text-align: left; color: #787c99; font-size: 0.8rem; border-bottom: 1px solid #292e42; padding: 0.4rem 0.5rem; }}
  td {{ padding: 0.45rem 0.5rem; border-bottom: 1px solid #24283b; vertical-align: middle; }}
  tr.cat-row td {{ color: #bb9af7; font-weight: bold; padding-top: 1.15rem; border-bottom: 1px solid #292e42; }}
  tr.modified .key-input, tr.modified .text-input {{ border-color: #e0af68; color: #e0af68; }}
  tr.modified .seg-btn.active {{ background: #e0af68; color: #16161e; border-color: #e0af68; }}
  .seg-group {{ display: inline-flex; gap: 4px; }}
  .seg-btn {{ background: #16161e; color: #787c99; border: 1px solid #3b4261; border-radius: 4px; padding: 0.28rem 0.5rem; font: inherit; font-size: 0.82rem; cursor: pointer; }}
  .seg-btn:hover {{ border-color: #7aa2f7; color: #c0caf5; }}
  .seg-btn.active {{ background: #9ece6a; color: #16161e; border-color: #9ece6a; font-weight: bold; }}
  .key-input, .text-input {{
    background: #16161e; color: #9ece6a;
    border: 1px solid #3b4261; border-radius: 4px; padding: 0.28rem 0.4rem;
    font: inherit; font-weight: bold;
  }}
  .key-input {{ width: 64px; text-align: center; }}
  .text-input {{ width: 220px; font-weight: normal; }}
  .key-input:focus, .text-input:focus {{ border-color: #7aa2f7; outline: none; }}
  code {{ background: #24283b; padding: 0.1rem 0.35rem; border-radius: 3px; color: #e0af68; }}
  .id-col {{ width: 190px; }}
  .def-col {{ width: 130px; text-align: center; }}
  .val-col {{ width: 235px; text-align: center; }}
</style>
</head>
<body>
<main>
  <h1>nservo — about:config</h1>
  <p class="subtitle">Saved to <code>{path_html}</code>. Press <code>i</code> (or click an input) to edit preferences and 1–2 char or <code>F1</code>–<code>F12</code> shortcuts; shortcuts apply immediately and User-Agent applies to new tabs.</p>
  <div id="banner"></div>
  <div class="toolbar">
    <input id="filter" class="filter" type="search" placeholder="Filter preferences by name, value, or description...">
    <button id="save-btn" class="btn" type="button">Save</button>
    <button id="reset-btn" class="btn secondary" type="button">Reset Defaults</button>
  </div>
  <table>
    <thead><tr><th>Option</th><th>Description</th><th>Default</th><th>Value</th></tr></thead>
    <tbody>{rows}</tbody>
  </table>
</main>
<script>
(function() {{
  var banner = document.getElementById('banner');
  window.__nservoConfigStatus = function(ok, msg) {{
    banner.className = ok ? 'ok' : 'err';
    banner.textContent = msg;
  }};
  function postConfig(payload) {{
    var h = window.servoGtk && window.servoGtk.messageHandlers && window.servoGtk.messageHandlers.{CONFIG_MESSAGE_HANDLER};
    if (h) h.postMessage(payload);
    else window.__nservoConfigStatus(false, 'Config bridge unavailable');
  }}
  document.getElementById('save-btn').addEventListener('click', function() {{
    var map = {{}};
    var pmap = {{}};
    var inputs = document.querySelectorAll('.key-input');
    for (var i = 0; i < inputs.length; i++) {{
      var val = inputs[i].value.trim();
      if (inputs[i].dataset.plugin) {{
        if (val) pmap[inputs[i].dataset.plugin] = val;
      }} else {{
        map[inputs[i].dataset.id] = val;
      }}
    }}
    var uaEl = document.getElementById('ua-input');
    var ua = uaEl ? uaEl.value.trim() : '';
    var tbvEl = document.getElementById('tab-bar-visibility');
    var tbv = tbvEl ? tbvEl.dataset.value : 'always';
    postConfig({{ action: 'save', user_agent: ua, tab_bar_visibility: tbv, keybindings: map, plugin_keybindings: pmap }});
  }});
  document.getElementById('reset-btn').addEventListener('click', function() {{
    postConfig({{ action: 'reset' }});
  }});
  document.getElementById('filter').addEventListener('input', function(ev) {{
    var q = (ev.target.value || '').trim().toLowerCase();
    var rows = document.querySelectorAll('tr.cfg-row');
    for (var i = 0; i < rows.length; i++) {{
      var hay = rows[i].dataset.search || '';
      rows[i].style.display = (!q || hay.indexOf(q) !== -1) ? '' : 'none';
    }}
  }});
  var inputs = document.querySelectorAll('.key-input, .text-input');
  for (var j = 0; j < inputs.length; j++) {{
    inputs[j].addEventListener('input', function(ev) {{
      var inp = ev.target;
      var row = inp.closest('tr');
      if (row) row.classList.toggle('modified', inp.value.trim() !== inp.dataset.default);
    }});
  }}
  var segs = document.querySelectorAll('.seg-btn');
  for (var k = 0; k < segs.length; k++) {{
    segs[k].addEventListener('click', function(ev) {{
      var btn = ev.currentTarget, grp = btn.closest('.seg-group'), row = btn.closest('tr');
      if (!grp) return;
      grp.dataset.value = btn.dataset.value;
      grp.querySelectorAll('.seg-btn').forEach(function(b) {{ b.classList.toggle('active', b === btn); }});
      if (row) row.classList.toggle('modified', btn.dataset.value !== grp.dataset.default);
    }});
  }}
}})();
</script>
</body>
</html>"#
    )
}

/// Build JS to update the inline feedback banner on `about:config`.
pub fn config_feedback_script(ok: bool, message: &str) -> String {
    let ok_js = if ok { "true" } else { "false" };
    let msg_json = serde_json::to_string(message).unwrap_or_else(|_| "\"\"".to_string());
    format!(
        "if (window.__nservoConfigStatus) {{ window.__nservoConfigStatus({ok_js}, {msg_json}); }}"
    )
}

fn opt_cls(cond: bool, cls: &'static str) -> &'static str {
    if cond { cls } else { "" }
}

fn escape_html(input: &str) -> String {
    let mut out = String::with_capacity(input.len());
    for ch in input.chars() {
        match ch {
            '&' => out.push_str("&amp;"),
            '<' => out.push_str("&lt;"),
            '>' => out.push_str("&gt;"),
            '"' => out.push_str("&quot;"),
            '\'' => out.push_str("&#39;"),
            other => out.push(other),
        }
    }
    out
}
