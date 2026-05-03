use crate::ai::orchestrator::{LearningPathJson, Orchestrator, ProgressCb, ProgressEvent, ProjectSummaryJson};
use crate::ai::DeepSeekClient;
use crate::cache::{ProjectMeta, now_ms};
use crate::error::{AppError, AppResult};
use crate::repo::{self, FileTreeNode};
use crate::settings::{AppSettings, ModelId};
use crate::state::AppState;
use rusqlite::params;
use serde::{Deserialize, Serialize};
use std::path::PathBuf;
use std::sync::Arc;
use tauri::{ipc::Channel, State};

// =============== SETTINGS ===============

#[tauri::command]
pub async fn get_settings(state: State<'_, AppState>) -> AppResult<AppSettings> {
    let s = state.settings.read().settings.clone();
    Ok(s)
}

#[tauri::command]
pub async fn save_settings(
    state: State<'_, AppState>,
    settings: AppSettings,
    api_key: Option<String>,
) -> AppResult<()> {
    let mut store = state.settings.write();
    store.save(settings, api_key)?;
    Ok(())
}

#[tauri::command]
pub async fn test_api_key(
    state: State<'_, AppState>,
    api_key: String,
    model: ModelId,
) -> AppResult<bool> {
    let base_url = state.settings.read().settings.base_url.clone();
    let client = DeepSeekClient::new(state.http.clone(), base_url, api_key);
    let messages = vec![crate::ai::ChatMessage::user("ping")];
    match client.complete(model, &messages, false, Some(8)).await {
        Ok(_) => Ok(true),
        Err(e) => {
            tracing::warn!("test_api_key failed: {e}");
            Ok(false)
        }
    }
}

// =============== REPO LOAD ===============

#[tauri::command]
pub async fn load_from_github(
    state: State<'_, AppState>,
    url: String,
    branch: Option<String>,
) -> AppResult<String> {
    let mut gref = repo::github::parse_github_url(&url)?;
    if let Some(b) = branch {
        gref.branch = Some(b);
    }
    let resolved_branch = repo::github::resolve_default_branch(&state.http, &gref).await?;
    let sha = repo::github::resolve_commit_sha(&state.http, &gref, &resolved_branch)
        .await
        .unwrap_or_else(|_| resolved_branch.clone());

    let project_id = repo::project_id_for_github(&gref.owner, &gref.repo, &sha);
    let project_dir = state.ensure_project_dir(&project_id)?;
    let source_dir = project_dir.join("source");
    let zip_path = project_dir.join("download.zip");

    if !source_dir.exists() {
        repo::github::download_zipball(&state.http, &gref, &resolved_branch, &zip_path).await?;
        repo::zip_loader::extract_into(&zip_path, &source_dir)?;
        let _ = std::fs::remove_file(&zip_path);
    }

    let files = repo::walk_project(&source_dir)?;
    let name = format!("{}/{}", gref.owner, gref.repo);
    state
        .db
        .upsert_project(&project_id, &name, "github", &url, &sha)?;
    persist_files(&state, &project_id, &files)?;
    Ok(project_id)
}

#[tauri::command]
pub async fn load_from_zip(
    state: State<'_, AppState>,
    zip_path: String,
) -> AppResult<String> {
    let zip_path_buf = PathBuf::from(&zip_path);
    if !zip_path_buf.exists() {
        return Err(AppError::BadRequest("ZIP 文件不存在".into()));
    }
    let sha = repo::zip_loader::sha256_of_file(&zip_path_buf)?;
    let project_id = repo::project_id_for_zip(&sha);
    let project_dir = state.ensure_project_dir(&project_id)?;
    let source_dir = project_dir.join("source");
    if !source_dir.exists() {
        repo::zip_loader::extract_into(&zip_path_buf, &source_dir)?;
    }
    let files = repo::walk_project(&source_dir)?;
    let name = zip_path_buf
        .file_stem()
        .and_then(|s| s.to_str())
        .unwrap_or("zip-project")
        .to_string();
    state
        .db
        .upsert_project(&project_id, &name, "zip", &zip_path, &sha)?;
    persist_files(&state, &project_id, &files)?;
    Ok(project_id)
}

