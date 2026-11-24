//! The settings Rust acts on. The window keeps every setting in one JSON
//! object; this reads the few the agent needs and ignores the rest.
//!
//! Feature doc: docs/features/03-window-shell.md

use serde::{Deserialize, Serialize};

/// What happens when Windows starts TimeStack.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "lowercase")]
pub enum StartMode {
    /// Only the tray icon.
    #[default]
    Tray,
    /// The tray icon and the window.
    Open,
}

/// What closing the window does.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "lowercase")]
pub enum OnClose {
    /// Keep running in the tray.
    #[default]
    Tray,
    /// Quit TimeStack.
    Quit,
}

/// The settings the agent reads.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct AgentSettings {
    /// Start when you sign in to Windows.
    pub autostart: bool,
    /// What starts with Windows.
    pub start_mode: StartMode,
    /// What closing the window does.
    pub on_close: OnClose,
    /// Hide the window instead of closing it, so it reopens at once.
    pub keep_ready: bool,
    /// Default length of a new event, in minutes.
    pub ev_len: u16,
}

impl Default for AgentSettings {
    fn default() -> Self {
        Self { autostart: true, start_mode: StartMode::Tray, on_close: OnClose::Tray, keep_ready: false, ev_len: 30 }
    }
}

impl AgentSettings {
    /// Reads the agent's settings from the window's settings object; missing
    /// or unreadable values keep their defaults.
    #[must_use]
    pub fn from_json(value: &serde_json::Value) -> Self {
        let mut out = Self::default();
        let get = |k: &str| value.get(k).cloned();
        if let Some(v) = get("autostart").and_then(|v| v.as_bool()) {
            out.autostart = v;
        }
        if let Some(v) = get("startMode").and_then(|v| serde_json::from_value(v).ok()) {
            out.start_mode = v;
        }
        if let Some(v) = get("onClose").and_then(|v| serde_json::from_value(v).ok()) {
            out.on_close = v;
        }
        if let Some(v) = get("keepReady").and_then(|v| v.as_bool()) {
            out.keep_ready = v;
        }
        if let Some(v) = get("evLen").and_then(|v| v.as_u64()).and_then(|v| u16::try_from(v).ok()) {
            out.ev_len = v;
        }
        out
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reads_known_values_only() {
        let v = serde_json::json!({"autostart": false, "startMode": "open", "onClose": "weird", "theme": "dark", "evLen": 45});
        let s = AgentSettings::from_json(&v);
        assert!(!s.autostart, "autostart read");
        assert_eq!(s.start_mode, StartMode::Open, "start mode read");
        assert_eq!(s.on_close, OnClose::Tray, "unknown value keeps the default");
        assert_eq!(s.ev_len, 45, "event length read");
    }
}
