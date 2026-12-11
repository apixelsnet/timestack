//! More AI help, under the same rules as `ai.rs`: short replies to pick from,
//! a reply that offers free times, quick add in plain words, sorting unread
//! email by what it needs, questions about one's email, a plan for today's
//! open tasks, preparing for an event, and the weekly review. Only mail and
//! events of the spaces allowed in Settings › AI are read; every answer is
//! checked before it is shown, and nothing changes without a click.
//!
//! Feature doc: docs/features/31-ai.md

use jiff::civil::Date;
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use tauri::{AppHandle, Manager};
use timestack_core::day::{Span, free_gaps};
use timestack_core::mail::{Contact, Message};
use timestack_core::{Account, DayPart, Habit, Id, Item, ItemKind};
use timestack_store::{MailQuery, Store};

use crate::ai::{allowed, automatic, client, local_time, only_copied, said, settings, spaces_allowed_items, thread_text};
use crate::app::AppState;

/// What a request needs besides its text, to check the answer against.
pub enum Ctx {
    /// Nothing.
    None,
    /// Reply ideas for an email the person is only copied on.
    Copied,
    /// Numbered emails, in the order sent.
    Mail(Vec<Message>),
    /// Numbered unread emails and what TimeStack knows of each, for What needs me,
    /// with the whole thread of each one to read again (index, text), and the
    /// one-time codes, which are marked here and not sent.
    Triage(Vec<Message>, Vec<timestack_ai::Facts>, Vec<(usize, String)>, Vec<Id>),
    /// Numbered tasks, their lengths and today's free time.
    Plan(Vec<Item>, Vec<u16>, Vec<Span>),
    /// The days of the numbered times for a habit, and how many to choose.
    Habit(Vec<Date>, usize),
}

/// What the window asks for a habit: the times it found free.
#[derive(Deserialize)]
struct HabitAsk {
    /// How many to choose.
    need: usize,
    /// Sessions that are planned already.
    #[serde(default)]
    planned: Vec<HabitTime>,
    options: Vec<HabitTime>,
}

/// A day and a time (minutes after midnight), and the minutes taken on that day.
#[derive(Deserialize)]
struct HabitTime {
    date: Date,
    start: u16,
    #[serde(default)]
    load: u32,
}

/// The text to choose a habit's times by, and their days. It has the habit and
/// free times, and nothing of what else is on the calendar but how full days are.
fn habit_text(h: &Habit, note: &str, today: Date) -> Result<(String, Ctx), String> {
    let nothing = || "There are no free times to choose from.".to_owned();
    let ask: HabitAsk = serde_json::from_str(note).map_err(|_| nothing())?;
    let last = today.saturating_add(jiff::Span::new().days(13));
    let sound = |t: &HabitTime| t.date >= today && t.date <= last && u32::from(t.start) + u32::from(h.minutes) <= 1440;
    // The window offers at most 3 times on each of 7 days.
    if ask.options.is_empty() || ask.options.len() > 21 || ask.planned.len() > 100 || !ask.options.iter().all(sound) {
        return Err(nothing());
    }
    let days: Vec<Date> = ask.options.iter().map(|t| t.date).collect();
    let mut distinct = days.clone();
    distinct.sort_unstable();
    distinct.dedup();
    if ask.need == 0 || ask.need > distinct.len() {
        return Err(nothing());
    }
    let part = match h.part {
        DayPart::Morning => "morning",
        DayPart::Afternoon => "afternoon",
        DayPart::Evening => "evening",
        DayPart::Any => "any",
    };
    let list = |days: Vec<String>| if days.is_empty() { "none".to_owned() } else { days.join("; ") };
    let mut done: Vec<Date> =
        h.done.iter().copied().filter(|d| *d <= today && *d >= today.saturating_sub(jiff::Span::new().days(28))).collect();
    done.sort_unstable();
    let planned =
        ask.planned.iter().filter(|t| t.start < 1440).take(14).map(|t| format!("{}, {}", day_name(t.date), hm(t.start)));
    let mut out = format!(
        "Today: {}\nHabit: {}, {} minutes, {} times a week\nTime of day: {part}\nDone in the last four weeks: {}\nPlanned already: {}\n\nChoose {} of these free times:\n",
        day_name(today),
        clip(&h.title.split_whitespace().collect::<Vec<_>>().join(" "), 100),
        h.minutes,
        h.per_week,
        list(done.into_iter().map(day_name).collect()),
        list(planned.collect()),
        ask.need
    );
    for (i, t) in ask.options.iter().enumerate() {
        let full = if t.load < 60 {
            "a free day"
        } else if t.load < 300 {
            "some plans that day"
        } else {
            "a full day"
        };
        out.push_str(&format!("{}. {}, {}–{}, {full}\n", i + 1, day_name(t.date), hm(t.start), hm(t.start + h.minutes)));
    }
    Ok((out, Ctx::Habit(days, ask.need)))
}