#[tauri::command]
pub async fn load_from_local_dir(
    state: State<'_, AppState>,
    dir_path: String,
) -> AppResult<String> {
    let dir = PathBuf::from(&dir_path);
    if !dir.exists() || !dir.is_dir() {
        return Err(AppError::BadRequest("目录不存在".into()));
    }
    let project_id = repo::project_id_for_dir(&dir)?;
    state.ensure_project_dir(&project_id)?;

    // Symlink-or-copy: keep original dir as-is, just remember its absolute path.
    // We store an alias file pointing to the source.
    let source_dir_alias = state.projects_dir.join(&project_id).join("source-link");
    if source_dir_alias.exists() {
        let _ = std::fs::remove_file(&source_dir_alias);
    }
    repo::save_text(&source_dir_alias, &dir.to_string_lossy())?;

    let files = repo::walk_project(&dir)?;
    let name = repo::project_name_from_path(&dir);
    state
        .db
        .upsert_project(&project_id, &name, "local", &dir_path, "local")?;
    persist_files(&state, &project_id, &files)?;
    Ok(project_id)
}

#[tauri::command]
pub async fn open_cached_project(
    state: State<'_, AppState>,
    project_id: String,
) -> AppResult<ProjectMeta> {
    let meta = state
        .db
        .get_project(&project_id)?
        .ok_or_else(|| AppError::NotFound("项目未找到".into()))?;
    state.db.touch_project(&project_id)?;
    Ok(meta)
}

#[tauri::command]
pub async fn list_recent_projects(state: State<'_, AppState>) -> AppResult<Vec<ProjectMeta>> {
    state.db.list_recent_projects(20)
}

#[tauri::command]
pub async fn delete_project(
    state: State<'_, AppState>,
    project_id: String,
) -> AppResult<()> {
    state.db.delete_project(&project_id)?;
    let dir = state.projects_dir.join(&project_id);
    if dir.exists() {
        let _ = std::fs::remove_dir_all(&dir);
    }
    Ok(())
}

