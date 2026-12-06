use std::collections::HashMap;

use crate::core::{BrowserAction, Mode};

/// Metadata describing one customizable Normal-mode keyboard shortcut.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ShortcutSpec {
    pub id: &'static str,
    pub default_key: &'static str,
    pub category: &'static str,
    pub description: &'static str,
}

/// Canonical registry of all customizable Normal-mode shortcuts.
pub const SHORTCUT_SPECS: &[ShortcutSpec] = &[
    ShortcutSpec {
        id: "scroll_down",
        default_key: "j",
        category: "Navigation",
        description: "Scroll down (supports numeric count)",
    },
    ShortcutSpec {
        id: "scroll_up",
        default_key: "k",
        category: "Navigation",
        description: "Scroll up (supports numeric count)",
    },
    ShortcutSpec {
        id: "scroll_left",
        default_key: "h",
        category: "Navigation",
        description: "Scroll left (supports numeric count)",
    },
    ShortcutSpec {
        id: "scroll_right",
        default_key: "l",
        category: "Navigation",
        description: "Scroll right (supports numeric count)",
    },
    ShortcutSpec {
        id: "scroll_top",
        default_key: "gg",
        category: "Navigation",
        description: "Scroll to top of page",
    },
    ShortcutSpec {
        id: "scroll_bottom",
        default_key: "G",
        category: "Navigation",
        description: "Scroll to bottom of page",
    },
    ShortcutSpec {
        id: "go_back",
        default_key: "H",
        category: "Navigation",
        description: "Navigate back in history",
    },
    ShortcutSpec {
        id: "go_forward",
        default_key: "L",
        category: "Navigation",
        description: "Navigate forward in history",
    },
    ShortcutSpec {
        id: "reload",
        default_key: "r",
        category: "Navigation",
        description: "Reload current tab",
    },
    ShortcutSpec {
        id: "next_tab",
        default_key: "gt",
        category: "Tabs",
        description: "Switch to next tab",
    },
    ShortcutSpec {
        id: "prev_tab",
        default_key: "gT",
        category: "Tabs",
        description: "Switch to previous tab",
    },
    ShortcutSpec {
        id: "close_tab",
        default_key: "d",
        category: "Tabs",
        description: "Close current tab",
    },
    ShortcutSpec {
        id: "reopen_tab",
        default_key: "u",
        category: "Tabs",
        description: "Reopen last closed tab",
    },
    ShortcutSpec {
        id: "open_prompt",
        default_key: "o",
        category: "Commands & Modes",
        description: "Open command bar with :open",
    },
    ShortcutSpec {
        id: "open_new_tab_prompt",
        default_key: "O",
        category: "Commands & Modes",
        description: "Open command bar with :Open",
    },
    ShortcutSpec {
        id: "edit_url",
        default_key: "go",
        category: "Commands & Modes",
        description: "Edit current tab URL in command bar",
    },
    ShortcutSpec {
        id: "command_mode",
        default_key: ":",
        category: "Commands & Modes",
        description: "Enter Command mode",
    },
    ShortcutSpec {
        id: "insert_mode",
        default_key: "i",
        category: "Commands & Modes",
        description: "Enter Insert mode",
    },
    ShortcutSpec {
        id: "hints",
        default_key: "f",
        category: "Hints & Search",
        description: "Follow links/inputs with hints",
    },
    ShortcutSpec {
        id: "hints_new_tab",
        default_key: "F",
        category: "Hints & Search",
        description: "Open link in new tab with hints",
    },
    ShortcutSpec {
        id: "search",
        default_key: "/",
        category: "Hints & Search",
        description: "Search text in current page",
    },
    ShortcutSpec {
        id: "search_next",
        default_key: "n",
        category: "Hints & Search",
        description: "Jump to next search match",
    },
    ShortcutSpec {
        id: "search_prev",
        default_key: "N",
        category: "Hints & Search",
        description: "Jump to previous search match",
    },
    ShortcutSpec {
        id: "add_bookmark",
        default_key: "b",
        category: "Library & Tools",
        description: "Bookmark current page",
    },
    ShortcutSpec {
        id: "show_bookmarks",
        default_key: "B",
        category: "Library & Tools",
        description: "Open bookmarks page (about:bookmarks)",
    },
    ShortcutSpec {
        id: "show_history",
        default_key: "gh",
        category: "Library & Tools",
        description: "Open browsing history (about:history)",
    },
    ShortcutSpec {
        id: "toggle_inspector",
        default_key: "wi",
        category: "Library & Tools",
        description: "Toggle Web Inspector drawer",
    },
    ShortcutSpec {
        id: "fullscreen",
        default_key: "F11",
        category: "Window",
        description: "Toggle fullscreen mode",
    },
];