/// An email named in an answer.
#[derive(Clone, Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Source {
    id: Id,
    subject: String,
    from: String,
    date: i64,
}

impl From<&Message> for Source {
    fn from(m: &Message) -> Self {
        Self { id: m.id.clone(), subject: m.subject.clone(), from: m.from.label().to_owned(), date: m.date }
    }
}

fn err(e: impl std::fmt::Display) -> String {
    e.to_string()
}

/// Today and the minute now.
fn now() -> (Date, u16) {
    let n = jiff::ZonedDateTime::now();
    (n.date(), u16::try_from(i32::from(n.hour()) * 60 + i32::from(n.minute())).unwrap_or(0))
}

fn hm(m: u16) -> String {
    format!("{:02}:{:02}", m / 60, m % 60)
}

const DAYS: [&str; 7] = ["Monday", "Tuesday", "Wednesday", "Thursday", "Friday", "Saturday", "Sunday"];
const MONTHS: [&str; 12] =
    ["January", "February", "March", "April", "May", "June", "July", "August", "September", "October", "November", "December"];

/// "Thursday, December 3".
fn day_name(d: Date) -> String {
    let wd = usize::try_from(d.weekday().to_monday_zero_offset()).unwrap_or(0);
    let mo = usize::try_from(d.month() - 1).unwrap_or(0);
    format!("{}, {} {}", DAYS[wd % 7], MONTHS[mo % 12], d.day())
}

/// The first `n` characters of a text.
fn clip(text: &str, n: usize) -> String {
    text.chars().take(n).collect()
}

/// The person's name for a mailbox: Settings › Mail › Your name, else one made from the address.
fn person_name(st: &Value, account: &Account) -> String {
    st.get("senderNames")
        .and_then(|n| n.get(account.id.as_str()))
        .and_then(Value::as_str)
        .map(str::trim)
        .filter(|n| !n.is_empty())
        .map_or_else(|| timestack_ai::name_from_address(&account.user), str::to_owned)
}

/// How many emails What needs me reads, newest first.
const TRIAGED: u32 = 30;
/// How much of each email's text What needs me sends in its list.
const SNIPPET: usize = 240;
/// At most this many emails cut short are read again whole, newest first.
const READ_AGAIN: usize = 10;

/// What a request sends, as Show what will be sent shows it: What needs me's
/// list, then each email it reads again whole, which go one request each.
pub fn shown(text: String, ctx: &Ctx) -> String {
    match ctx {
        Ctx::Triage(_, _, again, _) if !again.is_empty() => {
            let whole: Vec<&str> = again.iter().map(|(_, t)| t.as_str()).collect();
            format!(
                "{text}\n\nThen, one request each, the whole of {} cut short above:\n\n{}",
                if again.len() == 1 { "the email".to_owned() } else { format!("the {} emails", again.len()) },
                whole.join("\n---\n\n")
            )
        }
        _ => text,
    }
}

/// For What needs me: the facts the model's answer is checked against
/// (`timestack_ai::settle`). None of them is sent.
fn triage_facts(s: &Store, st: &Value, accounts: &[Account], m: &Message) -> Result<timestack_ai::Facts, String> {
    use timestack_ai::Addressed;
    let account = accounts.iter().find(|a| a.id == m.account);
    let mine = |c: &&Contact| account.is_some_and(|a| a.sends_from(&c.address));
    let addressed = if m.to.iter().any(|c| mine(&c)) {
        Addressed::To
    } else if m.cc.iter().any(|c| mine(&c)) {
        Addressed::Copy
    } else {
        Addressed::Other
    };
    let automatic = automatic(m);
    let name = account.map(|a| person_name(st, a)).unwrap_or_default();
    // Copied or not addressed: does the email ask for the person by name?
    let named = addressed != Addressed::To
        && (timestack_ai::names_person(&m.subject, &name)
            || s.message_body(&m.id)
                .map_err(err)?
                .is_some_and(|(_, text)| timestack_ai::names_person(&clip(&text, 3000), &name)));
    let relay = automatic && timestack_ai::relays_a_person(&m.subject);
    Ok(timestack_ai::Facts { addressed, automatic, named, relay })
}

/// The space an item counts toward: its own, or its calendar's.
fn space_of(it: &Item, cals: &[timestack_core::Calendar]) -> Option<String> {
    it.space
        .clone()
        .or_else(|| cals.iter().find(|c| c.id == it.calendar).and_then(|c| c.space.clone()))
        .map(|s| s.as_str().to_owned())
}