#[tauri::command]
pub async fn list_file_tree(
    state: State<'_, AppState>,
    project_id: String,
) -> AppResult<FileTreeNode> {
    let conn = state.db.pool.get()?;
    let mut stmt = conn.prepare(
        "SELECT rel_path, lang, size FROM files WHERE project_id = ?1 ORDER BY rel_path ASC",
    )?;
    let rows = stmt.query_map(params![project_id], |row| {
        Ok(repo::DiscoveredFile {
            rel_path: row.get::<_, String>(0)?,
            lang: row.get::<_, Option<String>>(1)?,
            size: row.get::<_, i64>(2)? as u64,
            sha256: String::new(),
            is_code: false,
        })
    })?;
    let mut files: Vec<repo::DiscoveredFile> = Vec::new();
    for r in rows {
        files.push(r?);
    }
    let project = state
        .db
        .get_project(&project_id)?
        .ok_or_else(|| AppError::NotFound("项目未找到".into()))?;
    Ok(repo::build_tree(&files, &project.name))
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct FileContent {
    pub content: String,
    pub language: Option<String>,
}

#[tauri::command]
pub async fn read_file(
    state: State<'_, AppState>,
    project_id: String,
    rel_path: String,
) -> AppResult<FileContent> {
    let source = resolve_source_dir(&state.projects_dir, &project_id)?;
    let path = AppState::safe_join(&source, &rel_path)?;
    let content = repo::read_text_safely(&path)?;
    let lang = repo::detect_lang(&rel_path);
    Ok(FileContent { content, language: lang })
}

// =============== AI ANALYSIS ===============

#[tauri::command]
pub async fn run_full_analysis(
    state: State<'_, AppState>,
    project_id: String,
    on_progress: tauri::ipc::Channel<ProgressEvent>,
) -> AppResult<()> {
    // Extract everything from state upfront so parking_lot guards drop before .await
    let db = state.db.clone();
    let http = state.http.clone();
    let projects_dir = state.projects_dir.clone();
    let (api_key, base_url, model, parallelism) = {
        let g = state.settings.read();
        let api = g.require_api_key().map(|s| s.to_string()).ok();
        (api, g.settings.base_url.clone(), g.settings.default_model, g.settings.parallelism as usize)
    };
    let api_key = api_key.ok_or_else(|| AppError::BadRequest("API Key 未配置".into()))?;

    let source_dir = resolve_source_dir(&projects_dir, &project_id)?;
    let client = Arc::new(DeepSeekClient::new(http, base_url, api_key));

    // Build progress callback that forwards to the Tauri Channel
    let progress_cb: ProgressCb = Some(Box::new(move |stage: &str, message: &str, percent: f64| {
        let _ = on_progress.send(ProgressEvent {
            stage: stage.to_string(),
            message: message.to_string(),
            percent,
        });
    }));

    let orch = Orchestrator {
        db,
        client,
        project_id: project_id.clone(),
        source_dir,
        default_model: model,
        parallelism: parallelism.max(1),
        progress: progress_cb,
    };
    orch.run_full().await?;
    Ok(())
}

#[tauri::command]
pub async fn analyze_file(
    state: State<'_, AppState>,
    project_id: String,
    rel_path: String,
    deep: bool,
    on_chunk: Channel<String>,
) -> AppResult<()> {
    let (api_key, base_url, chat_model) = {
        let g = state.settings.read();
        let api = g.require_api_key().map(|s| s.to_string()).ok();
        (api, g.settings.base_url.clone(), g.settings.default_model)
    };
    let api_key = api_key.ok_or_else(|| AppError::BadRequest("API Key 未配置".into()))?;
    let model = if deep {
        ModelId::DeepseekV4Pro
    } else {
        chat_model
    };
    let client = DeepSeekClient::new(state.http.clone(), base_url, api_key);

    let source = resolve_source_dir(&state.projects_dir, &project_id)?;
    let path = AppState::safe_join(&source, &rel_path)?;
    let content = repo::read_text_safely(&path)?;
    let lang = repo::detect_lang(&rel_path).unwrap_or_else(|| "text".into());
    let body = crate::ai::budget_slice(&content, 12_000);

    let conn = state.db.pool.get()?;
    let project_summary: Option<String> = conn
        .query_row(
            "SELECT content_json FROM project_summaries WHERE project_id = ?1",
            params![project_id],
            |row| row.get::<_, String>(0),
        )
        .ok();
    let file_summary: Option<String> = conn
        .query_row(
            "SELECT summary FROM file_summaries WHERE project_id = ?1 AND rel_path = ?2",
            params![project_id, rel_path],
            |row| row.get::<_, String>(0),
        )
        .ok();
    drop(conn);

    let user = crate::ai::prompts::file_deep_analysis_user(
        &rel_path,
        project_summary.as_deref(),
        file_summary.as_deref(),
        &body,
        &lang,
    );
    let messages = vec![
        crate::ai::ChatMessage::system(crate::ai::prompts::FILE_DEEP_ANALYSIS_SYSTEM),
        crate::ai::ChatMessage::user(user),
    ];

    client
        .complete_stream(model, &messages, |chunk| {
            let _ = on_chunk.send(chunk.to_string());
        })
        .await?;
    Ok(())
}

#[tauri::command]
pub async fn chat_new(
    state: State<'_, AppState>,
    project_id: String,
) -> AppResult<String> {
    let id = uuid_string();
    let conn = state.db.pool.get()?;
    conn.execute(
        "INSERT INTO chat_conversations (id, project_id, created_at) VALUES (?1, ?2, ?3)",
        params![id, project_id, now_ms()],
    )?;
    Ok(id)
}

#[derive(Debug, Serialize)]
pub struct ChatChunk {
    pub delta: String,
}

#[tauri::command]
pub async fn chat_send(
    state: State<'_, AppState>,
    project_id: String,
    conversation_id: String,
    message: String,
    context_files: Vec<String>,
    model: ModelId,
    on_chunk: Channel<ChatChunk>,
) -> AppResult<String> {
    let (api_key, base_url) = {
        let g = state.settings.read();
        let api = g.require_api_key().map(|s| s.to_string()).ok();
        (api, g.settings.base_url.clone())
    };
    let api_key = api_key.ok_or_else(|| AppError::BadRequest("API Key 未配置".into()))?;
    let client = DeepSeekClient::new(state.http.clone(), base_url, api_key);

    // Persist user msg
    {
        let conn = state.db.pool.get()?;
        conn.execute(
            "INSERT INTO chat_messages (id, conversation_id, role, content, created_at) VALUES (?1, ?2, ?3, ?4, ?5)",
            params![uuid_string(), conversation_id, "user", message, now_ms()],
        )?;
    }

    // Build context: project summary + pinned files content + bm25 hits
    let conn = state.db.pool.get()?;
    let project_summary: Option<String> = conn
        .query_row(
            "SELECT content_json FROM project_summaries WHERE project_id = ?1",
            params![project_id],
            |row| row.get::<_, String>(0),
        )
        .ok();
    drop(conn);

    let source = resolve_source_dir(&state.projects_dir, &project_id)?;
    let mut pinned: Vec<(String, String)> = Vec::new();
    for p in &context_files {
        if let Ok(joined) = AppState::safe_join(&source, p) {
            if let Ok(c) = repo::read_text_safely(&joined) {
                let truncated = crate::ai::budget_slice(&c, 4000);
                pinned.push((p.clone(), truncated));
            }
        }
    }

    let bm25: Vec<(String, String)> =
        bm25_hits_for(&state, &project_id, &message, 5).unwrap_or_default();

    let context = crate::ai::prompts::chat_context(
        project_summary.as_deref(),
        &pinned,
        &bm25,
    );

    // Pull recent history
    let mut history = Vec::new();
    {
        let conn = state.db.pool.get()?;
        let mut stmt = conn.prepare(
            "SELECT role, content FROM chat_messages WHERE conversation_id = ?1 ORDER BY created_at ASC",
        )?;
        let rows = stmt.query_map(params![conversation_id], |row| {
            Ok((row.get::<_, String>(0)?, row.get::<_, String>(1)?))
        })?;
        for r in rows {
            let (role, content) = r?;
            history.push(crate::ai::ChatMessage {
                role,
                content,
            });
        }
    }

    let mut messages = vec![crate::ai::ChatMessage::system(format!(
        "{}\n\n{}",
        crate::ai::prompts::CHAT_SYSTEM,
        crate::ai::budget_slice(&context, 16_000)
    ))];
    messages.extend(history);

    // Persist empty assistant placeholder
    let assistant_id = uuid_string();
    {
        let conn = state.db.pool.get()?;
        conn.execute(
            "INSERT INTO chat_messages (id, conversation_id, role, content, created_at) VALUES (?1, ?2, ?3, ?4, ?5)",
            params![assistant_id, conversation_id, "assistant", "", now_ms()],
        )?;
    }

    let mut full = String::new();
    client
        .complete_stream(model, &messages, |chunk| {
            full.push_str(chunk);
            let _ = on_chunk.send(ChatChunk {
                delta: chunk.to_string(),
            });
        })
        .await?;

    {
        let conn = state.db.pool.get()?;
        conn.execute(
            "UPDATE chat_messages SET content = ?2 WHERE id = ?1",
            params![assistant_id, full],
        )?;
    }
    Ok(assistant_id)
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ChatHistoryMsg {
    pub id: String,
    pub role: String,
    pub content: String,
    pub created_at: i64,
}

#[tauri::command]
pub async fn chat_history(
    state: State<'_, AppState>,
    conversation_id: String,
) -> AppResult<Vec<ChatHistoryMsg>> {
    let conn = state.db.pool.get()?;
    let mut stmt = conn.prepare(
        "SELECT id, role, content, created_at FROM chat_messages WHERE conversation_id = ?1 ORDER BY created_at ASC",
    )?;
    let rows = stmt.query_map(params![conversation_id], |row| {
        Ok(ChatHistoryMsg {
            id: row.get(0)?,
            role: row.get(1)?,
            content: row.get(2)?,
            created_at: row.get(3)?,
        })
    })?;
    let mut out = Vec::new();
    for r in rows {
        out.push(r?);
    }
    Ok(out)
}

// =============== CACHE QUERIES ===============

#[tauri::command]
pub async fn get_project_summary(
    state: State<'_, AppState>,
    project_id: String,
) -> AppResult<Option<ProjectSummaryJson>> {
    let conn = state.db.pool.get()?;
    let res: Option<String> = conn
        .query_row(
            "SELECT content_json FROM project_summaries WHERE project_id = ?1",
            params![project_id],
            |row| row.get::<_, String>(0),
        )
        .ok();
    Ok(res.and_then(|s| serde_json::from_str(&s).ok()))
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct FileSummaryDto {
    pub path: String,
    pub one_liner: String,
    pub summary: Option<String>,
    pub key_symbols: Option<Vec<String>>,
    pub external_deps: Option<Vec<String>>,
}

#[tauri::command]
pub async fn get_file_summary(
    state: State<'_, AppState>,
    project_id: String,
    rel_path: String,
) -> AppResult<Option<FileSummaryDto>> {
    let conn = state.db.pool.get()?;
    let res: Option<(String, String, String, String)> = conn
        .query_row(
            "SELECT one_liner, COALESCE(summary, ''), COALESCE(key_symbols, '[]'), COALESCE(external_deps, '[]') FROM file_summaries WHERE project_id = ?1 AND rel_path = ?2",
            params![project_id, rel_path],
            |row| Ok((row.get::<_, String>(0)?, row.get::<_, String>(1)?, row.get::<_, String>(2)?, row.get::<_, String>(3)?)),
        )
        .ok();
    Ok(res.map(|(ol, sum, sym, ext)| FileSummaryDto {
        path: rel_path,
        one_liner: ol,
        summary: if sum.is_empty() { None } else { Some(sum) },
        key_symbols: serde_json::from_str(&sym).ok(),
        external_deps: serde_json::from_str(&ext).ok(),
    }))
}

#[tauri::command]
pub async fn get_all_file_summaries(
    state: State<'_, AppState>,
    project_id: String,
) -> AppResult<Vec<FileSummaryDto>> {
    let conn = state.db.pool.get()?;
    let mut stmt = conn.prepare(
        "SELECT rel_path, one_liner, COALESCE(summary, ''), COALESCE(key_symbols, '[]'), COALESCE(external_deps, '[]') FROM file_summaries WHERE project_id = ?1",
    )?;
    let rows = stmt.query_map(params![project_id], |row| {
        Ok(FileSummaryDto {
            path: row.get::<_, String>(0)?,
            one_liner: row.get::<_, String>(1)?,
            summary: {
                let s: String = row.get(2)?;
                if s.is_empty() {
                    None
                } else {
                    Some(s)
                }
            },
            key_symbols: serde_json::from_str(&row.get::<_, String>(3)?).ok(),
            external_deps: serde_json::from_str(&row.get::<_, String>(4)?).ok(),
        })
    })?;
    let mut out = Vec::new();
    for r in rows {
        out.push(r?);
    }
    Ok(out)
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct GraphNodeDto {
    pub id: String,
    pub label: String,
    pub in_degree: i64,
    pub out_degree: i64,
    pub lang: Option<String>,
    pub one_liner: Option<String>,
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct GraphEdgeDto {
    pub from: String,
    pub to: String,
    pub kind: String,
}

#[derive(Debug, Serialize)]
pub struct DepGraphDto {
    pub nodes: Vec<GraphNodeDto>,
    pub edges: Vec<GraphEdgeDto>,
}

#[tauri::command]
pub async fn get_dep_graph(
    state: State<'_, AppState>,
    project_id: String,
) -> AppResult<DepGraphDto> {
    let conn = state.db.pool.get()?;
    let mut stmt = conn.prepare(
        "SELECT f.rel_path, f.in_degree, f.out_degree, f.lang, COALESCE(s.one_liner, '') FROM files f
         LEFT JOIN file_summaries s ON s.project_id = f.project_id AND s.rel_path = f.rel_path
         WHERE f.project_id = ?1 AND (f.in_degree > 0 OR f.out_degree > 0)
         ORDER BY f.in_degree DESC, f.rel_path ASC
         LIMIT 200",
    )?;
    let rows = stmt.query_map(params![project_id], |row| {
        Ok(GraphNodeDto {
            id: row.get::<_, String>(0)?,
            label: String::new(),
            in_degree: row.get(1)?,
            out_degree: row.get(2)?,
            lang: row.get::<_, Option<String>>(3)?,
            one_liner: {
                let s: String = row.get(4)?;
                if s.is_empty() { None } else { Some(s) }
            },
        })
    })?;
    let mut nodes: Vec<GraphNodeDto> = rows.collect::<Result<_, _>>()?;
    for n in &mut nodes {
        n.label = std::path::Path::new(&n.id)
            .file_name()
            .and_then(|s| s.to_str())
            .unwrap_or(&n.id)
            .to_string();
    }
    let node_ids: std::collections::HashSet<String> =
        nodes.iter().map(|n| n.id.clone()).collect();

    let mut estmt = conn.prepare(
        "SELECT from_path, to_path, kind FROM edges WHERE project_id = ?1",
    )?;
    let erows = estmt.query_map(params![project_id], |row| {
        Ok(GraphEdgeDto {
            from: row.get(0)?,
            to: row.get(1)?,
            kind: row.get(2)?,
        })
    })?;
    let mut edges: Vec<GraphEdgeDto> = Vec::new();
    for r in erows {
        let e = r?;
        if node_ids.contains(&e.from) && node_ids.contains(&e.to) {
            edges.push(e);
        }
    }
    Ok(DepGraphDto { nodes, edges })
}

#[tauri::command]
pub async fn get_learning_path(
    state: State<'_, AppState>,
    project_id: String,
) -> AppResult<Option<LearningPathJson>> {
    let conn = state.db.pool.get()?;
    let res: Option<String> = conn
        .query_row(
            "SELECT content_json FROM learning_paths WHERE project_id = ?1",
            params![project_id],
            |row| row.get::<_, String>(0),
        )
        .ok();
    Ok(res.and_then(|s| serde_json::from_str(&s).ok()))
}

// =============== SEARCH ===============

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct SearchHit {
    pub path: String,
    pub score: f64,
    pub snippet: String,
    pub symbols: Option<Vec<String>>,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum SearchModeDto {
    #[serde(rename = "lexical")]
    Lexical,
    #[serde(rename = "semantic")]
    Semantic,
}

#[tauri::command]
pub async fn search_query(
    state: State<'_, AppState>,
    project_id: String,
    query: String,
    mode: String,
    limit: u32,
) -> AppResult<Vec<SearchHit>> {
    let lim = limit.clamp(1, 100) as i64;
    let mut hits = bm25_search(&state, &project_id, &query, lim)?;

    if mode == "semantic" && !hits.is_empty() {
        // Re-rank with LLM — extract values BEFORE .await to avoid parking_lot guard across await
        let (api_key, base_url, model) = {
            let guard = state.settings.read();
            let api = guard.require_api_key().ok().map(|s| s.to_string());
            (api, guard.settings.base_url.clone(), guard.settings.default_model)
        };
        if let Some(api_key) = api_key {
            let client = DeepSeekClient::new(state.http.clone(), base_url, api_key);
            let candidates: Vec<String> = hits
                .iter()
                .take(20)
                .map(|h| format!("- {}: {}", h.path, h.snippet.chars().take(160).collect::<String>()))
                .collect();
            let prompt = format!(
                "用户在代码库里搜索：{query}\n\n候选文件 (按 BM25 排序)：\n{}\n\n请按相关度从高到低重新排序，输出 JSON: {{\"order\": [\"path1\", \"path2\", ...]}}",
                candidates.join("\n")
            );
            let messages = vec![
                crate::ai::ChatMessage::system("你帮助按语义相关性重排候选代码文件。"),
                crate::ai::ChatMessage::user(prompt),
            ];
            if let Ok((text, _)) = client.complete(model, &messages, true, Some(800)).await {
                if let Ok(v) = serde_json::from_str::<serde_json::Value>(&text) {
                    if let Some(order) = v.get("order").and_then(|x| x.as_array()) {
                        let order_paths: Vec<String> = order
                            .iter()
                            .filter_map(|p| p.as_str().map(String::from))
                            .collect();
                        hits.sort_by_key(|h| {
                            order_paths
                                .iter()
                                .position(|p| p == &h.path)
                                .unwrap_or(usize::MAX)
                        });
                    }
                }
            }
        }
    }
    Ok(hits)
}

fn bm25_search(
    state: &State<'_, AppState>,
    project_id: &str,
    query: &str,
    limit: i64,
) -> AppResult<Vec<SearchHit>> {
    let conn = state.db.pool.get()?;
    // Use FTS5 MATCH; quote to avoid syntax issues with operators
    let safe_query = sanitize_fts_query(query);
    if safe_query.is_empty() {
        return Ok(Vec::new());
    }
    let mut stmt = conn.prepare(
        "SELECT rel_path, snippet(file_search, 4, '«', '»', '…', 12), bm25(file_search), symbols
         FROM file_search
         WHERE project_id = ?1 AND file_search MATCH ?2
         ORDER BY bm25(file_search) ASC
         LIMIT ?3",
    )?;
    let rows = stmt.query_map(params![project_id, safe_query, limit], |row| {
        Ok(SearchHit {
            path: row.get::<_, String>(0)?,
            snippet: row.get::<_, String>(1)?,
            score: row.get::<_, f64>(2)?,
            symbols: serde_json::from_str(&row.get::<_, String>(3)?).ok(),
        })
    })?;
    let mut out = Vec::new();
    for r in rows {
        out.push(r?);
    }
    Ok(out)
}

fn sanitize_fts_query(q: &str) -> String {
    let trimmed = q.trim();
    if trimmed.is_empty() {
        return String::new();
    }
    // Wrap each token in double quotes to avoid FTS5 operator interpretation
    trimmed
        .split_whitespace()
        .map(|w| {
            let cleaned: String = w
                .chars()
                .filter(|c| !"\"()'".contains(*c))
                .collect();
            format!("\"{cleaned}\"")
        })
        .collect::<Vec<_>>()
        .join(" ")
}

fn bm25_hits_for(
    state: &State<'_, AppState>,
    project_id: &str,
    query: &str,
    limit: i64,
) -> AppResult<Vec<(String, String)>> {
    Ok(bm25_search(state, project_id, query, limit)?
        .into_iter()
        .map(|h| (h.path, h.snippet))
        .collect())
}

// =============== HELPERS ===============

fn persist_files(
    state: &State<'_, AppState>,
    project_id: &str,
    files: &[repo::DiscoveredFile],
) -> AppResult<()> {
    state.db.clear_files(project_id)?;
    let mut conn = state.db.pool.get()?;
    let tx = conn.transaction()?;
    {
        let mut stmt = tx.prepare(
            "INSERT INTO files (project_id, rel_path, lang, size, sha256) VALUES (?1, ?2, ?3, ?4, ?5)",
        )?;
        for f in files {
            stmt.execute(params![
                project_id,
                f.rel_path,
                f.lang,
                f.size as i64,
                f.sha256
            ])?;
        }
    }
    tx.commit()?;
    Ok(())
}

fn resolve_source_dir(projects_dir: &std::path::Path, project_id: &str) -> AppResult<PathBuf> {
    let project_dir = projects_dir.join(project_id);
    let direct = project_dir.join("source");
    if direct.exists() {
        return Ok(direct);
    }
    let alias = project_dir.join("source-link");
    if alias.exists() {
        let resolved = std::fs::read_to_string(&alias)?;
        return Ok(PathBuf::from(resolved.trim()));
    }
    Err(AppError::NotFound("项目源码目录未找到".into()))
}

fn uuid_string() -> String {
    use sha2::{Digest, Sha256};
    let nanos = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_nanos())
        .unwrap_or(0);
    let mut hasher = Sha256::new();
    hasher.update(nanos.to_le_bytes());
    hex::encode(hasher.finalize())[..32].to_string()
}
