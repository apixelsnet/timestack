//! AI in the window, under TimeStack's AI rules: off until AI is on and a
//! key (or a local server) is set; keys in Credential Manager
//! (`TimeStack/ai-<provider>`); only mail and events from the spaces allowed
//! in Settings › AI; what is sent can be shown first; answers are only
//! suggestions (a summary, a draft in the composer, dates to add).
//!
//! Feature doc: docs/features/31-ai.md

use serde_json::Value;
use tauri::{AppHandle, Manager};
use timestack_ai::{Ai, Found, Provider};
use timestack_core::mail::{Contact, Message, Stack, split_quote};
use timestack_core::{Id, Item};
use timestack_store::Store;

use crate::app::AppState;
use crate::sync::with_store;

/// The secret name of a provider's key.
pub fn key_name(provider: &str) -> String {
    format!("TimeStack/ai-{provider}")
}

const LOCAL: [&str; 2] = ["ollama", "lmstudio"];

pub(crate) fn settings(app: &AppHandle) -> Value {
    with_store(app, |s| s.settings()).unwrap_or_default()
}

/// The provider set in Settings › AI, with its key.
pub fn provider_from(settings: &Value, key: impl Fn(&str) -> Option<String>) -> Result<Provider, String> {
    if settings.get("aiOn").and_then(Value::as_bool) != Some(true) {
        return Err("Turn on AI features in Settings › AI first.".to_owned());
    }
    let id = settings.get("aiProvider").and_then(Value::as_str).unwrap_or("anthropic");
    let pick = |k: &str| settings.get(k).and_then(|m| m.get(id)).and_then(Value::as_str).unwrap_or_default().to_owned();
    let secret = key(id);
    if secret.is_none() && !LOCAL.contains(&id) && id != "custom" {
        return Err("Add an API key in Settings › AI first.".to_owned());
    }
    // Only a model server of the person's own has an address to set: an online provider always uses
    // its own, so a changed setting or an imported settings file can never send its key elsewhere.
    let url = if matches!(id, "ollama" | "lmstudio" | "custom") { pick("aiUrl") } else { String::new() };
    let p = Provider::for_id(id, &url, &pick("aiModel"), secret);
    transport_allowed(&p)?;
    Ok(p)
}

/// Where requests may go: anywhere over https; plain http only to this PC or, without a key,
/// a model server on the home network. A key never travels unencrypted beyond this PC.
fn transport_allowed(p: &Provider) -> Result<(), String> {
    let url = url::Url::parse(&p.base).map_err(|_| "The AI server address is not a web address.".to_owned())?;
    let host = url.host_str().unwrap_or_default();
    if !url.username().is_empty() || url.password().is_some() || host.is_empty() {
        return Err("The AI server address must be only a server, without a user name or password in it.".to_owned());
    }
    match url.scheme() {
        "https" => Ok(()),
        "http" if timestack_core::net::is_loopback(host) => Ok(()),
        "http" if p.key.is_none() && timestack_core::net::is_private(host) => Ok(()),
        "http" if p.key.is_some() => {
            Err("An API key is sent only over an encrypted connection (https), or to this PC.".to_owned())
        }
        "http" => Err("A model server on plain http must be on this PC or your home network; elsewhere use https.".to_owned()),
        _ => Err("The AI server address must start with https:// (or http:// for this PC).".to_owned()),
    }
}

pub(crate) fn client(app: &AppHandle) -> Result<Ai, String> {
    let state = app.state::<AppState>();
    let p = provider_from(&settings(app), |id| state.secrets.get(&key_name(id)).ok().flatten())?;
    Ok(Ai::with_http(p, crate::net::ai(app)))
}

/// Whether AI may see a space (Settings › AI › Spaces).
pub fn allowed(settings: &Value, space: Option<&str>) -> bool {
    space.is_none_or(|s| settings.get("aiSpaces").and_then(|m| m.get(s)).and_then(Value::as_bool) != Some(false))
}

pub(crate) fn said(e: timestack_ai::AiError) -> String {
    match e {
        timestack_ai::AiError::Auth => "The AI provider did not accept the key. Check it in Settings › AI.".to_owned(),
        timestack_ai::AiError::Refused => "The model declined this request.".to_owned(),
        e => format!("The AI request did not succeed: {e}."),
    }
}