/// The mailboxes AI may read.
fn mail_accounts(s: &Store, st: &Value) -> Result<Vec<String>, String> {
    let ids: Vec<String> = s
        .accounts()
        .map_err(err)?
        .into_iter()
        .filter(|a| a.mail && allowed(st, a.space.as_ref().map(|x| x.as_str())))
        .map(|a| a.id.as_str().to_owned())
        .collect();
    if ids.is_empty() { Err("AI may not read any mailbox. Tick their spaces in Settings › AI.".to_owned()) } else { Ok(ids) }
}

/// Words worth searching for in a question or a title.
fn terms(text: &str) -> Vec<String> {
    const SKIP: [&str; 48] = [
        "the", "and", "for", "with", "what", "when", "where", "who", "whom", "which", "did", "does", "was", "were", "has",
        "have", "had", "about", "from", "that", "this", "there", "their", "they", "them", "you", "your", "our", "are", "any",
        "can", "could", "would", "should", "will", "into", "how", "why", "send", "sent", "email", "emails", "mail", "said",
        "tell", "last", "meeting", "call",
    ];
    let mut out: Vec<String> = Vec::new();
    for w in text.split(|c: char| !(c.is_alphanumeric() || c == '@' || c == '.')) {
        let w = w.trim_matches('.').to_lowercase();
        if w.chars().count() >= 3 && !SKIP.contains(&w.as_str()) && !out.contains(&w) {
            out.push(w);
        }
    }
    out.truncate(8);
    out
}

/// Email that matches the most of `words`, newest first among equals, not in Trash or Spam.
fn find_mail(s: &Store, accounts: &[String], words: &[String], limit: usize) -> Result<Vec<Message>, String> {
    let mut hits: Vec<(Message, usize)> = Vec::new();
    for w in words {
        let q = MailQuery { accounts: accounts.to_vec(), query: w.clone(), limit: 25, ..MailQuery::default() };
        for m in s.messages(&q).map_err(err)? {
            if m.folder == "trash" || m.folder == "spam" {
                continue;
            }
            match hits.iter_mut().find(|(h, _)| h.id == m.id) {
                Some((_, n)) => *n += 1,
                None => hits.push((m, 1)),
            }
        }
    }
    hits.sort_by(|(a, x), (b, y)| y.cmp(x).then(b.date.cmp(&a.date)));
    Ok(hits.into_iter().take(limit).map(|(m, _)| m).collect())
}

/// Numbered emails with their text, as sent.
fn numbered(s: &Store, mail: &[Message], each: usize) -> Result<String, String> {
    let mut out = String::new();
    for (i, m) in mail.iter().enumerate() {
        let body = s.message_body(&m.id).map_err(err)?.map(|(_, text)| text).filter(|t| !t.trim().is_empty());
        let when = local_time(m.date);
        out.push_str(&format!(
            "[{}] From: {} <{}>\nDate: {when}\nSubject: {}\n{}\n\n",
            i + 1,
            m.from.label(),
            m.from.address,
            m.subject,
            clip(body.as_deref().unwrap_or(&m.snippet).trim(), each)
        ));
    }
    Ok(out)
}

/// Free slots of up to an hour, 9:00 to 17:00 on weekdays, over the next week.
fn free_times(s: &Store) -> Result<Vec<(Date, Span)>, String> {
    let (today, minute) = now();
    let to = today.saturating_add(jiff::Span::new().days(8));
    let items = s.items_between(today, to).map_err(err)?;
    let mut out = Vec::new();
    let mut d = today;
    while d < to && out.len() < 10 {
        if d.weekday().to_monday_zero_offset() < 5 {
            let busy: Vec<Span> = items
                .iter()
                .filter(|it| it.date == d)
                .filter_map(|it| {
                    it.start
                        .map(|a| Span { from: a.saturating_sub(it.travel_minutes()), to: it.end.unwrap_or(a.saturating_add(30)) })
                })
                .collect();
            let from = if d == today { (minute.div_ceil(30) * 30).max(9 * 60) } else { 9 * 60 };
            // Slots of an hour (shorter at the end of a stretch), two hours apart, at most
            // three a day, so the model offers real times and several days.
            let mut today_slots = 0;
            for g in free_gaps(&busy, from, 17 * 60, 30) {
                let mut s = g.from;
                while s.saturating_add(30) <= g.to && today_slots < 3 {
                    out.push((d, Span { from: s, to: s.saturating_add(60).min(g.to) }));
                    today_slots += 1;
                    s = s.saturating_add(120);
                }
            }
        }
        d = d.saturating_add(jiff::Span::new().days(1));
    }
    out.truncate(10);
    Ok(out)
}

