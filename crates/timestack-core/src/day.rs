//! A day's shape: free time, stacks of overlapping items, and load.
//!
//! Feature doc: docs/features/08-calendar-views.md

use serde::Serialize;

/// A stretch of minutes in a day, `from` up to `to`.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
pub struct Span {
    /// First minute.
    pub from: u16,
    /// First minute after.
    pub to: u16,
}

impl Span {
    /// Its length in minutes.
    #[must_use]
    pub const fn len(self) -> u16 {
        self.to.saturating_sub(self.from)
    }

    /// Whether it has no length.
    #[must_use]
    pub const fn is_empty(self) -> bool {
        self.len() == 0
    }
}

/// Free gaps of at least `min_len` minutes between `from` and `to`, given
/// busy spans in any order.
#[must_use]
pub fn free_gaps(busy: &[Span], from: u16, to: u16, min_len: u16) -> Vec<Span> {
    let mut busy: Vec<Span> = busy.iter().copied().filter(|b| b.to > from && b.from < to).collect();
    busy.sort_by_key(|b| b.from);
    let mut gaps = Vec::new();
    let mut cursor = from;
    for b in busy {
        if b.from > cursor {
            gaps.push(Span { from: cursor, to: b.from.min(to) });
        }
        cursor = cursor.max(b.to);
    }
    if cursor < to {
        gaps.push(Span { from: cursor, to });
    }
    gaps.retain(|g| g.len() >= min_len);
    gaps
}

/// Where an item sits in its stack: its lane and how many lanes the stack has.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
pub struct Lane {
    /// Index of the stack in the day.
    pub stack: usize,
    /// Column within the stack, from 0.
    pub lane: usize,
    /// Columns in the stack.
    pub lanes: usize,
}

fn close_stack(members: &mut Vec<usize>, lanes: usize, out: &mut [Lane]) {
    for &m in members.iter() {
        if let Some(l) = out.get_mut(m) {
            l.lanes = lanes;
        }
    }
    members.clear();
}

/// Groups overlapping spans into stacks and gives each span a lane. The
/// result is in the same order as `spans`.
#[must_use]
pub fn lanes(spans: &[Span]) -> Vec<Lane> {
    let mut order: Vec<(usize, Span)> = spans.iter().copied().enumerate().collect();
    order.sort_by_key(|&(_, s)| (s.from, std::cmp::Reverse(s.to)));
    let mut out = vec![Lane { stack: 0, lane: 0, lanes: 1 }; spans.len()];
    let mut stack = 0;
    let mut stack_end = 0u16;
    let mut lane_ends: Vec<u16> = Vec::new();
    let mut members: Vec<usize> = Vec::new();
    for (i, s) in order {
        if !members.is_empty() && s.from >= stack_end {
            close_stack(&mut members, lane_ends.len(), &mut out);
            lane_ends.clear();
            stack += 1;
        }
        let lane = if let Some(l) = lane_ends.iter().position(|&end| end <= s.from) {
            if let Some(end) = lane_ends.get_mut(l) {
                *end = s.to;
            }
            l
        } else {
            lane_ends.push(s.to);
            lane_ends.len() - 1
        };
        if let Some(slot) = out.get_mut(i) {
            *slot = Lane { stack, lane, lanes: 1 };
        }
        stack_end = if members.is_empty() { s.to } else { stack_end.max(s.to) };
        members.push(i);
    }
    close_stack(&mut members, lane_ends.len(), &mut out);
    out
}

/// How full a day is.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum Load {
    /// Nothing at a time.
    Free,
    /// Up to 3 hours.
    Light,
    /// Up to 6 hours.
    Busy,
    /// More than 6 hours.
    Packed,
}

impl Load {
    /// The load for minutes of timed items.
    #[must_use]
    pub const fn of(minutes: u32) -> Self {
        match minutes {
            0 => Self::Free,
            1..=180 => Self::Light,
            181..=360 => Self::Busy,
            _ => Self::Packed,
        }
    }

    /// The word shown under the day.
    #[must_use]
    pub const fn word(self) -> &'static str {
        match self {
            Self::Free => "Free",
            Self::Light => "Light",
            Self::Busy => "Busy",
            Self::Packed => "Packed",
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const fn sp(from: u16, to: u16) -> Span {
        Span { from, to }
    }

    #[test]
    fn gaps_between_meetings() {
        let busy = [sp(600, 660), sp(540, 570), sp(650, 720)];
        let gaps = free_gaps(&busy, 480, 1080, 30);
        assert_eq!(gaps, vec![sp(480, 540), sp(570, 600), sp(720, 1080)], "three gaps");
        assert!(free_gaps(&busy, 480, 1080, 61).iter().all(|g| g.len() >= 61), "short gaps dropped");
    }

    #[test]
    fn overlapping_spans_share_a_stack() {
        let spans = [sp(540, 600), sp(570, 630), sp(600, 660), sp(700, 760)];
        let l = lanes(&spans);
        assert_eq!((l[0].stack, l[0].lane, l[0].lanes), (0, 0, 2), "first in two lanes");
        assert_eq!((l[1].stack, l[1].lane), (0, 1), "second overlaps the first");
        assert_eq!((l[2].stack, l[2].lane), (0, 0), "third reuses lane 0");
        assert_eq!((l[3].stack, l[3].lanes), (1, 1), "fourth is alone");
    }

    #[test]
    fn load_words() {
        assert_eq!(Load::of(0).word(), "Free", "nothing");
        assert_eq!(Load::of(200), Load::Busy, "over three hours");
        assert_eq!(Load::of(500), Load::Packed, "over six hours");
    }
}