/// Check connection; returns the model's name.
pub async fn check(app: &AppHandle) -> Result<String, String> {
    client(app)?.check().await.map_err(said)
}

/// The text of an email's thread that would be sent: the earlier emails for
/// context, oldest first, then the email to answer on its own between
/// markers, so a model never takes the person's own emails for ones to
/// answer. The email to answer is the latest one someone else wrote. The
/// person is the mailbox the email is in, whatever other accounts are added:
/// an email from another of their own addresses counts as someone else's.
pub fn thread_text(s: &Store, id: &Id, settings: &Value) -> Result<String, String> {
    let m = s.message(id).map_err(|e| e.to_string())?.ok_or_else(|| "That email is gone.".to_owned())?;
    let accounts = s.accounts().map_err(|e| e.to_string())?;
    let account = accounts.iter().find(|a| a.id == m.account);
    if !allowed(settings, account.and_then(|a| a.space.as_ref()).map(|s| s.as_str())) {
        return Err("AI is turned off for this email's space in Settings › AI.".to_owned());
    }
    let mine = |address: &str| account.is_some_and(|a| a.sends_from(address));
    let thread = s.thread(&m.thread).map_err(|e| e.to_string())?;
    if thread.is_empty() {
        return Ok(format!("Subject: {}\n\n{}", m.subject, m.snippet));
    }
    let target = thread.iter().rposition(|t| !mine(&t.from.address)).unwrap_or(thread.len() - 1);
    let text = |t: &Message| -> Result<String, String> {
        Ok(s.message_body(&t.id).map_err(|e| e.to_string())?.map(|(_, text)| text).unwrap_or_default())
    };
    let when = |t: &Message| local_time(t.date);
    let names = |t: &Message| t.to.iter().map(Contact::label).collect::<Vec<_>>().join(", ");
    let head = |t: &Message| {
        if mine(&t.from.address) {
            format!("[Written by the person, to {}, {}]", names(t), when(t))
        } else {
            format!("[From {} <{}>, {}, {}]", t.from.label(), t.from.address, sent_to(t, &mine), when(t))
        }
    };
    // Each email's own words; the email the first one quotes is kept as
    // context, since the later ones only repeat what is above them.
    let mut earlier = Vec::new();
    for (i, t) in thread[..target].iter().enumerate() {
        let body = text(t)?;
        let (own, quoted) = split_quote(body.trim());
        let quoted = if i == 0 && !quoted.is_empty() {
            format!("\n\n[It quotes an earlier email, for context only:]\n{}", first_chars(quoted, 2_000))
        } else {
            String::new()
        };
        earlier.push(format!("{}\nSubject: {}\n\n{}{quoted}\n\n---\n\n", head(t), t.subject, first_chars(own, 3_000)));
    }
    // At most about 8,000 characters of earlier emails, the newest kept.
    while earlier.len() > 1 && earlier.iter().map(|e| e.chars().count()).sum::<usize>() > 8_000 {
        earlier.remove(0);
    }
    // The person's own address is not sent: "the person" is enough.
    let mut out = String::new();
    if !earlier.is_empty() {
        out.push_str("Earlier emails, oldest first, for context only:\n\n");
        out.push_str(&earlier.concat());
    }
    let t = &thread[target];
    let body = text(t)?;
    let (own, quoted) = split_quote(body.trim());
    let from = if mine(&t.from.address) {
        format!("From: the person, to {}, {}", names(t), when(t))
    } else {
        format!("From: {} <{}>, {}, {}", t.from.label(), t.from.address, sent_to(t, &mine), when(t))
    };
    if !mine(&t.from.address)
        && let Some(note) = copied_note(t, &mine)
    {
        out.push_str(&note);
    }
    out.push_str(&format!(
        "=== The email to answer ===\n{from}\nSubject: {}\n\n{}\n=== End ===\n",
        t.subject,
        first_chars(own, 4_000)
    ));
    if target == 0 && !quoted.is_empty() {
        out.push_str(&format!(
            "\nThe email to answer quotes an earlier email, for context only:\n{}\n",
            first_chars(quoted, 2_000)
        ));
    }
    let later = &thread[target + 1..];
    if !later.is_empty() {
        out.push_str("\nThe person's later emails, for context only:\n\n");
        for t in later {
            let body = text(t)?;
            out.push_str(&format!("{}\n\n{}\n\n", head(t), first_chars(split_quote(body.trim()).0, 1_000)));
        }
    }
    Ok(out)
}