/// The text a request of `kind` sends, and what its answer is checked against.
///
/// Kinds: `quick` and `slots` (on email `id`), `quickadd` (the words in
/// `note`), `triage`, `askmail` (the question in `note`), `plan`, `habit` (on
/// habit `id`, its free times as JSON in `note`), `prep` (on event `id`) and
/// `review` (the week starting on the day in `note`, or this one).
pub fn gather(s: &Store, st: &Value, kind: &str, id: Option<&Id>, note: &str) -> Result<(String, Ctx), String> {
    let (today, minute) = now();
    match kind {
        "quick" => {
            let id = id.ok_or("Pick an email first.")?;
            // No one reads a reply to a notification, newsletter or receipt.
            if s.message(id).map_err(err)?.is_some_and(|m| automatic(&m)) {
                return Err("This is an automatic message, so there are no reply ideas.".to_owned());
            }
            let text = thread_text(s, id, st)?;
            Ok((text, if only_copied(s, id)? { Ctx::Copied } else { Ctx::None }))
        }
        "slots" => {
            let thread = thread_text(s, id.ok_or("Pick an email first.")?, st)?;
            let free = free_times(s)?;
            if free.is_empty() {
                return Err("You have no free time on weekdays from 9:00 to 17:00 in the next week.".to_owned());
            }
            let list: Vec<String> =
                free.iter().map(|(d, g)| format!("- {}, {}–{}", day_name(*d), hm(g.from), hm(g.to))).collect();
            Ok((format!("{thread}\nThe person's free times:\n{}\n", list.join("\n")), Ctx::None))
        }
        "quickadd" => {
            if note.trim().is_empty() {
                return Err("Type what and when first.".to_owned());
            }
            Ok((format!("Today is {} ({today}).\n\n{}", day_name(today), clip(note.trim(), 500)), Ctx::None))
        }
        "triage" => {
            let accounts = mail_accounts(s, st)?;
            let q = MailQuery { folder: "inbox".into(), accounts, unread: true, limit: 2 * TRIAGED, ..MailQuery::default() };
            let (codes, mut mail): (Vec<Message>, Vec<Message>) =
                s.messages(&q).map_err(err)?.into_iter().partition(|m| crate::needs::is_code(s, m));
            mail.truncate(TRIAGED as usize);
            if mail.is_empty() {
                let only = "Your unread email has only one-time codes. They are not sent to AI.";
                return Err(if codes.is_empty() { "No unread email in your inbox." } else { only }.to_owned());
            }
            // The model gets only the sender, subject and start of the text: measured
            // with a small local model, more lines (who it was sent to, automatic or
            // not) made its marks worse. What it cannot see is checked after it
            // answers, from facts that stay on this PC (`triage_facts`).
            let all = s.accounts().map_err(err)?;
            let mut out = String::new();
            let mut facts = Vec::with_capacity(mail.len());
            let mut again = Vec::new();
            for (i, m) in mail.iter().enumerate() {
                // An email from a person whose text is longer than the start sent here is read
                // again whole: a question at its end, or "no need to reply", changes the mark.
                // Measured: 72/90 marks right without, 90/90 with (docs/features/31-ai.md).
                if again.len() < READ_AGAIN
                    && !automatic(m)
                    && s.message_body(&m.id).map_err(err)?.is_some_and(|(_, text)| text.trim().chars().count() > SNIPPET)
                    && let Ok(whole) = thread_text(s, &m.id, st)
                {
                    again.push((i, whole));
                }
                out.push_str(&format!(
                    "{}. From: {} <{}>\nSubject: {}\nText: {}\n\n",
                    i + 1,
                    m.from.label(),
                    m.from.address,
                    m.subject,
                    clip(m.snippet.trim(), SNIPPET)
                ));
                facts.push(triage_facts(s, st, &all, m)?);
            }
            Ok((out, Ctx::Triage(mail, facts, again, codes.into_iter().map(|m| m.id).collect())))
        }
        "askmail" => {
            let question = note.trim();
            if question.is_empty() {
                return Err("Type a question first.".to_owned());
            }
            let accounts = mail_accounts(s, st)?;
            let mail = find_mail(s, &accounts, &terms(question), 6)?;
            let text = format!("Question: {question}\n\nEmails:\n{}", numbered(s, &mail, 1_500)?);
            Ok((text, Ctx::Mail(mail)))
        }
        "plan" => {
            let cals = s.calendars().map_err(err)?;
            let ev_len = st.get("evLen").and_then(Value::as_u64).and_then(|v| u16::try_from(v).ok()).unwrap_or(30);
            let tasks: Vec<Item> = s
                .open_tasks()
                .map_err(err)?
                .into_iter()
                .filter(|t| t.date <= today && t.start.is_none() && allowed(st, space_of(t, &cals).as_deref()))
                .take(12)
                .collect();
            if tasks.is_empty() {
                return Err("No open tasks without a time for today.".to_owned());
            }
            let busy: Vec<Span> = s
                .items_between(today, today)
                .map_err(err)?
                .iter()
                .filter(|it| it.date == today && !(it.kind == ItemKind::Task && it.done))
                .filter_map(|it| {
                    it.start
                        .map(|a| Span { from: a.saturating_sub(it.travel_minutes()), to: it.end.unwrap_or(a.saturating_add(30)) })
                })
                .collect();
            let free = free_gaps(&busy, (minute.div_ceil(15) * 15).max(8 * 60), 22 * 60, 15);
            if free.is_empty() {
                return Err("No free time is left today.".to_owned());
            }
            let lengths: Vec<u16> = tasks.iter().map(|t| t.estimate.unwrap_or(ev_len).clamp(5, 480)).collect();
            let mut out = format!(
                "Now: {}\nFree today: {}\n\nTasks:\n",
                hm(minute),
                free.iter().map(|g| format!("{}–{}", hm(g.from), hm(g.to))).collect::<Vec<_>>().join(", ")
            );
            for (i, (t, len)) in tasks.iter().zip(&lengths).enumerate() {
                let due = if t.date < today { format!("was due {} (overdue)", t.date) } else { "due today".to_owned() };
                out.push_str(&format!("{}. {}, {len} minutes, {due}\n", i + 1, t.title));
            }
            Ok((out, Ctx::Plan(tasks, lengths, free)))
        }
        "habit" => {
            let id = id.ok_or("Pick a habit first.")?;
            let habit = s.habits().map_err(err)?.into_iter().find(|h| h.id == *id).ok_or("The habit is gone.")?;
            if !allowed(st, Some(habit.space.as_str())) {
                return Err("AI is off for the space of this habit (Settings › AI).".to_owned());
            }
            habit_text(&habit, note, today)
        }
        "prep" => {
            let id = id.ok_or("Pick an event first.")?;
            let it = match s.item(id).map_err(err)? {
                Some(it) => it,
                // One time of a repeating event, `<series>@<day>`: the series on that day.
                None => {
                    let (series, day) = id.as_str().split_once('@').ok_or("That event is gone.")?;
                    let mut it = s.item(&Id::from_string(series)).map_err(err)?.ok_or("That event is gone.")?;
                    if let Ok(day) = day.parse::<Date>() {
                        it.date = day;
                    }
                    it
                }
            };
            let cals = s.calendars().map_err(err)?;
            if !allowed(st, space_of(&it, &cals).as_deref()) {
                return Err("AI is turned off for this event's space in Settings › AI.".to_owned());
            }
            let words = terms(&it.title);
            let mail = match mail_accounts(s, st) {
                Ok(accounts) if !words.is_empty() => find_mail(s, &accounts, &words, 5)?,
                _ => Vec::new(),
            };
            let when = match (it.start, it.end) {
                (Some(a), Some(b)) => format!("{}, {}–{}", day_name(it.date), hm(a), hm(b)),
                (Some(a), None) => format!("{}, {}", day_name(it.date), hm(a)),
                _ => format!("{}, all day", day_name(it.date)),
            };
            let mut out = format!("Event: {}\nWhen: {when}\n", it.title);
            if !it.location.is_empty() {
                out.push_str(&format!("Where: {}\n", it.location));
            }
            if !it.notes.trim().is_empty() {
                out.push_str(&format!("Notes: {}\n", clip(it.notes.trim(), 1_500)));
            }
            out.push_str("\nEmails:\n");
            out.push_str(&if mail.is_empty() { "None found.\n".to_owned() } else { numbered(s, &mail, 1_200)? });
            Ok((out, Ctx::Mail(mail)))
        }
        "review" => review(s, st, note, today),
        _ => Err("Nothing to show.".to_owned()),
    }
}

