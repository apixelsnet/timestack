//! Commands for AI (feature 31).
//!
//! Feature doc: docs/features/31-ai.md

use super::*;

// ------------------------------------------------------------ AI (31)

/// Saves (or, when empty, removes) an AI provider's key.
#[tauri::command]
pub async fn ai_key(app: tauri::AppHandle, provider: String, key: String) -> Res<()> {
    let key = zeroize::Zeroizing::new(key);
    with_state(app, move |state| {
        let name = crate::ai::key_name(&provider);
        if key.trim().is_empty() { state.secrets.delete(&name) } else { state.secrets.set(&name, key.trim()) }
            .map_err(|e| e.to_string())
    })
    .await
}

/// Whether a provider has a key set.
#[tauri::command]
pub async fn ai_has_key(app: tauri::AppHandle, provider: String) -> Res<bool> {
    with_state(app, move |state| Ok(state.secrets.get(&crate::ai::key_name(&provider)).ok().flatten().is_some())).await
}

/// Check connection; returns the model's name.
#[tauri::command]
pub async fn ai_check(app: tauri::AppHandle) -> Res<String> {
    crate::ai::check(&app).await
}

/// What a request would send.
#[tauri::command]
pub async fn ai_preview(
    app: tauri::AppHandle,
    kind: String,
    id: Option<Id>,
    draft: Option<crate::ai::Draft>,
    note: Option<String>,
) -> Res<String> {
    off_ui(app, move |app| crate::ai::preview(app, &kind, id.as_ref(), draft.as_ref(), note.as_deref().unwrap_or_default())).await
}

/// A summary, a reply draft, or dates found, for an email.
#[tauri::command]
pub async fn ai_email(app: tauri::AppHandle, kind: String, id: Id, note: Option<String>) -> Res<serde_json::Value> {
    crate::ai::on_email(&app, &kind, &id, note.as_deref().unwrap_or_default()).await
}

/// Reply ideas, a reply offering free times, quick add in plain words,
/// unread email sorted by need, a question about one's email, a day plan,
/// event preparation or the weekly review (`crate::ai_assist::gather`).
#[tauri::command]
pub async fn ai_do(app: tauri::AppHandle, kind: String, id: Option<Id>, note: Option<String>) -> Res<serde_json::Value> {
    crate::ai_assist::run(&app, &kind, id.as_ref(), note.as_deref().unwrap_or_default()).await
}

/// An answer about one's plans, or the brief when the question is empty.
#[tauri::command]
pub async fn ai_plans(app: tauri::AppHandle, question: String) -> Res<String> {
    crate::ai::plans(&app, &question).await
}

/// Write with AI (`write`) or a suggestion while writing (`suggest`), for a draft.
#[tauri::command]
pub async fn ai_draft(app: tauri::AppHandle, kind: String, draft: crate::ai::Draft) -> Res<String> {
    crate::ai::on_draft(&app, &kind, &draft).await
}

/// The program's path, for the MCP client configuration.
#[tauri::command]
pub fn program_path() -> Res<String> {
    std::env::current_exe().map(|p| p.display().to_string()).map_err(|e| e.to_string())
}