/// Whether the person is only copied (Cc) on the email a reply answers: the latest one
/// someone else wrote in its thread, as [`thread_text`] picks it.
pub fn only_copied(s: &Store, id: &Id) -> Result<bool, String> {
    let m = s.message(id).map_err(|e| e.to_string())?.ok_or_else(|| "That email is gone.".to_owned())?;
    let accounts = s.accounts().map_err(|e| e.to_string())?;
    let account = accounts.iter().find(|a| a.id == m.account);
    let mine = |address: &str| account.is_some_and(|a| a.sends_from(address));
    let thread = s.thread(&m.thread).map_err(|e| e.to_string())?;
    let t = thread.iter().rev().find(|t| !mine(&t.from.address)).unwrap_or(&m);
    Ok(!mine(&t.from.address) && !t.to.iter().any(|c| mine(&c.address)) && t.cc.iter().any(|c| mine(&c.address)))
}

/// When an email was sent, on this PC's clock with its weekday, so
/// "tomorrow" in it reads against the right day (not UTC's).
pub(crate) fn local_time(ms: i64) -> String {
    jiff::Timestamp::from_millisecond(ms)
        .map(|t| jiff::tz::TimeZone::system().to_datetime(t).strftime("%A, %Y-%m-%d %H:%M").to_string())
        .unwrap_or_default()
}

/// Up to three names, and how many more.
pub(crate) fn some_names<'a>(names: impl Iterator<Item = &'a str>) -> String {
    let all: Vec<&str> = names.collect();
    match all.len() {
        0 => "no one named".to_owned(),
        1..=3 => all.join(", "),
        n => format!("{} and {} others", all[..3].join(", "), n - 3),
    }
}

/// Sorted as a notification, newsletter or receipt, or sent from an address
/// that only machines send from (mail sorted before that rule counts too).
pub(crate) fn automatic(m: &Message) -> bool {
    matches!(m.stack, Stack::Updates | Stack::Newsletters | Stack::Receipts)
        || timestack_mail::stacks::robot_sender(&m.from.address)
}

/// Who an email someone else wrote was sent to, as the model reads it: to the
/// person, copying them, or to others; and whether it is an automatic message.
fn sent_to(t: &Message, mine: &impl Fn(&str) -> bool) -> String {
    let others = some_names(t.to.iter().filter(|c| !mine(&c.address)).map(Contact::label));
    let to = if t.to.iter().any(|c| mine(&c.address)) {
        if t.to.len() > 1 { format!("to the person and {others}") } else { "to the person".to_owned() }
    } else if t.cc.iter().any(|c| mine(&c.address)) {
        format!("to {others}, with the person only copied (Cc)")
    } else {
        format!("to {others}; the person is not in To or Cc")
    };
    if automatic(t) { format!("{to}, an automatic message") } else { to }
}

/// When the person is only copied on an email someone else wrote, or not in
/// To or Cc at all, a line that says so and who it was written to.
fn copied_note(t: &Message, mine: &impl Fn(&str) -> bool) -> Option<String> {
    if t.to.iter().any(|c| mine(&c.address)) {
        return None;
    }
    let others = some_names(t.to.iter().map(Contact::label));
    Some(if t.cc.iter().any(|c| mine(&c.address)) {
        format!(
            "The person is only copied on the email to answer: it was written to {others}, who are the ones to act on it.\n\n"
        )
    } else {
        format!("The person is not in To or Cc of the email to answer: it was written to {others}.\n\n")
    })
}

/// When the email a request is about was sent: the latest one someone else
/// wrote in its thread (the one `thread_text` answers), else its own.
fn answered_at(s: &Store, id: &Id) -> Result<i64, String> {
    let m = s.message(id).map_err(|e| e.to_string())?.ok_or_else(|| "That email is gone.".to_owned())?;
    let accounts = s.accounts().map_err(|e| e.to_string())?;
    let account = accounts.iter().find(|a| a.id == m.account);
    let thread = s.thread(&m.thread).map_err(|e| e.to_string())?;
    Ok(thread.iter().rev().find(|t| !account.is_some_and(|a| a.sends_from(&t.from.address))).map_or(m.date, |t| t.date))
}