/// The figures of a week for the review: time in events by space, tasks done, focus, tasks that slipped.
fn review(s: &Store, st: &Value, note: &str, today: Date) -> Result<(String, Ctx), String> {
    let from: Date = note
        .trim()
        .parse()
        .unwrap_or_else(|_| today.saturating_sub(jiff::Span::new().days(i64::from(today.weekday().to_monday_zero_offset()))));
    let to = from.saturating_add(jiff::Span::new().days(6));
    let cals = s.calendars().map_err(err)?;
    let names: Vec<(String, String)> =
        s.spaces().map_err(err)?.into_iter().map(|sp| (sp.id.as_str().to_owned(), sp.name)).collect();
    let name = |id: Option<&str>| {
        id.and_then(|id| names.iter().find(|(i, _)| i == id)).map_or_else(|| "No space".to_owned(), |(_, n)| n.clone())
    };
    let space_ok = |sp: Option<&timestack_core::SpaceId>, cal: Option<&timestack_core::CalendarId>| {
        let sp = sp.cloned().or_else(|| cal.and_then(|c| cals.iter().find(|x| x.id == *c)).and_then(|x| x.space.clone()));
        allowed(st, sp.as_ref().map(|x| x.as_str()))
    };
    let mut per: Vec<(String, u32, u32)> = Vec::new();
    for it in spaces_allowed_items(s, st, from, to)?.iter().filter(|i| i.kind != ItemKind::Task) {
        let (Some(a), Some(b)) = (it.start, it.end) else { continue };
        let n = name(space_of(it, &cals).as_deref());
        let mins = u32::from(b.saturating_sub(a));
        match per.iter_mut().find(|(x, _, _)| *x == n) {
            Some((_, m, c)) => {
                *m += mins;
                *c += 1;
            }
            None => per.push((n, mins, 1)),
        }
    }
    let done = s
        .done_tasks()
        .map_err(err)?
        .iter()
        .filter(|d| d.date >= from && d.date <= to && space_ok(d.space.as_ref(), Some(&d.calendar)))
        .count();
    let focus: u32 = s
        .focus_sessions()
        .map_err(err)?
        .iter()
        .filter(|f| f.date >= from && f.date <= to && space_ok(f.space.as_ref(), None))
        .map(|f| u32::from(f.minutes))
        .sum();
    let slipped: Vec<Item> = s
        .open_tasks()
        .map_err(err)?
        .into_iter()
        .filter(|t| t.date >= from && t.date <= to && t.date < today && space_ok(t.space.as_ref(), Some(&t.calendar)))
        .collect();
    let mut out = format!("Week of {from} to {to}; today is {today}.\n\nTime in events by space:\n");
    if per.is_empty() {
        out.push_str("- none\n");
    }
    for (n, m, c) in &per {
        out.push_str(&format!("- {n}: {} h {} min in {c} events\n", m / 60, m % 60));
    }
    out.push_str(&format!("\nTasks done: {done}\nFocus time: {} h {} min\n", focus / 60, focus % 60));
    out.push_str(&format!("Tasks due this week and not done: {}\n", slipped.len()));
    for t in slipped.iter().take(8) {
        out.push_str(&format!("- {} (due {})\n", t.title, t.date));
    }
    Ok((out, Ctx::None))
}

