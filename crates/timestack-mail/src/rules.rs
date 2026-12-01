//! Mail rules: when a new inbox email matches, do something with it.
//!
//! Feature doc: docs/features/16-mail-organizing.md

use serde::{Deserialize, Serialize};
use timestack_core::mail::{Message, Stack};

/// One rule, as Settings › Mail › Rules keeps it.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Rule {
    /// `from` or `subject`.
    pub field: String,
    /// Words the field contains (any case).
    pub contains: String,
    /// `archive`, `read`, `star`, `mute`, `trash`, or `stack:<name>`. With
    /// `off:` before it, the rule is off. Versions that do not know this do
    /// nothing for it either, so going back to one never runs such a rule.
    pub then: String,
}

/// What the rules do to a message: server actions, and the message as
/// changed locally (stack, mute).
#[must_use]
pub fn apply(rules: &[Rule], m: &Message) -> (Vec<String>, Option<Stack>, bool) {
    let mut actions = Vec::new();
    let mut stack = None;
    let mut mute = false;
    for r in rules {
        let needle = r.contains.trim().to_lowercase();
        if needle.is_empty() {
            continue;
        }
        let hay = match r.field.as_str() {
            "subject" => m.subject.to_lowercase(),
            _ => format!("{} {}", m.from.name, m.from.address).to_lowercase(),
        };
        if !hay.contains(&needle) {
            continue;
        }
        match r.then.as_str() {
            "mute" => mute = true,
            s if s.starts_with("stack:") => {
                stack = match &s[6..] {
                    "people" => Some(Stack::People),
                    "plans" => Some(Stack::Plans),
                    "updates" => Some(Stack::Updates),
                    "newsletters" => Some(Stack::Newsletters),
                    "receipts" => Some(Stack::Receipts),
                    _ => stack,
                };
            }
            "archive" | "read" | "star" | "trash" => actions.push(r.then.clone()),
            _ => {}
        }
    }
    (actions, stack, mute)
}

#[cfg(test)]
mod tests {
    use timestack_core::Id;
    use timestack_core::mail::Contact;

    use super::*;

    #[test]
    fn matching_rules_act() {
        let m = Message {
            id: Id::from_string("1"),
            account: Id::from_string("a"),
            folder: "inbox".into(),
            remote: String::new(),
            thread: String::new(),
            message_id: String::new(),
            from: Contact { name: "Shop".into(), address: "deals@shop.example".into() },
            to: vec![],
            cc: vec![],
            subject: "Weekend SALE".into(),
            snippet: String::new(),
            date: 0,
            unread: true,
            starred: false,
            pinned: false,
            muted: false,
            stack: Stack::People,
            snoozed: None,
            tasked: false,
            attachments: vec![],
            unsubscribe: None,
            images: false,
            suggestion: None,
            needs_reply: false,
            in_reply_to: String::new(),
            protection: timestack_core::mail::Protection::Plain,
        };
        let rules = vec![
            Rule { field: "from".into(), contains: "shop.example".into(), then: "stack:newsletters".into() },
            Rule { field: "subject".into(), contains: "sale".into(), then: "read".into() },
            Rule { field: "subject".into(), contains: "invoice".into(), then: "star".into() },
            Rule { field: "from".into(), contains: "".into(), then: "trash".into() },
        ];
        let (actions, stack, mute) = apply(&rules, &m);
        assert_eq!(actions, ["read"], "only matching rules");
        assert_eq!(stack, Some(Stack::Newsletters), "stack changed");
        assert!(!mute, "not muted");
        let off = ["archive", "read", "star", "mute", "trash", "stack:receipts"].map(|then| Rule {
            field: "subject".into(),
            contains: "sale".into(),
            then: format!("off:{then}"),
        });
        assert_eq!(apply(&off, &m), (Vec::new(), None, false), "rules that are off do nothing");
    }
}