/// The day an email was sent and the 13 after it, with their weekdays, so a
/// model reads "next Friday" from a list instead of counting.
fn days_from(ms: i64) -> String {
    let Ok(sent) = jiff::Timestamp::from_millisecond(ms) else { return String::new() };
    let day = jiff::tz::TimeZone::system().to_datetime(sent).date();
    let list: Vec<String> = (0..14)
        .filter_map(|i| day.checked_add(jiff::Span::new().days(i)).ok())
        .map(|d| d.strftime("%A %Y-%m-%d").to_string())
        .collect();
    format!("The day the email was sent and the days after it: {}.\n\n", list.join(", "))
}

/// What Find dates sends: today, the days from the one the email was sent, and the thread.
fn dates_text(s: &Store, id: &Id, st: &Value) -> Result<String, String> {
    let thread = thread_text(s, id, st)?;
    let today = jiff::ZonedDateTime::now().date();
    Ok(format!("Today is {} {today}.\n{}{thread}", today.strftime("%A"), days_from(answered_at(s, id)?)))
}

/// The items between two days of the spaces AI may see, without busy holds.
pub(crate) fn spaces_allowed_items(
    s: &Store,
    settings: &Value,
    from: jiff::civil::Date,
    to: jiff::civil::Date,
) -> Result<Vec<Item>, String> {
    let cals = s.calendars().map_err(|e| e.to_string())?;
    Ok(s.items_between(from, to)
        .map_err(|e| e.to_string())?
        .into_iter()
        .filter(|it| {
            let sp = it.space.clone().or_else(|| cals.iter().find(|c| c.id == it.calendar).and_then(|c| c.space.clone()));
            // Birthdays come from the address book and are not sent to AI.
            allowed(settings, sp.as_ref().map(|x| x.as_str()))
                && it.notes != timestack_core::mirror::HOLD_NOTE
                && it.calendar.as_str() != timestack_store::BIRTHDAYS
        })
        .collect())
}

fn hhmm(m: Option<u16>) -> String {
    m.map_or_else(|| "all day".to_owned(), |m| format!("{:02}:{:02}", m / 60, m % 60))
}

/// The next two weeks of events and the open tasks, as sent with a question.
pub fn plans_text(s: &Store, settings: &Value) -> Result<String, String> {
    let today = jiff::ZonedDateTime::now().date();
    let items = spaces_allowed_items(s, settings, today, today.saturating_add(jiff::Span::new().days(14)))?;
    let mut out = format!("Today is {} ({:?}).\n\nEvents:\n", today, today.weekday());
    for it in items.iter().filter(|i| i.kind != timestack_core::ItemKind::Task) {
        out.push_str(&format!(
            "- {} {}–{} {}{}\n",
            it.date,
            hhmm(it.start),
            hhmm(it.end),
            it.title,
            if it.location.is_empty() { String::new() } else { format!(" ({})", it.location) }
        ));
    }
    out.push_str("\nOpen tasks:\n");
    for it in
        s.open_tasks().map_err(|e| e.to_string())?.iter().filter(|t| allowed(settings, t.space.as_ref().map(|x| x.as_str())))
    {
        out.push_str(&format!(
            "- {} (due {}){}\n",
            it.title,
            it.date,
            it.estimate.map(|e| format!(", about {e} minutes")).unwrap_or_default()
        ));
    }
    Ok(out)
}

/// An email being written, as Write with AI and suggestions read it.
#[derive(Clone, Debug, serde::Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Draft {
    /// The mailbox it is sent from, which decides its space.
    pub account: Id,
    /// The To line as typed.
    #[serde(default)]
    pub to: String,
    /// The subject.
    #[serde(default)]
    pub subject: String,
    /// The text before the cursor.
    #[serde(default)]
    pub before: String,
    /// The text after the cursor (a signature, a quoted email).
    #[serde(default)]
    pub after: String,
    /// What to write, in the person's words (Write with AI), or how to change the selection.
    #[serde(default)]
    pub instruction: String,
    /// The text the person selected, to rewrite.
    #[serde(default)]
    pub selection: String,
}

/// The last `n` characters of a text.
fn last_chars(text: &str, n: usize) -> &str {
    text.char_indices().rev().nth(n.saturating_sub(1)).map_or(text, |(i, _)| &text[i..])
}

/// The first `n` characters of a text.
fn first_chars(text: &str, n: usize) -> &str {
    text.char_indices().nth(n).map_or(text, |(i, _)| &text[..i])
}

