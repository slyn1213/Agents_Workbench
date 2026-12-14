use std::path::PathBuf;
use std::sync::Arc;

use anyhow::Result;
use serde_json::Value;
use tauri::{AppHandle, State};
use tauri_plugin_dialog::DialogExt;

use crate::workbench::{Filters, Workbench};

type Store = Arc<Workbench>;
type Response<T> = std::result::Result<T, String>;

fn respond<T>(result: Result<T>) -> Response<T> {
    result.map_err(|error| error.to_string())
}

#[tauri::command]
pub async fn choose_source_directory(
    app: AppHandle,
    state: State<'_, Store>,
    kind: String,
) -> Response<bool> {
    let Some(folder) = app.dialog().file().blocking_pick_folder() else {
        return Ok(false);
    };
    let path = folder.into_path().map_err(|error| error.to_string())?;
    respond(state.register_directory(&kind, &path))?;
    Ok(true)
}

#[tauri::command]
pub async fn list_work(
    state: State<'_, Store>,
    query: String,
    filters: Filters,
    cursor: usize,
) -> Response<Value> {
    respond(state.list(&query, &filters, cursor))
}

#[tauri::command]
pub async fn get_work(state: State<'_, Store>, id: String) -> Response<Value> {
    respond(state.detail(&id))
}

#[tauri::command]
pub async fn open_project_chat(state: State<'_, Store>, target: String) -> Response<String> {
    let store = Arc::clone(&state);
    tauri::async_runtime::spawn_blocking(move || respond(store.open_project_chat(&target)))
        .await
        .map_err(|_| "打开会话时发生错误".to_owned())?
}

#[tauri::command]
pub async fn open_entry(state: State<'_, Store>, entry_id: String, copy: bool) -> Response<Value> {
    let store = Arc::clone(&state);
    tauri::async_runtime::spawn_blocking(move || respond(store.open(&entry_id, copy)))
        .await
        .map_err(|_| "打开工作记录失败".to_owned())?
}

#[tauri::command]
pub async fn source_health(state: State<'_, Store>) -> Response<Value> {
    respond(state.health())
}

#[tauri::command]
pub async fn refresh_source(state: State<'_, Store>, source_id: String) -> Response<()> {
    let store = Arc::clone(&state);
    tauri::async_runtime::spawn_blocking(move || respond(store.refresh(&source_id)))
        .await
        .map_err(|_| "刷新未完成".to_owned())?
}

#[tauri::command]
pub async fn set_source_scope(
    state: State<'_, Store>,
    source_id: String,
    allow: bool,
) -> Response<()> {
    respond(state.scope(&source_id, allow))
}

#[tauri::command]
pub async fn set_work(
    state: State<'_, Store>,
    id: String,
    project: String,
    title: String,
    category: String,
    aliases: String,
) -> Response<()> {
    respond(state.edit(&id, &project, &title, &category, &aliases))
}

#[tauri::command]
pub async fn file_threads(
    state: State<'_, Store>,
    ids: Vec<String>,
    target: String,
    undo: bool,
) -> Response<()> {
    respond(state.file_threads(&ids, &target, undo))
}

#[tauri::command]
pub async fn set_binding(
    state: State<'_, Store>,
    source_ref: String,
    work_id: String,
) -> Response<()> {
    respond(state.bind(&source_ref, &work_id))
}

#[tauri::command]
pub async fn new_branch(
    state: State<'_, Store>,
    source_ref: String,
    title: String,
    category: String,
) -> Response<()> {
    respond(state.new_branch(&source_ref, &title, &category))
}

#[tauri::command]
pub async fn remove_binding(state: State<'_, Store>, link_id: String) -> Response<()> {
    respond(state.unbind(&link_id))
}

#[tauri::command]
pub async fn relocate_entry(
    app: AppHandle,
    state: State<'_, Store>,
    entry_id: String,
) -> Response<()> {
    if let Some(id) = entry_id.strip_prefix("review:") {
        let ext = if id == "home" { "html" } else { "json" };
        if let Some(file) = app
            .dialog()
            .file()
            .add_filter("原件", &[ext])
            .blocking_pick_file()
        {
            respond(state.relocate_review(id, file.into_path().map_err(|e| e.to_string())?))?;
        }
        return Ok(());
    }
    let kind = respond(state.relocation_kind(&entry_id))?;
    let picker = app.dialog().file();
    let selected = if kind == "folder" {
        picker.blocking_pick_folder()
    } else {
        picker.add_filter("Markdown", &["md"]).blocking_pick_file()
    };
    if let Some(file) = selected {
        let path: PathBuf = file.into_path().map_err(|error| error.to_string())?;
        respond(state.relocate(&entry_id, path))?;
    }
    Ok(())
}

#[tauri::command]
pub async fn list_projects(
    state: State<'_, Store>,
    query: String,
    filters: Filters,
    cursor: usize,
    limit: Option<usize>,
) -> Response<Value> {
    let store = Arc::clone(&state);
    tauri::async_runtime::spawn_blocking(move || {
        respond(match limit {
            Some(n) => store.project_page(&query, &filters, cursor, n),
            None => store.projects(&query, &filters, cursor),
        })
    })
    .await
    .map_err(|_| "读取工作列表失败".to_owned())?
}

#[tauri::command]
pub async fn review_project_item(
    state: State<'_, Store>,
    id: String,
    operation: String,
    digest: Option<String>,
    token: Option<String>,
) -> Response<Value> {
    if token.is_some() {
        return respond(state.review_action(&id, &operation, digest.as_deref(), token.as_deref()));
    }
    respond(state.review_item(&id, &operation, digest.as_deref()))
}

#[tauri::command]
pub async fn project_record(state: State<'_, Store>) -> Response<Value> {
    respond(state.project_record())
}

#[tauri::command]
pub async fn attach_work_file(
    app: AppHandle,
    state: State<'_, Store>,
    source_id: String,
) -> Response<bool> {
    let selection = app
        .dialog()
        .file()
        .add_filter(
            "产出文件",
            &[
                "pdf", "txt", "md", "csv", "docx", "pptx", "xlsx", "mp4", "mov", "png", "jpg",
                "jpeg", "webp",
            ],
        )
        .blocking_pick_file();
    if let Some(file) = selection {
        let path = file.into_path().map_err(|e| e.to_string())?;
        respond(state.attach_file(&source_id, &path))?;
        return Ok(true);
    }
    Ok(false)
}

#[tauri::command]
pub async fn file_review(
    state: State<'_, Store>,
    entry_id: String,
    complete: bool,
) -> Response<()> {
    respond(state.file_review(&entry_id, complete))
}

#[tauri::command]
pub fn agent_keys(state: State<'_, Store>) -> Response<Value> {
    respond(state.agents())
}
#[tauri::command]
pub fn issue_agent_key(state: State<'_, Store>, name: String) -> Response<String> {
    respond(state.inner().issue(&name))
}
#[tauri::command]
pub fn revoke_agent_key(state: State<'_, Store>, id: String) -> Response<()> {
    respond(state.revoke(&id))
}

#[tauri::command]
pub fn change_api_port(state: State<'_, Store>, port: u16) -> Response<Value> {
    respond(state.inner().change_api_port(port))
}