/// Parse a named function key (`F1`–`F12`, case-insensitive) into its number `1..=12`.
pub fn parse_function_key(seq: &str) -> Option<u8> {
    let rest = seq.strip_prefix('F').or_else(|| seq.strip_prefix('f'))?;
    if rest.is_empty() || rest.starts_with('0') || !rest.bytes().all(|b| b.is_ascii_digit()) {
        return None;
    }
    let num: u8 = rest.parse().ok()?;
    (1..=12).contains(&num).then_some(num)
}

/// Canonicalize a trimmed shortcut string (`f11` -> `F11`, other bindings unchanged).
pub(crate) fn canonicalize_shortcut(seq: &str) -> String {
    match parse_function_key(seq) {
        Some(num) => format!("F{num}"),
        None => seq.to_string(),
    }
}

/// Validate a sequence of `(label, shortcut)` bindings for syntax, duplicates, and prefix clashes.
pub(crate) fn validate_keybindings<'a>(
    entries: impl Iterator<Item = (String, &'a str)>,
) -> Result<(), String> {
    let mut seen: HashMap<String, String> = HashMap::new();
    let mut single_chars: HashMap<char, String> = HashMap::new();
    let mut prefixes: HashMap<char, String> = HashMap::new();

    for (label, seq) in entries {
        if let Some(fn_num) = parse_function_key(seq) {
            let canon = format!("F{fn_num}");
            if let Some(other) = seen.insert(canon.clone(), label.clone()) {
                return Err(format!(
                    "Duplicate shortcut '{canon}' assigned to '{other}' and '{label}'"
                ));
            }
            continue;
        }
        let chars: Vec<char> = seq.chars().collect();
        if chars.is_empty() || chars.len() > 2 {
            return Err(format!(
                "'{label}' must be 1–2 characters or F1–F12 (got '{seq}')"
            ));
        }
        if chars.iter().any(|c| c.is_whitespace() || c.is_control()) {
            return Err(format!(
                "'{label}' cannot contain whitespace or control chars"
            ));
        }
        if matches!(chars[0], '1'..='9') {
            return Err(format!(
                "'{label}' cannot start with digit '{}' (reserved for counts)",
                chars[0]
            ));
        }
        if let Some(other) = seen.insert(seq.to_string(), label.clone()) {
            return Err(format!(
                "Duplicate shortcut '{seq}' assigned to '{other}' and '{label}'"
            ));
        }
        if chars.len() == 1 {
            single_chars.insert(chars[0], label);
        } else {
            prefixes.insert(chars[0], label);
        }
    }
    for (ch, single_id) in &single_chars {
        if let Some(seq_id) = prefixes.get(ch) {
            return Err(format!(
                "Shortcut '{ch}' ('{single_id}') conflicts with prefix of '{seq_id}'"
            ));
        }
    }
    Ok(())
}

pub(crate) fn action_for_id(id: &str, count: u32) -> Option<BrowserAction> {
    Some(match id {
        "scroll_down" => BrowserAction::ScrollDown(count),
        "scroll_up" => BrowserAction::ScrollUp(count),
        "scroll_left" => BrowserAction::ScrollLeft(count),
        "scroll_right" => BrowserAction::ScrollRight(count),
        "scroll_top" => BrowserAction::ScrollTop,
        "scroll_bottom" => BrowserAction::ScrollBottom,
        "go_back" => BrowserAction::GoBack,
        "go_forward" => BrowserAction::GoForward,
        "reload" => BrowserAction::Reload,
        "next_tab" => BrowserAction::NextTab,
        "prev_tab" => BrowserAction::PrevTab,
        "close_tab" => BrowserAction::CloseTab,
        "reopen_tab" => BrowserAction::ReopenClosedTab,
        "open_prompt" => BrowserAction::EnterCommandWith("open ".to_string()),
        "open_new_tab_prompt" => BrowserAction::EnterCommandWith("Open ".to_string()),
        "edit_url" => BrowserAction::EditCurrentUrl,
        "command_mode" => BrowserAction::EnterMode(Mode::Command),
        "insert_mode" => BrowserAction::EnterMode(Mode::Insert),
        "hints" => BrowserAction::StartHints { new_tab: false },
        "hints_new_tab" => BrowserAction::StartHints { new_tab: true },
        "search" => BrowserAction::EnterMode(Mode::Search),
        "search_next" => BrowserAction::SearchNext,
        "search_prev" => BrowserAction::SearchPrev,
        "add_bookmark" => BrowserAction::AddBookmark,
        "show_bookmarks" => BrowserAction::ShowBookmarks,
        "show_history" => BrowserAction::ShowHistory(None),
        "toggle_inspector" => BrowserAction::ToggleInspector,
        "fullscreen" => BrowserAction::ToggleFullscreen,
        _ => return None,
    })
}