/// Runs a request of `kind` (see [`gather`]) and returns its checked answer.
pub async fn run(app: &AppHandle, kind: &str, id: Option<&Id>, note: &str) -> Result<Value, String> {
    let st = settings(app);
    let (text, ctx) = {
        let state = app.state::<AppState>();
        let s = state.store.lock().map_err(|_| "The database is not available.".to_owned())?;
        gather(&s, &st, kind, id, note)?
    };
    let (today, _) = now();
    if kind == "askmail" && matches!(&ctx, Ctx::Mail(m) if m.is_empty()) {
        return Ok(json!({ "answer": "No email on this PC matches that question.", "sources": [] }));
    }
    let ai = client(app)?;
    match (kind, ctx) {
        // Only copied: notes from someone copied, checked here for promises to act.
        ("quick", Ctx::Copied) => {
            let answer = ai.complete(timestack_ai::QUICK_COPIED, &text, 300).await.map_err(said)?;
            let replies = timestack_ai::copied_replies(timestack_ai::quick_replies(&answer));
            if replies.is_empty() {
                return Err("The model gave no replies to pick from. Try again.".to_owned());
            }
            Ok(json!({ "replies": replies, "meeting": false }))
        }
        ("quick", _) => {
            let answer = ai.complete(timestack_ai::QUICK, &text, 300).await.map_err(said)?;
            let replies = timestack_ai::quick_replies(&answer);
            if replies.is_empty() {
                return Err("The model gave no replies to pick from. Try again.".to_owned());
            }
            Ok(json!({ "replies": replies, "meeting": timestack_ai::asks_to_meet(&answer) }))
        }
        ("slots", _) => Ok(Value::String(ai.complete(timestack_ai::SLOTS, &text, 1_000).await.map_err(said)?)),
        ("quickadd", _) => {
            let answer = ai.complete(timestack_ai::QUICK_ADD, &text, 400).await.map_err(said)?;
            let event =
                timestack_ai::quick_event(&answer, today).ok_or("The model could not read a day from that. Try other words.")?;
            serde_json::to_value(event).map_err(err)
        }
        ("triage", Ctx::Triage(mail, facts, again, codes)) => {
            let answer = ai.complete(timestack_ai::TRIAGE, &text, 2_000).await.map_err(said)?;
            let mut marks: Vec<_> = timestack_ai::triage(&answer, mail.len());
            if marks.is_empty() {
                return Err("The model's answer could not be read. Try again.".to_owned());
            }
            // A second look at each email cut short; when it fails, the first mark stays.
            for (i, whole) in &again {
                let Ok(answer) = ai.complete(timestack_ai::NEED, whole, 300).await else { continue };
                let Some((need, why)) = timestack_ai::one_need(&answer) else { continue };
                match marks.iter_mut().find(|(j, _, _)| j == i) {
                    Some(mark) => *mark = (*i, need, why),
                    None => marks.push((*i, need, why)),
                }
            }
            let mut marks: Vec<_> = marks
                .into_iter()
                .map(|(i, need, why)| {
                    let (need, why) = timestack_ai::settle(need, why, facts[i]);
                    (i, need, why)
                })
                .collect();
            marks.sort_by_key(|(i, need, _)| (*need, *i));
            let codes = codes.iter().map(|id| json!({ "id": id, "need": timestack_ai::Need::Skip, "why": "One-time code" }));
            let marks = marks.into_iter().map(|(i, need, why)| json!({ "id": mail[i].id, "need": need, "why": why }));
            Ok(json!(marks.chain(codes).collect::<Vec<_>>()))
        }
        ("askmail" | "prep", Ctx::Mail(mail)) => {
            let system = if kind == "prep" { timestack_ai::PREP } else { timestack_ai::ASK_MAIL };
            let answer = ai.complete(system, &text, 800).await.map_err(said)?;
            let sources: Vec<Source> =
                timestack_ai::cited(&answer, mail.len()).into_iter().map(|i| Source::from(&mail[i])).collect();
            Ok(json!({ "answer": timestack_ai::without_marks(&answer), "sources": sources }))
        }
        ("plan", Ctx::Plan(tasks, lengths, free)) => {
            let answer = ai.complete(timestack_ai::PLAN, &text, 600).await.map_err(said)?;
            let plan = timestack_ai::day_plan(&answer, &lengths, &free);
            if plan.is_empty() {
                return Err("The model found no task that fits today's free time.".to_owned());
            }
            Ok(json!(
                plan.into_iter()
                    .map(|(i, start, end)| json!({ "id": tasks[i].id, "title": tasks[i].title, "start": start, "end": end }))
                    .collect::<Vec<_>>()
            ))
        }
        ("habit", Ctx::Habit(days, need)) => {
            let answer = ai.complete(timestack_ai::HABIT, &text, 300).await.map_err(said)?;
            let (pick, why) = timestack_ai::habit_times(&answer, &days, need).ok_or("The answer did not fit the free times.")?;
            Ok(json!({ "pick": pick, "why": why }))
        }
        ("review", _) => Ok(Value::String(ai.complete(timestack_ai::REVIEW, &text, 800).await.map_err(said)?)),
        _ => Err("Nothing to do.".to_owned()),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_habit_is_planned_from_its_free_times_alone() {
        let today = jiff::civil::date(2026, 11, 30);
        let mut s = Store::open_in_memory().unwrap();
        let habit = Habit {
            id: Id::from_string("h"),
            title: "Tread\nmill".into(),
            space: timestack_core::SpaceId::new("life"),
            per_week: 3,
            minutes: 30,
            part: DayPart::Evening,
            done: vec![jiff::civil::date(2026, 11, 30), jiff::civil::date(2026, 9, 1)],
        };
        let note = r#"{"need":2,"planned":[{"date":"2026-12-01","start":480}],"options":[{"date":"2026-12-02","start":1110,"load":0},{"date":"2026-12-02","start":1230,"load":0},{"date":"2026-12-04","start":1110,"load":400}]}"#;
        let (text, ctx) = habit_text(&habit, note, today).unwrap();
        for part in [
            "Habit: Tread mill, 30 minutes, 3 times a week\nTime of day: evening",
            "Done in the last four weeks: Monday, November 30\n",
            "Planned already: Tuesday, December 1, 08:00\n",
            "Choose 2 of these free times:\n1. Wednesday, December 2, 18:30–19:00, a free day\n",
            "3. Friday, December 4, 18:30–19:00, a full day\n",
        ] {
            assert!(text.contains(part), "{part} in {text}");
        }
        assert!(matches!(ctx, Ctx::Habit(days, 2) if days.len() == 3), "to check the answer against");
        for (from, to, what) in [
            (r#""need":2"#, r#""need":3"#, "more than there are days"),
            (r#""need":2"#, r#""need":0"#, "nothing to choose"),
            ("2026-12-04", "2026-11-29", "in the past"),
            ("2026-12-04", "2026-12-20", "too far ahead"),
            (r#""start":1230"#, r#""start":1425"#, "past midnight"),
            ("options", "other", "no times"),
        ] {
            assert!(habit_text(&habit, &note.replace(from, to), today).is_err(), "{what}");
        }
        assert!(habit_text(&habit, "", today).is_err(), "no request");

        let id = habit.id.clone();
        let off = json!({ "aiSpaces": { "life": false } });
        assert!(gather(&s, &off, "habit", Some(&id), note).is_err_and(|e| e.contains("gone")), "no such habit");
        s.put_habit(&habit).unwrap();
        assert!(gather(&s, &off, "habit", Some(&id), note).is_err_and(|e| e.contains("AI is off")), "its space is off");
    }

    #[test]
    fn search_words_and_names() {
        assert_eq!(
            terms("When did Sam send the contract for Lisbon?"),
            vec!["sam", "contract", "lisbon"],
            "question words left out"
        );
        assert_eq!(terms("Design review with ana@example.com"), vec!["design", "review", "ana@example.com"], "addresses kept");
        assert_eq!(day_name(jiff::civil::date(2026, 12, 3)), "Thursday, December 3", "day names");
        assert_eq!(clip("Café au lait", 4), "Café", "characters, not bytes");
    }

    #[test]
    fn what_needs_me_knows_who_an_email_was_sent_to() {
        use timestack_ai::{Addressed, Facts, Need, settle};
        use timestack_core::mail::Stack;
        let mut s = Store::open_in_memory().unwrap();
        let account = Account {
            id: Id::from_string("work"),
            kind: timestack_core::AccountKind::Imap,
            name: "Work".into(),
            url: String::new(),
            user: "ana.silva@example.net".into(),
            space: None,
            synced: 0,
            error: None,
            mail: true,
            smtp: String::new(),
            login: String::new(),
            aliases: Vec::new(),
            manual: false,
        };
        s.put_account(&account).unwrap();
        let who = |name: &str, address: &str| Contact { name: name.into(), address: address.into() };
        let (me, boss, peer) =
            (who("", "ana.silva@example.net"), who("John Reyes", "john@example.net"), who("Kim", "kim@example.net"));
        let msg = |id: &str, to: Vec<Contact>, cc: Vec<Contact>, stack: Stack, subject: &str| Message {
            id: Id::from_string(id),
            account: Id::from_string("work"),
            folder: "inbox".into(),
            remote: format!("inbox\n{id}"),
            thread: id.into(),
            message_id: format!("{id}@example.net"),
            from: peer.clone(),
            to,
            cc,
            subject: subject.into(),
            snippet: String::new(),
            date: 1_000,
            unread: true,
            starred: false,
            pinned: false,
            muted: false,
            stack,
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
        let cases = [
            (msg("1", vec![me.clone()], vec![], Stack::People, "Lunch?"), "Free on Friday?"),
            (
                msg("2", vec![boss.clone()], vec![me.clone()], Stack::People, "Leave request"),
                "Hello Sir John, I would like to take leave.",
            ),
            (msg("3", vec![boss.clone()], vec![me.clone()], Stack::People, "Handover"), "John, Ana: could you check the list?"),
            (msg("4", vec![boss.clone()], vec![me.clone()], Stack::Updates, "Your meeting recap"), "Attendees: John, Ana."),
            (msg("5", vec![boss], vec![], Stack::People, "Team news"), "Hi all."),
        ];
        let st = json!({});
        let mut got = Vec::new();
        for (m, text) in &cases {
            s.put_message(m, "", text, None).unwrap();
            got.push(triage_facts(&s, &st, std::slice::from_ref(&account), m).unwrap());
        }
        let fact = |addressed, automatic, named| Facts { addressed, automatic, named, relay: false };
        assert_eq!(got[0], fact(Addressed::To, false, false), "written to the person");
        assert_eq!(got[1], fact(Addressed::Copy, false, false), "copied");
        assert_eq!(got[2], fact(Addressed::Copy, false, true), "copied and asked by name");
        assert_eq!(got[3], fact(Addressed::Copy, true, true), "a recap");
        assert_eq!(got[4].addressed, Addressed::Other, "a list or Bcc");
        let reply = |i: usize| settle(Need::Reply, "Asks something".into(), got[i]).0;
        assert_eq!(
            [reply(0), reply(1), reply(2), reply(3), reply(4)],
            [Need::Reply, Need::Read, Need::Reply, Need::Read, Need::Read]
        );
    }
}
