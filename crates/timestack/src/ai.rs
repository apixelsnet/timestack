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
use timestack_core::{Id, Item};
use timestack_store::Store;

use crate::app::AppState;
use crate::sync::with_store;

/// The secret name of a provider's key.
pub fn key_name(provider: &str) -> String {
    format!("TimeStack/ai-{provider}")
}

const LOCAL: [&str; 2] = ["ollama", "lmstudio"];

fn settings(app: &AppHandle) -> Value {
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
    Ok(Provider::for_id(id, &pick("aiUrl"), &pick("aiModel"), secret))
}

fn client(app: &AppHandle) -> Result<Ai, String> {
    let state = app.state::<AppState>();
    let p = provider_from(&settings(app), |id| state.secrets.get(&key_name(id)).ok().flatten())?;
    Ok(Ai::with_http(p, crate::net::ai(app)))
}

/// Whether AI may see a space (Settings › AI › Spaces).
pub fn allowed(settings: &Value, space: Option<&str>) -> bool {
    space.is_none_or(|s| settings.get("aiSpaces").and_then(|m| m.get(s)).and_then(Value::as_bool) != Some(false))
}

fn said(e: timestack_ai::AiError) -> String {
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

/// The text of an email's thread that would be sent, oldest first.
pub fn thread_text(s: &Store, id: &Id, settings: &Value) -> Result<String, String> {
    let m = s.message(id).map_err(|e| e.to_string())?.ok_or_else(|| "That email is gone.".to_owned())?;
    let space = s
        .accounts()
        .map_err(|e| e.to_string())?
        .into_iter()
        .find(|a| a.id == m.account)
        .and_then(|a| a.space)
        .map(|s| s.as_str().to_owned());
    if !allowed(settings, space.as_deref()) {
        return Err("AI is turned off for this email's space in Settings › AI.".to_owned());
    }
    let mut out = String::new();
    for t in s.thread(&m.thread).map_err(|e| e.to_string())? {
        let body = s.message_body(&t.id).map_err(|e| e.to_string())?.map(|(_, text)| text).unwrap_or_default();
        let when = jiff::Timestamp::from_millisecond(t.date).map(|d| d.to_string()).unwrap_or_default();
        out.push_str(&format!(
            "From: {} <{}>\nDate: {when}\nSubject: {}\n\n{}\n\n---\n\n",
            t.from.label(),
            t.from.address,
            t.subject,
            body.trim()
        ));
    }
    if out.is_empty() {
        out = format!("Subject: {}\n\n{}", m.subject, m.snippet);
    }
    // At most about 12,000 characters, the newest kept.
    let chars: Vec<char> = out.chars().collect();
    Ok(chars[chars.len().saturating_sub(12_000)..].iter().collect())
}

fn spaces_allowed_items(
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
            allowed(settings, sp.as_ref().map(|x| x.as_str())) && it.notes != timestack_core::mirror::HOLD_NOTE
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

/// What a request of `kind` would send (`summary`, `reply`, `dates` for an
/// email; `ask`, `brief` for one's plans).
pub fn preview(app: &AppHandle, kind: &str, id: Option<&Id>) -> Result<String, String> {
    let st = settings(app);
    let state = app.state::<AppState>();
    let s = state.store.lock().map_err(|_| "The database is not available.".to_owned())?;
    match (kind, id) {
        ("summary" | "reply" | "dates", Some(id)) => thread_text(&s, id, &st),
        ("ask" | "brief", _) => plans_text(&s, &st),
        _ => Err("Nothing to show.".to_owned()),
    }
}

/// Runs a request on an email: `summary`, `reply` or `dates`.
pub async fn on_email(app: &AppHandle, kind: &str, id: &Id) -> Result<Value, String> {
    let text = preview(app, kind, Some(id))?;
    let ai = client(app)?;
    match kind {
        "summary" => Ok(Value::String(ai.complete(timestack_ai::SUMMARY, &text, 600).await.map_err(said)?)),
        "reply" => Ok(Value::String(ai.complete(timestack_ai::REPLY, &text, 2000).await.map_err(said)?)),
        _ => {
            let today = jiff::ZonedDateTime::now().date();
            let answer = ai.complete(timestack_ai::DATES, &format!("Today is {today}.\n\n{text}"), 1500).await.map_err(said)?;
            let found: Vec<Found> = timestack_ai::found_dates(&answer, today);
            serde_json::to_value(found).map_err(|e| e.to_string())
        }
    }
}

/// Answers a question about one's plans, or writes the brief (empty question).
pub async fn plans(app: &AppHandle, question: &str) -> Result<String, String> {
    let text = preview(app, "ask", None)?;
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
}