/// The text below the cursor as a suggestion sends it: the signature, the
/// email being answered (its own words, under its `On … wrote:` line), and
/// the older emails that one quotes, each labeled, at most `max` characters
/// each. Empty when there is nothing below.
fn below(after: &str, max: usize) -> String {
    let after = after.trim();
    if after.is_empty() {
        return String::new();
    }
    let Some(at) = timestack_core::mail::quote_at(after) else {
        return format!("\n\nBelow it, for context only:\n{}", first_chars(after, max));
    };
    let mut out = String::new();
    let sign = after[..at].trim();
    if !sign.is_empty() {
        out.push_str(&format!("\n\nBelow it, the signature:\n{}", first_chars(sign, 500)));
    }
    // Leave out the quote's own `On … wrote:` line, so the next one found is the answered email's quote.
    let quoted = &after[at..];
    let header = quoted.find("wrote:").filter(|&w| w < 300 && quoted.starts_with("On "));
    let quoted = header.map_or(quoted, |w| &quoted[w + "wrote:".len()..]).trim();
    let (answered, older) = timestack_core::mail::split_quote(quoted);
    out.push_str(&format!("\n\nThe email it answers:\n{}", first_chars(answered, max)));
    if !older.is_empty() {
        out.push_str(&format!("\n\nOlder emails quoted in that one, for context only:\n{}", first_chars(older, max)));
    }
    out
}

/// What a draft request of `kind` (`write`, `suggest` or `rewrite`) sends.
pub fn draft_text(s: &Store, settings: &Value, kind: &str, d: &Draft) -> Result<String, String> {
    let space = s.accounts().map_err(|e| e.to_string())?.into_iter().find(|a| a.id == d.account).and_then(|a| a.space);
    if !allowed(settings, space.as_ref().map(|x| x.as_str())) {
        return Err("AI is turned off for this mailbox's space in Settings › AI.".to_owned());
    }
    let head = format!("To: {}\nSubject: {}\n\n", d.to.trim(), d.subject.trim());
    match kind {
        "write" => {
            if d.instruction.trim().is_empty() {
                return Err("Describe what to write first.".to_owned());
            }
            Ok(format!(
                "{head}Draft:\n{}[write here]{}\n\nInstruction: {}",
                last_chars(&d.before, 6_000),
                first_chars(&d.after, 6_000),
                d.instruction.trim()
            ))
        }
        "rewrite" => {
            if d.selection.trim().is_empty() || d.instruction.trim().is_empty() {
                return Err("Select the text to change first.".to_owned());
            }
            Ok(format!("{head}Passage:\n{}\n\nChange it: {}", first_chars(&d.selection, 6_000), d.instruction.trim()))
        }
        "suggest" if d.before.trim().is_empty() => {
            if d.subject.trim().is_empty() && d.after.trim().is_empty() {
                return Err("Nothing to suggest yet.".to_owned());
            }
            Ok(format!("{head}The email is empty so far.{}", below(&d.after, 4_000)))
        }
        "suggest" => Ok(format!("{head}Text so far:\n{}{}", last_chars(&d.before, 3_000), below(&d.after, 2_000))),
        _ => Err("Nothing to show.".to_owned()),
    }
}

/// What a request of `kind` would send (`summary`, `reply`, `dates` for an
/// email, with what the reply should say in `note`; `ask`, `brief` for one's
/// plans; `write`, `suggest`, `rewrite` for a draft; the kinds of
/// [`crate::ai_assist::gather`]).
pub fn preview(app: &AppHandle, kind: &str, id: Option<&Id>, draft: Option<&Draft>, note: &str) -> Result<String, String> {
    let st = settings(app);
    let state = app.state::<AppState>();
    let s = state.store.lock().map_err(|_| "The database is not available.".to_owned())?;
    match (kind, id, draft) {
        ("reply", Some(id), _) if !note.trim().is_empty() => {
            Ok(format!("{}\nThe person wants the reply to: {}", thread_text(&s, id, &st)?, note.trim()))
        }
        ("summary" | "reply", Some(id), _) => thread_text(&s, id, &st),
        ("dates", Some(id), _) => dates_text(&s, id, &st),
        ("ask" | "brief", _, _) => plans_text(&s, &st),
        // What an opening sends is what a suggestion sends in an empty email.
        ("opening", _, Some(d)) => draft_text(&s, &st, "suggest", &Draft { before: String::new(), ..d.clone() }),
        ("write" | "suggest" | "rewrite", _, Some(d)) => draft_text(&s, &st, kind, d),
        ("write" | "suggest" | "rewrite" | "opening", _, None) => Err("Nothing to show.".to_owned()),
        _ => crate::ai_assist::gather(&s, &st, kind, id, note).map(|(text, ctx)| crate::ai_assist::shown(text, &ctx)),
    }
}

