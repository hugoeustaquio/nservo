use std::cell::RefCell;
use std::fs;
use std::path::{Path, PathBuf};

use crate::core::TabInfo;

const ACTIVE_MAX_CHARS: usize = 22;
const INACTIVE_MAX_CHARS: usize = 18;
const INACTIVE_MIN_CHARS: usize = 8;

/// Atomically exports open tabs to `$XDG_RUNTIME_DIR/nservo-tabs.tsv`
/// so external status bars (e.g. `i3status-rust`) can render them.
pub struct TabsExporter {
    path: PathBuf,
    last_payload: RefCell<Option<String>>,
}

impl TabsExporter {
    pub fn new() -> Self {
        Self::with_path(default_tabs_export_path())
    }

    pub fn with_path(path: PathBuf) -> Self {
        Self {
            path,
            last_payload: RefCell::new(None),
        }
    }

    pub fn has_written(&self) -> bool {
        self.last_payload.borrow().is_some()
    }

    /// Write tabs only when the rendered TSV differs from the last write.
    pub fn sync(&self, tabs: &[TabInfo], active_index: usize) {
        let payload = format_tabs_tsv(tabs, active_index);
        if self.last_payload.borrow().as_deref() == Some(payload.as_str()) {
            return;
        }
        self.write_payload(payload);
    }

    /// Unconditionally write tabs (e.g. when this window gains focus).
    pub fn force_sync(&self, tabs: &[TabInfo], active_index: usize) {
        let payload = format_tabs_tsv(tabs, active_index);
        self.write_payload(payload);
    }

    /// Remove the exported file when the browser exits.
    pub fn clear(&self) {
        *self.last_payload.borrow_mut() = None;
        let _ = fs::remove_file(tmp_path_for(&self.path));
        let _ = fs::remove_file(&self.path);
    }

    fn write_payload(&self, payload: String) {
        let tmp = tmp_path_for(&self.path);
        if fs::write(&tmp, &payload).is_ok() && fs::rename(&tmp, &self.path).is_ok() {
            *self.last_payload.borrow_mut() = Some(payload);
        } else {
            let _ = fs::remove_file(&tmp);
        }
    }
}

pub fn default_tabs_export_path() -> PathBuf {
    match std::env::var_os("XDG_RUNTIME_DIR") {
        Some(dir) if !dir.is_empty() => PathBuf::from(dir).join("nservo-tabs.tsv"),
        _ => PathBuf::from("/tmp/nservo-tabs.tsv"),
    }
}

fn tmp_path_for(path: &Path) -> PathBuf {
    let mut name = path.as_os_str().to_os_string();
    name.push(".tmp");
    PathBuf::from(name)
}

pub fn format_tabs_tsv(tabs: &[TabInfo], active_index: usize) -> String {
    let count = tabs.len();
    if count == 0 {
        return String::new();
    }

    let inactive_max = if count <= 4 {
        INACTIVE_MAX_CHARS
    } else {
        (100 / count)
            .saturating_sub(5)
            .clamp(INACTIVE_MIN_CHARS, INACTIVE_MAX_CHARS)
    };

    let mut out = String::new();
    for (idx, tab) in tabs.iter().enumerate() {
        let is_active = idx == active_index;
        let limit = if is_active {
            ACTIVE_MAX_CHARS
        } else {
            inactive_max
        };
        let title = truncate_title(tab.display_title(), limit);
        out.push_str(&(idx + 1).to_string());
        out.push('\t');
        out.push(if is_active { '1' } else { '0' });
        out.push('\t');
        out.push_str(&title);
        out.push('\n');
    }
    out
}

fn truncate_title(raw: &str, max_chars: usize) -> String {
    let collapsed: String = raw.split_whitespace().collect::<Vec<_>>().join(" ");
    let mut chars = collapsed.chars();
    let prefix: String = chars.by_ref().take(max_chars).collect();
    if chars.next().is_none() {
        return prefix;
    }
    let trimmed: String = prefix
        .chars()
        .take(max_chars.saturating_sub(1).max(1))
        .collect();
    format!("{}…", trimmed.trim_end())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn make_tab(id: u64, title: &str, url: &str) -> TabInfo {
        TabInfo {
            id,
            url: url.to_string(),
            title: title.to_string(),
            is_loading: false,
        }
    }

    #[test]
    fn formats_tabs_with_active_flag_and_sanitized_whitespace() {
        let tabs = vec![
            make_tab(1, "GitHub\tHome\nPage", "https://github.com"),
            make_tab(2, "A very long page title that should be truncated cleanly", "https://example.com"),
            make_tab(3, "", "https://servo.org"),
        ];
        let tsv = format_tabs_tsv(&tabs, 1);
        let lines: Vec<&str> = tsv.lines().collect();
        assert_eq!(lines.len(), 3);
        assert_eq!(lines[0], "1\t0\tGitHub Home Page");
        assert!(lines[1].starts_with("2\t1\t"));
        assert!(lines[1].ends_with('…'));
        assert!(lines[1].split('\t').nth(2).unwrap().chars().count() <= ACTIVE_MAX_CHARS);
        assert_eq!(lines[2], "3\t0\thttps://servo.org");
    }

    #[test]
    fn shrinks_inactive_limit_when_many_tabs_open() {
        let tabs: Vec<TabInfo> = (1..=8)
            .map(|i| make_tab(i, "VeryLongTabTitleName", "https://example.com"))
            .collect();
        let tsv = format_tabs_tsv(&tabs, 0);
        let lines: Vec<&str> = tsv.lines().collect();
        let active_title = lines[0].split('\t').nth(2).unwrap();
        let inactive_title = lines[1].split('\t').nth(2).unwrap();
        assert!(active_title.chars().count() <= ACTIVE_MAX_CHARS);
        assert!(inactive_title.chars().count() <= 10);
    }

    #[test]
    fn exporter_writes_and_clears_file() {
        let path = std::env::temp_dir().join(format!("nservo-tabs-test-{}.tsv", std::process::id()));
        let exporter = TabsExporter::with_path(path.clone());
        let tabs = vec![make_tab(1, "Servo", "https://servo.org")];
        exporter.sync(&tabs, 0);
        assert_eq!(fs::read_to_string(&path).unwrap(), "1\t1\tServo\n");
        exporter.clear();
        assert!(!path.exists());
    }
}
