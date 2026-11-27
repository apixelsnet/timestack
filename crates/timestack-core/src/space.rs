//! Spaces: profiles over calendars and mailboxes. The window no longer sets
//! active hours; `schedule` and `hold` stay in the data so older files load.
//!
//! Feature doc: docs/features/09-spaces.md

use std::fmt;

use serde::{Deserialize, Serialize};

use crate::Color;

/// IDs that name filters rather than spaces.
pub const RESERVED_IDS: [&str; 4] = ["all", "shared", "mine", "free"];

/// The short ID of a space, such as `work`.
#[derive(Clone, Debug, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(transparent)]
pub struct SpaceId(String);

impl SpaceId {
    /// Wraps an existing space ID.
    #[must_use]
    pub fn new(id: impl Into<String>) -> Self {
        Self(id.into())
    }

    /// The ID as text.
    #[must_use]
    pub fn as_str(&self) -> &str {
        &self.0
    }

    /// A new ID from a space's name that differs from every ID in `taken`
    /// and from the reserved filter names.
    #[must_use]
    pub fn from_name(name: &str, taken: &[Self]) -> Self {
        let mut base = String::new();
        for c in name.to_lowercase().chars() {
            if c.is_ascii_alphanumeric() {
                base.push(c);
            } else if !base.ends_with('-') && !base.is_empty() {
                base.push('-');
            }
        }
        let base = base.trim_end_matches('-').to_owned();
        let base = if base.is_empty() { "space".to_owned() } else { base };
        let free = |id: &str| !RESERVED_IDS.contains(&id) && !taken.iter().any(|t| t.0 == id);
        if free(&base) {
            return Self(base);
        }
        (2u32..).map(|n| format!("{base}-{n}")).find(|id| free(id)).map_or_else(|| Self(base.clone()), Self)
    }
}

impl fmt::Display for SpaceId {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.0)
    }
}

/// Minutes in a day.
pub const DAY_MINUTES: u16 = 24 * 60;

/// Active hours on one day, in minutes from midnight: `from` up to `to`.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub struct HourRange {
    /// First active minute.
    pub from: u16,
    /// First minute no longer active; 1440 is midnight at the end of the day.
    pub to: u16,
}

impl HourRange {
    /// A range from hour `from` to hour `to`.
    #[must_use]
    pub const fn hours(from: u16, to: u16) -> Self {
        Self { from: from * 60, to: to * 60 }
    }

    /// Whether the minute of the day falls inside.
    #[must_use]
    pub const fn contains(self, minute: u16) -> bool {
        minute >= self.from && minute < self.to
    }

    /// Whether the range is in order and inside the day.
    #[must_use]
    pub const fn is_valid(self) -> bool {
        self.from < self.to && self.to <= DAY_MINUTES
    }
}

/// Active hours for each weekday, Sunday first. `None` means not active.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize, Default)]
#[serde(transparent)]
pub struct Schedule(pub [Option<HourRange>; 7]);

impl Schedule {
    /// The hours on a weekday, counted from Sunday (0) to Saturday (6).
    #[must_use]
    pub fn on(&self, weekday_from_sunday: usize) -> Option<HourRange> {
        self.0.get(weekday_from_sunday).copied().flatten()
    }

    /// Whether the space is active at that weekday and minute.
    #[must_use]
    pub fn is_active(&self, weekday_from_sunday: usize, minute: u16) -> bool {
        self.on(weekday_from_sunday).is_some_and(|r| r.contains(minute))
    }

    /// Plain words for the schedule, as shown under a space's name.
    #[must_use]
    pub fn summary(&self) -> String {
        if let Some(p) = Preset::of(self) {
            return p.label().to_owned();
        }
        match self.0.iter().filter(|d| d.is_some()).count() {
            0 => Preset::Never.label().to_owned(),
            1 => "1 day a week".to_owned(),
            n => format!("{n} days a week"),
        }
    }
}

/// Ready-made schedules offered in Settings › Spaces.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum Preset {
    /// Every day, all day.
    AnyTime,
    /// Monday to Friday, 9:00 to 18:00.
    Weekdays,
    /// Monday to Friday 18:00 to midnight, and Saturday and Sunday all day.
    EveningsAndWeekends,
    /// Saturday and Sunday, all day.
    WeekendsOnly,
    /// Never on by schedule; switched by hand.
    Never,
}

impl Preset {
    /// Every preset, in the order the menu shows them.
    pub const ALL: [Self; 5] = [Self::AnyTime, Self::Weekdays, Self::EveningsAndWeekends, Self::WeekendsOnly, Self::Never];