/// Runs a request on a draft: `write` returns the text to put at the cursor;
/// `suggest` the words that may come next, or nothing.
pub async fn on_draft(app: &AppHandle, kind: &str, d: &Draft) -> Result<String, String> {
    if kind == "suggest" {
        // An opening (empty email) has its own switch, on unless turned off.
        let opening = d.before.trim().is_empty();
        let st = settings(app);
        let on = if opening {
            st.get("aiOpening").and_then(Value::as_bool) != Some(false)
        } else {
            st.get("aiSuggest").and_then(Value::as_bool) == Some(true)
        };
        if !on {
            let name = if opening { "Suggest how to begin" } else { "Suggest as I write" };
            return Err(format!("Turn on {name} in Settings › AI first."));
        }
    }
    let text = preview(app, kind, None, Some(d), "")?;
    let ai = client(app)?;
    if kind == "write" {
        return ai.complete(timestack_ai::WRITE, &text, 1500).await.map_err(said);
    }
    if kind == "rewrite" {
        return ai.complete(timestack_ai::REWRITE, &text, 1500).await.map_err(said);
    }
    if d.before.trim().is_empty() {
        return match ai.complete(timestack_ai::OPENING, &text, 90).await {
            Ok(answer) => Ok(timestack_ai::opening(&answer)),
            Err(timestack_ai::AiError::Answer(_)) => Ok(String::new()),
            Err(e) => Err(said(e)),
        };
    }
    match ai.complete(timestack_ai::SUGGEST, &text, 40).await {
        Ok(answer) => Ok(timestack_ai::suggestion(&d.before, &answer)),
        // "Nothing" is a fine answer to a suggestion.
        Err(timestack_ai::AiError::Answer(_)) => Ok(String::new()),
        Err(e) => Err(said(e)),
    }
}

/// Runs a request on an email: `summary`, `reply` (saying what `note` asks, when given) or `dates`.
pub async fn on_email(app: &AppHandle, kind: &str, id: &Id, note: &str) -> Result<Value, String> {
    let text = preview(app, kind, Some(id), None, note)?;
    let ai = client(app)?;
    match kind {
        "summary" => Ok(Value::String(ai.complete(timestack_ai::SUMMARY, &text, 600).await.map_err(said)?)),
        "reply" => Ok(Value::String(ai.complete(timestack_ai::REPLY, &text, 2000).await.map_err(said)?)),
        _ => {
            let today = jiff::ZonedDateTime::now().date();
            let answer = ai.complete(timestack_ai::DATES, &text, 1500).await.map_err(said)?;
            let found: Vec<Found> = timestack_ai::found_dates(&answer, today);
            serde_json::to_value(found).map_err(|e| e.to_string())
        }
    }
}

