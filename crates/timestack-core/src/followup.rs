//! Follow-up reminders: an email sent with "Remind me if there is no reply"
//! is watched until a reply comes or the time is up.
//!
//! Feature doc: docs/features/39-follow-ups.md

use serde::{Deserialize, Serialize};

use crate::Id;

/// The longest wait a follow-up can have, in days.
pub const MAX_DAYS: u16 = 365;

/// Where a follow-up stands.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum FollowState {
    /// Waiting for a reply, before the time is up.
    #[default]
    Waiting,
    /// The time is up and no reply came: shown in Mail and notified once.
    Due,
    /// A reply came.
    Replied,
    /// Put away by the person (Done), or the email was not sent.
    Done,
}

/// An email waiting for a reply.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct FollowUp {
    /// Its ID: the outbox ID of the email.
    pub id: Id,
    /// The account it was sent from.
    pub account: Id,
    /// The Message-ID of the email sent, without angle brackets.
    pub message_id: String,
    /// Its subject.
    pub subject: String,
    /// Who it was sent to: the addresses whose reply counts.
    pub to: Vec<String>,
    /// When it was queued, Unix milliseconds; replies before this do not count.
    pub sent: i64,
    /// When to remind, Unix milliseconds.
    pub due: i64,
    /// Where it stands.
    #[serde(default)]
    pub state: FollowState,
    /// The reminder was shown.
    #[serde(default)]
    pub notified: bool,
}

impl FollowUp {
    /// Whether it still needs watching: waiting or due.
    #[must_use]
    pub fn open(&self) -> bool {
        matches!(self.state, FollowState::Waiting | FollowState::Due)
    }

    /// The new state at `now`, given whether a reply came.
    #[must_use]
    pub fn next_state(&self, now: i64, replied: bool) -> FollowState {
        match self.state {
            FollowState::Waiting | FollowState::Due if replied => FollowState::Replied,
            FollowState::Waiting if now >= self.due => FollowState::Due,
            s => s,
        }
    }
}

/// When to remind for a wait in days from `sent`, at the same time of day.
#[must_use]
pub fn due_after(sent: i64, days: u16) -> i64 {
    sent + i64::from(days.clamp(1, MAX_DAYS)) * 86_400_000
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn follow_ups_move_on() {
        let f = FollowUp { sent: 0, due: due_after(0, 3), ..FollowUp::default() };
        assert_eq!(f.due, 3 * 86_400_000, "three days");
        assert_eq!(f.next_state(86_400_000, false), FollowState::Waiting, "too early");
        assert_eq!(f.next_state(f.due, false), FollowState::Due, "time is up");
        assert_eq!(f.next_state(1, true), FollowState::Replied, "a reply came");
        let done = FollowUp { state: FollowState::Done, ..f.clone() };
        assert_eq!(done.next_state(f.due, true), FollowState::Done, "put away stays put away");
        assert!(!done.open(), "not open");
        assert_eq!(due_after(0, 0), 86_400_000, "at least a day");
    }
}