    /// The menu label.
    #[must_use]
    pub const fn label(self) -> &'static str {
        match self {
            Self::AnyTime => "Any time",
            Self::Weekdays => "Weekdays, 9 to 6",
            Self::EveningsAndWeekends => "Evenings and weekends",
            Self::WeekendsOnly => "Weekends only",
            Self::Never => "Never, I switch by hand",
        }
    }

    /// The schedule this preset stands for.
    #[must_use]
    pub fn schedule(self) -> Schedule {
        let mut days = [None; 7];
        for (d, slot) in days.iter_mut().enumerate() {
            let weekday = (1..=5).contains(&d);
            *slot = match self {
                Self::AnyTime => Some(HourRange::hours(0, 24)),
                Self::Weekdays => weekday.then_some(HourRange::hours(9, 18)),
                Self::EveningsAndWeekends => Some(if weekday { HourRange::hours(18, 24) } else { HourRange::hours(0, 24) }),
                Self::WeekendsOnly => (!weekday).then_some(HourRange::hours(0, 24)),
                Self::Never => None,
            };
        }
        Schedule(days)
    }

    /// The preset a schedule matches exactly, if any.
    #[must_use]
    pub fn of(schedule: &Schedule) -> Option<Self> {
        Self::ALL.into_iter().find(|p| p.schedule() == *schedule)
    }
}

/// A space: a profile with its own color, hours and sources.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Space {
    /// Short ID, such as `work`.
    pub id: SpaceId,
    /// Name shown everywhere.
    pub name: String,
    /// The space's color.
    pub color: Color,
    /// Active hours. Kept so older data loads; nothing reads it now.
    pub schedule: Schedule,
    /// Hold notifications outside the active hours. Kept so older data loads; ignored.
    #[serde(default)]
    pub hold: bool,
    /// Hours a week the space aims for, shown on Today's balance.
    #[serde(default)]
    pub goal_hours: Option<u16>,
}

/// The spaces a new install starts with.
#[must_use]
pub fn default_spaces() -> Vec<Space> {
    let space = |id: &str, name: &str, color: Color, preset: Preset, hold: bool, goal: u16| Space {
        id: SpaceId::new(id),
        name: name.to_owned(),
        color,
        schedule: preset.schedule(),
        hold,
        goal_hours: Some(goal),
    };
    vec![
        space("life", "Life", Color::rgb(0xC4, 0x31, 0x4B), Preset::EveningsAndWeekends, false, 14),
        space("work", "Work", Color::rgb(0x0F, 0x6C, 0xBD), Preset::Weekdays, true, 35),
        space("studio", "Studio", Color::rgb(0xCA, 0x50, 0x10), Preset::AnyTime, false, 8),
    ]
}

/// The first space whose hours contain that weekday and minute. Earlier
/// spaces in the list win, so the order in Settings › Spaces is the priority.
#[must_use]
pub fn active_space_at(spaces: &[Space], weekday_from_sunday: usize, minute: u16) -> Option<&Space> {
    spaces.iter().find(|s| s.schedule.is_active(weekday_from_sunday, minute))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn auto_switch_follows_order_and_hours() {
        let spaces = default_spaces();
        assert_eq!(active_space_at(&spaces, 2, 10 * 60 + 40).map(|s| s.id.as_str()), Some("work"), "Tuesday morning is Work");
        assert_eq!(active_space_at(&spaces, 2, 19 * 60).map(|s| s.id.as_str()), Some("life"), "Tuesday evening is Life");
        assert_eq!(active_space_at(&spaces, 6, 12 * 60).map(|s| s.id.as_str()), Some("life"), "Saturday is Life");
    }

    #[test]
    fn presets_round_trip() {
        for p in Preset::ALL {
            assert_eq!(Preset::of(&p.schedule()), Some(p), "{p:?} is recognized");
        }
        let mut custom = Preset::Weekdays.schedule();
        custom.0[1] = Some(HourRange::hours(8, 12));
        assert_eq!(Preset::of(&custom), None, "a changed day is custom");
        assert_eq!(custom.summary(), "5 days a week", "custom summary counts days");
    }

    #[test]
    fn ids_from_names() {
        let taken = vec![SpaceId::new("side-project")];
        assert_eq!(SpaceId::from_name("Side  Project!", &taken).as_str(), "side-project-2", "taken IDs get a number");
        assert_eq!(SpaceId::from_name("All", &[]).as_str(), "all-2", "reserved names get a number");
        assert_eq!(SpaceId::from_name("???", &[]).as_str(), "space", "empty names become space");
    }
}