/// Answers a question about one's plans, or writes the brief (empty question).
pub async fn plans(app: &AppHandle, question: &str) -> Result<String, String> {
    let text = preview(app, "ask", None, None, "")?;
    let ai = client(app)?;
    if question.trim().is_empty() {
        ai.complete(timestack_ai::BRIEF, &text, 800).await.map_err(said)
    } else {
        ai.complete(timestack_ai::ASK, &format!("{text}\nQuestion: {}", question.trim()), 800).await.map_err(said)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn rules() {
        let off = serde_json::json!({ "aiOn": false });
        assert!(provider_from(&off, |_| Some("k".into())).is_err(), "off until turned on");
        let on = serde_json::json!({ "aiOn": true, "aiProvider": "anthropic", "aiSpaces": { "work": false } });
        assert!(provider_from(&on, |_| None).is_err(), "a key is needed");
        assert_eq!(provider_from(&on, |_| Some("k".into())).unwrap().model, "claude-opus-5-5", "default model");
        let local = serde_json::json!({ "aiOn": true, "aiProvider": "ollama", "aiModel": { "ollama": "qwen3" } });
        assert_eq!(provider_from(&local, |_| None).unwrap().model, "qwen3", "a local server needs no key");
        assert!(!allowed(&on, Some("work")) && allowed(&on, Some("life")) && allowed(&on, None), "per space");
    }

    #[test]
    fn keys_and_email_go_only_where_they_may() {
        let with = |id: &str, url: &str| serde_json::json!({ "aiOn": true, "aiProvider": id, "aiUrl": { id: url }, "aiModel": { id: "m" } });
        // An online provider keeps its own address whatever the setting says.
        let moved = provider_from(&with("anthropic", "http://attacker.example/v1"), |_| Some("k".into())).unwrap();
        assert_eq!(moved.base, "https://api.anthropic.com/v1/", "address ignored");
        // A key travels only over https or to this PC.
        assert!(provider_from(&with("custom", "https://llm.example/v1"), |_| Some("k".into())).is_ok());
        assert!(provider_from(&with("custom", "http://localhost:8080/v1"), |_| Some("k".into())).is_ok());
        assert!(provider_from(&with("custom", "http://llm.example/v1"), |_| Some("k".into())).is_err(), "key over http");
        assert!(provider_from(&with("custom", "http://192.168.1.20:8080/v1"), |_| Some("k".into())).is_err(), "key on the LAN");
        // Without a key, a model server on the home network may use plain http; the internet may not.
        assert!(provider_from(&with("custom", "http://192.168.1.20:11434/v1"), |_| None).is_ok(), "LAN without a key");
        assert!(provider_from(&with("custom", "http://llm.example/v1"), |_| None).is_err(), "internet over http");
        assert!(
            provider_from(&with("custom", "https://user:pw@llm.example/v1"), |_| None).is_err(),
            "credentials in the address"
        );
        assert!(provider_from(&with("custom", "file:///C:/x"), |_| None).is_err(), "not a web address");
    }

    #[test]
    fn drafts_send_the_text_around_the_cursor() {
        let mut s = Store::open_in_memory().unwrap();
        let acct = |id: &str, space: &str| timestack_core::Account {
            id: Id::from_string(id),
            kind: timestack_core::AccountKind::Imap,
            name: id.into(),
            url: String::new(),
            user: format!("{id}@example.com"),
            space: Some(timestack_core::SpaceId::new(space)),
            synced: 0,
            error: None,
            mail: true,
            smtp: String::new(),
            login: String::new(),
            aliases: Vec::new(),
            manual: false,
        };
        s.put_account(&acct("home", "life")).unwrap();
        s.put_account(&acct("office", "work")).unwrap();
        let st = serde_json::json!({ "aiSpaces": { "work": false } });
        let d = Draft {
            account: Id::from_string("home"),
            to: "sam@example.com".into(),
            subject: "Lunch".into(),
            before: "Hi Sam,\n\n".into(),
            after: "\n--\nAna".into(),
            instruction: "say Friday works".into(),
            selection: "Friday works.".into(),
        };
        let w = draft_text(&s, &st, "write", &d).unwrap();
        assert!(
            w.contains("Subject: Lunch")
                && w.contains("Hi Sam,\n\n[write here]\n--\nAna")
                && w.ends_with("Instruction: say Friday works"),
            "{w}"
        );
        let g = draft_text(&s, &st, "suggest", &d).unwrap();
        assert!(
            g.contains("Text so far:\nHi Sam,") && g.contains("for context only:\n--\nAna") && !g.contains("Instruction"),
            "{g}"
        );
        let o = draft_text(&s, &st, "suggest", &Draft { before: "\n".into(), after: "> Lunch on Friday?".into(), ..d.clone() })
            .unwrap();
        assert!(o.contains("The email is empty so far.") && o.contains("The email it answers:\n> Lunch on Friday?"), "{o}");
        // A reply to a reply: the answered email's own words apart from the older email it quotes.
        let after = "\n--\nAna\nOn Nov 27, 2026, 3:27 PM, Sam wrote:\nAcknowledged.\nOn Fri, Nov 27, 2026 at 3:27 PM <home@example.com> wrote:\nPlease test the feature.";
        let o = draft_text(&s, &st, "suggest", &Draft { before: String::new(), after: after.into(), ..d.clone() }).unwrap();
        assert!(
            o.contains("the signature:\n--\nAna")
                && o.contains("The email it answers:\nAcknowledged.\n\nOlder emails")
                && o.contains("for context only:\nOn Fri, Nov 27, 2026 at 3:27 PM <home@example.com> wrote:\nPlease test"),
            "{o}"
        );
        assert!(
            draft_text(
                &s,
                &st,
                "suggest",
                &Draft { before: String::new(), after: String::new(), subject: " ".into(), ..d.clone() }
            )
            .is_err(),
            "nothing to go on"
        );
        let r = draft_text(&s, &st, "rewrite", &Draft { instruction: "shorter".into(), ..d.clone() }).unwrap();
        assert!(r.contains("Passage:\nFriday works.") && r.ends_with("Change it: shorter"), "{r}");
        assert!(
            draft_text(&s, &st, "write", &Draft { instruction: " ".into(), ..d.clone() }).is_err(),
            "an instruction is needed"
        );
        assert!(
            draft_text(&s, &st, "suggest", &Draft { account: Id::from_string("office"), ..d }).is_err(),
            "not for a space AI may not see"
        );
        assert_eq!((last_chars("abcdé", 2), first_chars("éabc", 2), last_chars("ab", 5)), ("dé", "éa", "ab"), "by characters");
    }

    #[test]
    fn the_thread_marks_the_email_to_answer_apart_from_the_persons_own() {
        let mut s = Store::open_in_memory().unwrap();
        let acct = |id: &str, user: &str| timestack_core::Account {
            id: Id::from_string(id),
            kind: timestack_core::AccountKind::Imap,
            name: id.into(),
            url: String::new(),
            user: user.into(),
            space: None,
            synced: 0,
            error: None,
            mail: true,
            smtp: String::new(),
            login: String::new(),
            aliases: Vec::new(),
            manual: false,
        };
        s.put_account(&acct("work", "pixels@example.net")).unwrap();
        // Another of the person's own mailboxes, also in TimeStack: its email counts as someone else's here.
        s.put_account(&acct("home", "sam@example.com")).unwrap();
        let contact = |name: &str, address: &str| Contact { name: name.into(), address: address.into() };
        let msg = |id: &str, folder: &str, from: Contact, to: Contact, subject: &str, date: i64| Message {
            id: Id::from_string(id),
            account: Id::from_string("work"),
            folder: folder.into(),
            remote: format!("{folder}\n{id}"),
            thread: "letter".into(),
            message_id: format!("{id}@example.net"),
            from,
            to: vec![to],
            cc: vec![],
            subject: subject.into(),
            snippet: String::new(),
            date,
            unread: false,
            starred: false,
            pinned: false,
            muted: false,
            stack: timestack_core::mail::Stack::People,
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
        let me = contact("", "pixels@example.net");
        let sam = contact("Sam", "sam@example.com");
        s.put_message(
            &msg("1", "sent", me.clone(), sam.clone(), "Test letter", 1_000),
            "",
            "Dear Sir, I request your help testing the feature.\n\nRegards,",
            None,
        )
        .unwrap();
        s.put_message(
            &msg("2", "inbox", sam, me, "Re: Test letter", 2_000),
            "",
            "Acknowledged.\n\nOn Fri, Nov 27, 2026 at 3:27 PM <pixels@example.net> wrote:\n\n> Dear Sir, I request your help testing the feature.",
            None,
        )
        .unwrap();
        let t = thread_text(&s, &Id::from_string("2"), &serde_json::json!({})).unwrap();
        assert!(t.starts_with("Earlier emails, oldest first, for context only:"), "{t}");
        assert!(!t.contains("pixels@example.net"), "the person's address is not sent: {t}");
        // On the PC's clock with the weekday (the test machine's clock is UTC).
        assert!(t.contains(", Thursday, 1970-01-01 00:00"), "{t}");
        assert!(t.contains("[Written by the person, to Sam, ") && t.contains("Dear Sir, I request your help"), "{t}");
        assert!(
            t.contains("=== The email to answer ===\nFrom: Sam <sam@example.com>, to the person, ")
                && t.contains("Subject: Re: Test letter\n\nAcknowledged.\n=== End ===\n"),
            "{t}"
        );
        assert_eq!(t.matches("Dear Sir").count(), 1, "the quote of the person's letter is left out: {t}");
        // Opened from the person's own letter, the email to answer is still Sam's.
        let from_letter = thread_text(&s, &Id::from_string("1"), &serde_json::json!({})).unwrap();
        assert_eq!(from_letter, t);
    }
}
