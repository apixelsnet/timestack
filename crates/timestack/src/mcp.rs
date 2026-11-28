//! `timestack mcp`: a local Model Context Protocol server on standard input
//! and output, for AI apps on this PC (such as Claude Desktop). It is
//! read-only, as anything that changes your calendar needs a preview in
//! TimeStack; it answers only when Settings › AI › Local MCP server is on,
//! and only with the spaces AI may see.
//!
//! Feature doc: docs/features/31-ai.md

use std::io::{BufRead, Write};
use std::process::ExitCode;

use serde_json::{Value, json};
use timestack_store::Store;

const PROTOCOL: &str = "2025-06-18";

fn tools() -> Value {
    json!([
        { "name": "agenda", "description": "The events of the next days (1 to 31, default 7), with times and places.",
          "inputSchema": { "type": "object", "properties": { "days": { "type": "integer", "minimum": 1, "maximum": 31 } } },
          "annotations": { "readOnlyHint": true } },
        { "name": "open_tasks", "description": "Tasks not done yet, with their days and estimates.",
          "inputSchema": { "type": "object", "properties": {} }, "annotations": { "readOnlyHint": true } },
        { "name": "search_events", "description": "Events and tasks whose title, place or notes match the words.",
          "inputSchema": { "type": "object", "properties": { "query": { "type": "string" } }, "required": ["query"] },
          "annotations": { "readOnlyHint": true } }
    ])
}

fn text(s: String) -> Value {
    json!({ "content": [{ "type": "text", "text": s }] })
}

fn call(store: &Store, name: &str, args: &Value) -> Result<Value, String> {
    let settings = store.settings().map_err(|e| e.to_string())?;
    if settings.get("mcpOn").and_then(Value::as_bool) != Some(true) {
        return Err("The TimeStack MCP server is off. Turn on Settings › AI › Local MCP server.".to_owned());
    }
    let ok = |sp: Option<&str>| crate::ai::allowed(&settings, sp);
    let cals = store.calendars().map_err(|e| e.to_string())?;
    let space_of = |it: &timestack_core::Item| {
        it.space.clone().or_else(|| cals.iter().find(|c| c.id == it.calendar).and_then(|c| c.space.clone()))
    };
    let line = |it: &timestack_core::Item| {
        let t = |m: Option<u16>| m.map_or_else(String::new, |m| format!("{:02}:{:02}", m / 60, m % 60));
        let when = if it.start.is_some() { format!("{}–{}", t(it.start), t(it.end)) } else { "all day".to_owned() };
        format!(
            "- {} {when} {}{}",
            it.date,
            it.title,
            if it.location.is_empty() { String::new() } else { format!(" ({})", it.location) }
        )
    };
    match name {
        "agenda" => {
            let days = args.get("days").and_then(Value::as_i64).unwrap_or(7).clamp(1, 31);
            let today = jiff::ZonedDateTime::now().date();
            let items =
                store.items_between(today, today.saturating_add(jiff::Span::new().days(days - 1))).map_err(|e| e.to_string())?;
            let lines: Vec<String> = items
                .iter()
                .filter(|i| {
                    i.kind != timestack_core::ItemKind::Task
                        && i.notes != timestack_core::mirror::HOLD_NOTE
                        && i.calendar.as_str() != timestack_store::BIRTHDAYS
                        && ok(space_of(i).as_ref().map(|s| s.as_str()))
                })
                .map(line)
                .collect();
            Ok(text(if lines.is_empty() { "Nothing planned.".to_owned() } else { lines.join("\n") }))
        }
        "open_tasks" => {
            let lines: Vec<String> = store
                .open_tasks()
                .map_err(|e| e.to_string())?
                .iter()
                .filter(|i| ok(i.space.as_ref().map(|s| s.as_str())))
                .map(|i| {
                    format!(
                        "- {} (due {}){}",
                        i.title,
                        i.date,
                        i.estimate.map(|e| format!(", about {e} min")).unwrap_or_default()
                    )
                })
                .collect();
            Ok(text(if lines.is_empty() { "No open tasks.".to_owned() } else { lines.join("\n") }))
        }
        "search_events" => {
            let q = args.get("query").and_then(Value::as_str).unwrap_or_default();
            let lines: Vec<String> = store
                .search(q, 25)
                .map_err(|e| e.to_string())?
                .iter()
                .filter(|i| ok(space_of(i).as_ref().map(|s| s.as_str())))
                .map(line)
                .collect();
            Ok(text(if lines.is_empty() { "Nothing found.".to_owned() } else { lines.join("\n") }))
        }
        _ => Err(format!("There is no tool named {name}.")),
    }
}

