use std::time::{Duration, Instant};

use serde::{Deserialize, Serialize};

/// Duration the tab bar remains visible after changing tabs in [`TabBarVisibility::Switching`].
pub const TAB_BAR_SWITCHING_DURATION: Duration = Duration::from_secs(2);

/// User preference controlling when the top tab bar is visible.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum TabBarVisibility {
    /// Tab bar is always visible (except in fullscreen mode).
    #[default]
    Always,
    /// Tab bar is never visible.
    Never,
    /// Tab bar is visible only for 2 seconds when changing tabs.
    Switching,
}

impl TabBarVisibility {
    /// All supported visibility values in canonical UI display order.
    pub const ALL: &'static [Self] = &[Self::Always, Self::Never, Self::Switching];

    /// Canonical lowercase string value stored in `config.json`.
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Always => "always",
            Self::Never => "never",
            Self::Switching => "switching",
        }
    }

    /// Parse a user-provided preference value (case-insensitive, trimmed).
    pub fn parse(raw: &str) -> Option<Self> {
        match raw.trim().to_ascii_lowercase().as_str() {
            "always" => Some(Self::Always),
            "never" => Some(Self::Never),
            "switching" => Some(Self::Switching),
            _ => None,
        }
    }
}

/// Pure state machine coordinating tab bar visibility policy, fullscreen state,
/// active tab transitions, and the 2-second temporary reveal window.
#[derive(Debug, Clone, Default)]
pub struct TabBarVisibilityState {
    policy: TabBarVisibility,
    fullscreen: bool,
    last_active_tab_id: Option<u64>,
    reveal_until: Option<Instant>,
}

impl TabBarVisibilityState {
    pub fn new(policy: TabBarVisibility) -> Self {
        Self {
            policy,
            fullscreen: false,
            last_active_tab_id: None,
            reveal_until: None,
        }
    }

    pub fn policy(&self) -> TabBarVisibility {
        self.policy
    }

    /// Update the user preference, clearing any active temporary reveal.
    pub fn set_policy(&mut self, policy: TabBarVisibility) {
        self.policy = policy;
        self.reveal_until = None;
    }

    /// Update fullscreen state; entering fullscreen cancels any temporary reveal.
    pub fn set_fullscreen(&mut self, fullscreen: bool) {
        self.fullscreen = fullscreen;
        if fullscreen {
            self.reveal_until = None;
        }
    }

    /// Whether the tab bar should currently be visible (when driven by a timer callback).
    pub fn is_visible(&self) -> bool {
        if self.fullscreen {
            return false;
        }
        match self.policy {
            TabBarVisibility::Always => true,
            TabBarVisibility::Never => false,
            TabBarVisibility::Switching => self.reveal_until.is_some(),
        }
    }

    /// Deterministic visibility check at timestamp `now` (for unit/integration tests).
    pub fn is_visible_at(&self, now: Instant) -> bool {
        if self.fullscreen {
            return false;
        }
        match self.policy {
            TabBarVisibility::Always => true,
            TabBarVisibility::Never => false,
            TabBarVisibility::Switching => self.reveal_until.is_some_and(|until| now < until),
        }
    }

    /// Observe the currently active tab ID.
    ///
    /// Transitions from `None -> Some(_)` (initial tab opened at startup) do not
    /// trigger a reveal. Transitions between two distinct tabs (`Some(a) -> Some(b)`)
    /// arm the 2-second reveal window in [`TabBarVisibility::Switching`] mode and
    /// return `true` when the caller should schedule/reset its hide timer.
    pub fn on_active_tab(&mut self, active_tab_id: Option<u64>, now: Instant) -> bool {
        let prev = self.last_active_tab_id;
        self.last_active_tab_id = active_tab_id;
        match (prev, active_tab_id) {
            (Some(old_id), Some(new_id)) if old_id != new_id => self.trigger_switch(now),
            _ => false,
        }
    }

    /// Explicitly record a tab-switch action (e.g. `gt` / `gT`).
    /// Returns `true` when the caller should schedule/reset the 2-second hide timer.
    pub fn trigger_switch(&mut self, now: Instant) -> bool {
        if self.fullscreen || self.policy != TabBarVisibility::Switching {
            return false;
        }
        self.reveal_until = Some(now + TAB_BAR_SWITCHING_DURATION);
        true
    }

    /// Clear the active reveal window when the scheduled 2-second timer fires.
    pub fn expire_reveal(&mut self) {
        self.reveal_until = None;
    }

    /// Clear the reveal window if `now` has reached or passed the deadline.
    pub fn expire_if_elapsed(&mut self, now: Instant) {
        if self.reveal_until.is_some_and(|until| now >= until) {
            self.reveal_until = None;
        }
    }
}
