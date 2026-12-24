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

/// How dates are written (Settings › Language and time › Date format).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "lowercase")]
pub enum DateOrder {
    /// The order of the language shown.
    #[default]
    Us,
    /// Day before month.
    Eu,
    /// Year, month, day.
    Iso,
}

impl DateOrder {
    /// Whether 3/4 is April 3 in the language shown, such as `en-US`.
    #[must_use]
    pub fn day_first(self, lang: &str) -> bool {
        match self {
            Self::Eu => true,
            Self::Iso => false,
            // Of the languages offered, English (US), Japanese, Korean and Chinese put the month first.
            Self::Us => !["en", "ja", "ko", "zh"].iter().any(|l| lang.starts_with(l)),
        }
    }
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
    /// How dates are written.
    #[serde(rename = "dateFmt")]
    pub date_order: DateOrder,
    /// A notification before each event.
    pub remind: bool,
    /// Minutes before the start.
    pub lead: u16,
    /// Today's plan as one notification each morning.
    pub digest: bool,
    /// When, as minutes from midnight.
    pub digest_at: u16,
    /// No notifications between `quiet_from` and `quiet_to` (hours).
    pub quiet: bool,
    /// Start of quiet hours.
    pub quiet_from: u8,
    /// End of quiet hours.
    pub quiet_to: u8,
    /// Play the notification sound.
    pub sound: bool,
    /// Quick add from any app, such as `Ctrl+Alt+Space`.
    pub global_key: String,
    /// Tasks on the taskbar icon's jump list.
    pub jumplist: bool,
    /// The focus timer's progress on the taskbar icon.
    pub taskbar_focus: bool,
    /// Ask for Windows Hello before the window shows anything.
    pub app_lock: bool,
    /// Lock after this many minutes without input; 0 locks only when the
    /// window opens or is hidden.
    pub lock_after: u16,
}

impl Default for AgentSettings {
    fn default() -> Self {
        Self {
            autostart: true,
            start_mode: StartMode::Tray,
            on_close: OnClose::Tray,
            keep_ready: false,
            ev_len: 30,
            date_order: DateOrder::Us,
            remind: true,
            lead: 10,
            digest: true,
            digest_at: 7 * 60 + 30,
            quiet: true,
            quiet_from: 22,
            quiet_to: 7,
            sound: true,
            global_key: "Ctrl+Alt+Space".to_owned(),
            jumplist: true,
            taskbar_focus: true,
            app_lock: false,
            lock_after: 15,
        }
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
        if let Some(v) = get("dateFmt").and_then(|v| serde_json::from_value(v).ok()) {
            out.date_order = v;
        }
        let flag = |k: &str, d: bool| get(k).and_then(|v| v.as_bool()).unwrap_or(d);
        out.remind = flag("remind", out.remind);
        out.digest = flag("digest", out.digest);
        out.quiet = flag("quiet", out.quiet);
        out.sound = flag("sound", out.sound);
        out.jumplist = flag("jumplist", out.jumplist);
        out.taskbar_focus = flag("taskbarFocus", out.taskbar_focus);
        out.app_lock = flag("appLock", out.app_lock);
        if let Some(v) = get("lockAfter").and_then(|v| v.as_u64()).and_then(|v| u16::try_from(v).ok()) {
            out.lock_after = v;
        }
        if let Some(v) = get("lead").and_then(|v| v.as_u64()).and_then(|v| u16::try_from(v).ok()) {
            out.lead = v;
        }
        if let Some(v) = get("quietFrom").and_then(|v| v.as_u64()).and_then(|v| u8::try_from(v).ok()).filter(|h| *h < 24) {
            out.quiet_from = v;
        }
        if let Some(v) = get("quietTo").and_then(|v| v.as_u64()).and_then(|v| u8::try_from(v).ok()).filter(|h| *h < 24) {
            out.quiet_to = v;
        }
        if let Some((h, m)) = get("digestAt").and_then(|v| v.as_str().map(str::to_owned)).and_then(|s| {
            let (h, m) = s.split_once(':')?;
            Some((h.parse::<u16>().ok()?, m.parse::<u16>().ok()?))
        }) {
            out.digest_at = h * 60 + m;
        }
        if let Some(k) = get("keys").and_then(|k| k.get("global").and_then(|g| g.as_str().map(str::to_owned))) {
            out.global_key = k;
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
        assert!(!s.app_lock, "the app lock is off unless turned on");
        assert!(!s.date_order.day_first("en-US") && s.date_order.day_first("de"), "the order of the language");
        let eu = AgentSettings::from_json(&serde_json::json!({"dateFmt": "eu"}));
        assert!(eu.date_order.day_first("en-US"), "day before month, as chosen");
        let on = AgentSettings::from_json(&serde_json::json!({"appLock": true, "lockAfter": 5}));
        assert!(on.app_lock && on.lock_after == 5, "app lock read");
    }
}