/// Answers one JSON-RPC message; `None` for notifications.
pub fn handle(store: &Store, msg: &Value) -> Option<Value> {
    let id = msg.get("id").cloned()?;
    let method = msg.get("method").and_then(Value::as_str).unwrap_or_default();
    let result = match method {
        "initialize" => Ok(json!({
            "protocolVersion": msg.pointer("/params/protocolVersion").and_then(Value::as_str).unwrap_or(PROTOCOL),
            "capabilities": { "tools": {} },
            "serverInfo": { "name": "timestack", "version": env!("CARGO_PKG_VERSION") },
            "instructions": "Read-only access to the user's TimeStack calendar and tasks, for the spaces they allow."
        })),
        "ping" => Ok(json!({})),
        "tools/list" => Ok(json!({ "tools": tools() })),
        "tools/call" => {
            let name = msg.pointer("/params/name").and_then(Value::as_str).unwrap_or_default();
            let args = msg.pointer("/params/arguments").cloned().unwrap_or(Value::Null);
            Ok(call(store, name, &args)
                .unwrap_or_else(|e| json!({ "content": [{ "type": "text", "text": e }], "isError": true })))
        }
        _ => Err(json!({ "code": -32601, "message": format!("Unknown method {method}") })),
    };
    Some(match result {
        Ok(r) => json!({ "jsonrpc": "2.0", "id": id, "result": r }),
        Err(e) => json!({ "jsonrpc": "2.0", "id": id, "error": e }),
    })
}

/// Serves until standard input closes.
pub fn run() -> ExitCode {
    let secrets = crate::app::secrets();
    let dir = match crate::paths::data_dir() {
        Ok(d) => d,
        Err(e) => {
            eprintln!("timestack mcp: {e:#}");
            return ExitCode::FAILURE;
        }
    };
    // Held while serving, as the app does: the folder is in use.
    let _in_use = crate::paths::carry_over(&dir).ok();
    let store = match crate::db::open(&crate::paths::database(&dir), secrets.as_ref(), false, !crate::paths::portable()) {
        Ok(s) => s,
        Err(e) => {
            eprintln!("timestack mcp: {e:#}");
            return ExitCode::FAILURE;
        }
    };
    let stdin = std::io::stdin();
    let mut out = std::io::stdout();
    for line in stdin.lock().lines() {
        let Ok(line) = line else { break };
        if line.trim().is_empty() {
            continue;
        }
        let reply = match serde_json::from_str::<Value>(&line) {
            Ok(msg) => handle(&store, &msg),
            Err(_) => Some(json!({ "jsonrpc": "2.0", "id": null, "error": { "code": -32700, "message": "Parse error" } })),
        };
        if let Some(r) = reply
            && writeln!(out, "{r}").and_then(|()| out.flush()).is_err()
        {
            break;
        }
    }
    ExitCode::SUCCESS
}

#[cfg(test)]
mod tests {
    use jiff::civil::date;
    use timestack_core::{CalendarId, Id, Item};

    use super::*;

    #[test]
    fn read_only_tools_respect_the_switches() {
        let mut s = Store::open_in_memory().unwrap();
        let today = jiff::ZonedDateTime::now().date();
        let mut a = Item::new(Id::generate().unwrap(), "Standup", CalendarId::local(), today);
        a.start = Some(540);
        a.end = Some(555);
        a.space = Some(timestack_core::SpaceId::new("work"));
        s.put_item(&a).unwrap();
        let mut b = Item::new(Id::generate().unwrap(), "Pottery", CalendarId::local(), today);
        b.space = Some(timestack_core::SpaceId::new("life"));
        s.put_item(&b).unwrap();
        let _ = date(2026, 1, 1);

        let init = handle(
            &s,
            &json!({ "jsonrpc": "2.0", "id": 1, "method": "initialize", "params": { "protocolVersion": "2025-06-18" } }),
        )
        .unwrap();
        assert_eq!(init.pointer("/result/serverInfo/name").and_then(Value::as_str), Some("timestack"), "initialize");
        assert!(
            handle(&s, &json!({ "jsonrpc": "2.0", "method": "notifications/initialized" })).is_none(),
            "no answer to a notification"
        );
        let list = handle(&s, &json!({ "jsonrpc": "2.0", "id": 2, "method": "tools/list" })).unwrap();
        assert_eq!(list.pointer("/result/tools").and_then(Value::as_array).map(Vec::len), Some(3), "three tools");

        let agenda = json!({ "jsonrpc": "2.0", "id": 3, "method": "tools/call", "params": { "name": "agenda", "arguments": { "days": 1 } } });
        let off = handle(&s, &agenda).unwrap();
        assert_eq!(off.pointer("/result/isError"), Some(&Value::Bool(true)), "off by default");
        s.put_settings(&json!({ "mcpOn": true, "aiSpaces": { "life": false } })).unwrap();
        let on = handle(&s, &agenda).unwrap().to_string();
        assert!(on.contains("Standup") && !on.contains("Pottery"), "only allowed spaces: {on}");
        let bad = handle(&s, &json!({ "jsonrpc": "2.0", "id": 4, "method": "resources/list" })).unwrap();
        assert_eq!(bad.pointer("/error/code").and_then(Value::as_i64), Some(-32601), "unknown method");
    }
}
