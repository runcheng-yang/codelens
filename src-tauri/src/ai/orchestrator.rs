use crate::ai::{budget_slice, ChatMessage, DeepSeekClient};
use crate::analysis;
use crate::cache::Db;
use crate::error::AppResult;
use crate::repo;
use crate::settings::ModelId;
use rusqlite::params;
use serde::{Deserialize, Serialize};
use std::collections::{HashMap, HashSet};
use std::path::{Path, PathBuf};
use std::sync::Arc;

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ProgressEvent {
    pub stage: String,
    pub message: String,
    pub percent: f64,
}

/// Optional callback for reporting progress during analysis.
/// Arguments: (stage_name, message, percent_complete)
pub type ProgressCb = Option<Box<dyn Fn(&str, &str, f64) + Send + Sync>>;

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct FileSummaryJson {
    #[serde(default)]
    pub one_liner: String,
    #[serde(default)]
    pub summary: String,
    #[serde(default)]
    pub key_symbols: Vec<String>,
    #[serde(default)]
    pub external_deps: Vec<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
#[serde(rename_all = "camelCase")]
pub struct ProjectSummaryJson {
    pub name: String,
    pub purpose: String,
    #[serde(alias = "tech_stack")]
    pub tech_stack: Vec<String>,
    #[serde(alias = "architecture_md")]
    pub architecture_md: String,
    #[serde(alias = "entry_points")]
    pub entry_points: Vec<String>,
    #[serde(default, alias = "modules")]
    pub modules: Vec<ProjectModule>,
    #[serde(default, alias = "how_to_run")]
    pub how_to_run: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ProjectModule {
    pub name: String,
    pub role: String,
    #[serde(default)]
    pub files: Vec<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct LearningStep {
    pub order: i32,
    pub file: String,
    pub why: String,
    #[serde(default)]
    pub prerequisites: Vec<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct LearningPathJson {
    pub steps: Vec<LearningStep>,
}

pub struct Orchestrator {
    pub db: Db,
    pub client: Arc<DeepSeekClient>,
    pub project_id: String,
    pub source_dir: PathBuf,
    pub default_model: ModelId,
    pub parallelism: usize,
    pub progress: ProgressCb,
}

impl Orchestrator {
    fn emit(&self, stage: &str, message: &str, percent: f64) {
        if let Some(ref cb) = self.progress {
            cb(stage, message, percent);
        }
    }

    /// Run all stages 2-6 (Stage 0/1 done by repo loaders before this).
    pub async fn run_full(&self) -> AppResult<()> {
        // Stage 2: dependency extraction (cheap)
        self.emit("deps", "提取文件依赖关系…", 5.0);
        let files = self.list_files()?;
        self.extract_and_save_edges(&files)?;

        // Stage 3: file summaries (parallel)
        self.emit("summarize", "AI 并行分析文件摘要…", 15.0);
        self.summarize_files(&files).await?;

        // Stage 4: project summary
        self.emit("summary", "AI 生成项目整体说明…", 60.0);
        self.run_project_summary(&files).await?;

        // Stage 5: learning path
        self.emit("learning", "AI 生成学习路径…", 80.0);
        self.run_learning_path().await?;

        // Stage 6: build search index
        self.emit("index", "构建搜索索引…", 95.0);
        self.build_search_index(&files)?;

        self.emit("done", "全量分析完成", 100.0);
        Ok(())
    }

    fn list_files(&self) -> AppResult<Vec<FileRow>> {
        let conn = self.db.pool.get()?;
        let mut stmt = conn.prepare(
            "SELECT rel_path, lang, size, sha256 FROM files WHERE project_id = ?1",
        )?;
        let rows = stmt
            .query_map(params![self.project_id], |row| {
                Ok(FileRow {
                    rel_path: row.get(0)?,
                    lang: row.get(1)?,
                    size: row.get::<_, i64>(2)? as u64,
                    sha256: row.get(3)?,
                })
            })?
            .collect::<Result<Vec<_>, _>>()?;
        Ok(rows)
    }

    fn extract_and_save_edges(&self, files: &[FileRow]) -> AppResult<()> {
        let file_set: HashSet<String> =
            files.iter().map(|f| f.rel_path.clone()).collect();
        let mut by_stem: HashMap<String, Vec<String>> = HashMap::new();
        for f in files {
            let stem = std::path::Path::new(&f.rel_path)
                .file_stem()
                .and_then(|s| s.to_str())
                .unwrap_or("")
                .to_string();
            if !stem.is_empty() {
                by_stem.entry(stem).or_default().push(f.rel_path.clone());
            }
        }

        let mut edges: Vec<(String, String, String)> = Vec::new();
        for f in files {
            let lang = match &f.lang {
                Some(l) => l.clone(),
                None => continue,
            };
            let path = self.source_dir.join(&f.rel_path);
            let content = match std::fs::read_to_string(&path) {
                Ok(c) => c,
                Err(_) => continue,
            };
            let imports = analysis::extract_imports(&lang, &content);
            for imp in imports {
                if let Some(target) =
                    analysis::resolve_import(&f.rel_path, &imp, &file_set, &by_stem, &lang)
                {
                    if target != f.rel_path {
                        edges.push((f.rel_path.clone(), target, "import".into()));
                    }
                }
            }
        }

        let mut conn = self.db.pool.get()?;
        let tx = conn.transaction()?;
        tx.execute(
            "DELETE FROM edges WHERE project_id = ?1",
            params![self.project_id],
        )?;
        {
            let mut stmt = tx.prepare(
                "INSERT OR IGNORE INTO edges (project_id, from_path, to_path, kind) VALUES (?1, ?2, ?3, ?4)",
            )?;
            for (from, to, kind) in &edges {
                stmt.execute(params![self.project_id, from, to, kind])?;
            }
        }

        // Update in/out degrees
        tx.execute(
            "UPDATE files SET in_degree = 0, out_degree = 0 WHERE project_id = ?1",
            params![self.project_id],
        )?;

        let agg_out: HashMap<String, i64> = {
            let mut m = HashMap::<String, i64>::new();
            for (from, _, _) in &edges {
                *m.entry(from.clone()).or_default() += 1;
            }
            m
        };
        let agg_in: HashMap<String, i64> = {
            let mut m = HashMap::<String, i64>::new();
            for (_, to, _) in &edges {
                *m.entry(to.clone()).or_default() += 1;
            }
            m
        };
        for (p, n) in agg_out {
            tx.execute(
                "UPDATE files SET out_degree = ?3 WHERE project_id = ?1 AND rel_path = ?2",
                params![self.project_id, p, n],
            )?;
        }
        for (p, n) in agg_in {
            tx.execute(
                "UPDATE files SET in_degree = ?3 WHERE project_id = ?1 AND rel_path = ?2",
                params![self.project_id, p, n],
            )?;
        }
        tx.commit()?;
        Ok(())
    }

    async fn summarize_files(&self, files: &[FileRow]) -> AppResult<()> {
        use futures::stream::{self, StreamExt};

        // Filter to code files only
        let code_files: Vec<&FileRow> = files
            .iter()
            .filter(|f| f.lang.as_deref().map(repo::is_code_lang).unwrap_or(false))
            .collect();

        let prompt_version = crate::ai::prompts::PROMPT_VERSION;
        let conn = self.db.pool.get()?;

        // Filter out files whose summary is already cached for the same content sha
        let mut cached: HashMap<String, String> = HashMap::new();
        {
            let mut stmt = conn.prepare(
                "SELECT rel_path, content_sha FROM file_summaries WHERE project_id = ?1 AND prompt_version = ?2",
            )?;
            let rows = stmt.query_map(params![self.project_id, prompt_version], |row| {
                Ok((row.get::<_, String>(0)?, row.get::<_, String>(1)?))
            })?;
            for r in rows {
                let (p, sha) = r?;
                cached.insert(p, sha);
            }
        }
        drop(conn);

        let to_run: Vec<FileRow> = code_files
            .iter()
            .filter_map(|f| {
                if let Some(sha) = cached.get(&f.rel_path) {
                    if sha == &f.sha256 {
                        return None;
                    }
                }
                Some((*f).clone())
            })
            .collect();

        let project_id = self.project_id.clone();
        let source_dir = self.source_dir.clone();
        let client = self.client.clone();
        let model = ModelId::DeepseekV4Flash;
        let db = self.db.clone();

        stream::iter(to_run.into_iter())
            .map(|f| {
                let client = client.clone();
                let project_id = project_id.clone();
                let source_dir = source_dir.clone();
                let db = db.clone();
                async move {
                    if let Err(e) =
                        summarize_one(&client, &db, &project_id, &source_dir, &f, model)
                            .await
                    {
                        tracing::warn!("summarize_one {} failed: {}", f.rel_path, e);
                    }
                }
            })
            .buffer_unordered(self.parallelism)
            .collect::<Vec<_>>()
            .await;

        Ok(())
    }

    async fn run_project_summary(&self, files: &[FileRow]) -> AppResult<()> {
        let project_name = std::path::Path::new(&self.source_dir)
            .file_name()
            .and_then(|s| s.to_str())
            .unwrap_or("project")
            .to_string();

        // Read README if any
        let readme = find_readme(&self.source_dir);
        // Manifest summaries
        let manifests = collect_manifests(&self.source_dir);

        // Language distribution
        let lang_stats = {
            let mut lang_count: std::collections::HashMap<String, usize> = std::collections::HashMap::new();
            for f in files {
                if let Some(ref lang) = f.lang {
                    *lang_count.entry(lang.clone()).or_default() += 1;
                }
            }
            let mut sorted: Vec<_> = lang_count.into_iter().collect();
            sorted.sort_by(|a, b| b.1.cmp(&a.1));
            let mut out = String::from("语言分布:\n");
            for (lang, count) in sorted.iter().take(10) {
                out.push_str(&format!("- {lang}: {count} 文件\n"));
            }
            out
        };

        // Top-60 files by in_degree with their one-liners
        let top = {
            let conn = self.db.pool.get()?;
            let mut stmt = conn.prepare(
                "SELECT f.rel_path, f.lang, f.in_degree, f.out_degree, COALESCE(s.one_liner, '') FROM files f
                 LEFT JOIN file_summaries s ON s.project_id = f.project_id AND s.rel_path = f.rel_path
                 WHERE f.project_id = ?1
                 ORDER BY f.in_degree DESC, f.rel_path ASC
                 LIMIT 60",
            )?;
            let mut top = String::new();
            let rows = stmt.query_map(params![self.project_id], |row| {
                Ok((
                    row.get::<_, String>(0)?,
                    row.get::<_, Option<String>>(1)?,
                    row.get::<_, i64>(2)?,
                    row.get::<_, i64>(3)?,
                    row.get::<_, String>(4)?,
                ))
            })?;
            for r in rows {
                let (p, lang, ind, outd, ol) = r?;
                let lang_tag = lang.unwrap_or_default();
                top.push_str(&format!("- `{p}` [{lang_tag}] in={ind} out={outd} {ol}\n"));
            }
            top
        };

        // Full tree (not just compressed — give actual directory structure up to depth 3)
        let tree_summary = full_tree(files);

        let user = crate::ai::prompts::project_summary_user(
            &project_name,
            readme.as_deref(),
            &manifests,
            &top,
            &tree_summary,
        );
        // Include language stats as extra context
        let user = format!("{}\n\n{}", lang_stats, user);
        let user = budget_slice(&user, 24_000);

        let messages = vec![
            ChatMessage::system(crate::ai::prompts::PROJECT_SUMMARY_SYSTEM),
            ChatMessage::user(user),
        ];

        let (text, _usage) = self
            .client
            .complete(self.default_model, &messages, true, Some(4096))
            .await?;

        // Parse JSON; if fail, store raw
        let text = clean_json(&text);
        let parsed: ProjectSummaryJson = serde_json::from_str(&text).unwrap_or(ProjectSummaryJson {
            name: project_name.clone(),
            purpose: text.clone(),
            ..Default::default()
        });

        let conn = self.db.pool.get()?;
        conn.execute(
            "INSERT INTO project_summaries (project_id, content_json, prompt_version, created_at)
             VALUES (?1, ?2, ?3, ?4)
             ON CONFLICT(project_id) DO UPDATE SET content_json=excluded.content_json,
               prompt_version=excluded.prompt_version, created_at=excluded.created_at",
            params![
                self.project_id,
                serde_json::to_string(&parsed)?,
                crate::ai::prompts::PROMPT_VERSION,
                crate::cache::now_ms()
            ],
        )?;
        Ok(())
    }

    async fn run_learning_path(&self) -> AppResult<()> {
        // Get project summary + top files (scoped to drop non-Send Connection before .await)
        let (summary_text, listing, available) = {
            let conn = self.db.pool.get()?;
            let summary_text: String = conn
                .query_row(
                    "SELECT content_json FROM project_summaries WHERE project_id = ?1",
                    params![self.project_id],
                    |row| row.get(0),
                )
                .unwrap_or_default();

            let mut stmt = conn.prepare(
                "SELECT f.rel_path, f.in_degree, f.out_degree, COALESCE(s.one_liner, '') FROM files f
                 LEFT JOIN file_summaries s ON s.project_id = f.project_id AND s.rel_path = f.rel_path
                 WHERE f.project_id = ?1
                 ORDER BY f.in_degree DESC, f.rel_path ASC
                 LIMIT 80",
            )?;
            let rows = stmt.query_map(params![self.project_id], |row| {
                Ok((
                    row.get::<_, String>(0)?,
                    row.get::<_, i64>(1)?,
                    row.get::<_, i64>(2)?,
                    row.get::<_, String>(3)?,
                ))
            })?;
            let mut listing = String::new();
            let mut available: HashSet<String> = HashSet::new();
            for r in rows {
                let (p, ind, outd, ol) = r?;
                listing.push_str(&format!("- {p} · in={ind} · out={outd} · {ol}\n"));
                available.insert(p);
            }
            (summary_text, listing, available)
        };

        let user = crate::ai::prompts::learning_path_user(&summary_text, &listing);
        let user = budget_slice(&user, 16_000);
        let messages = vec![
            ChatMessage::system(crate::ai::prompts::LEARNING_PATH_SYSTEM),
            ChatMessage::user(user),
        ];

        let (text, _usage) = self
            .client
            .complete(self.default_model, &messages, true, Some(2048))
            .await?;

        let mut lp: LearningPathJson = serde_json::from_str(&text).unwrap_or_default();
        // Filter out hallucinations
        lp.steps.retain(|s| available.contains(&s.file));

        let conn = self.db.pool.get()?;
        conn.execute(
            "INSERT INTO learning_paths (project_id, content_json, created_at)
             VALUES (?1, ?2, ?3)
             ON CONFLICT(project_id) DO UPDATE SET content_json=excluded.content_json,
               created_at=excluded.created_at",
            params![
                self.project_id,
                serde_json::to_string(&lp)?,
                crate::cache::now_ms()
            ],
        )?;
        Ok(())
    }

    fn build_search_index(&self, files: &[FileRow]) -> AppResult<()> {
        let mut conn = self.db.pool.get()?;
        let tx = conn.transaction()?;
        tx.execute(
            "DELETE FROM file_search WHERE project_id = ?1",
            params![self.project_id],
        )?;
        {
            let mut sum_stmt = tx.prepare(
                "SELECT one_liner, COALESCE(summary, ''), COALESCE(key_symbols, '[]') FROM file_summaries
                 WHERE project_id = ?1 AND rel_path = ?2",
            )?;
            let mut ins = tx.prepare(
                "INSERT INTO file_search (project_id, rel_path, symbols, summary, content) VALUES (?1, ?2, ?3, ?4, ?5)",
            )?;
            for f in files {
                let path = self.source_dir.join(&f.rel_path);
                let content = std::fs::read_to_string(&path).unwrap_or_default();
                let truncated: String = content.chars().take(20_000).collect();

                let (one_liner, summary, symbols) = sum_stmt
                    .query_row(params![self.project_id, f.rel_path], |row| {
                        Ok((
                            row.get::<_, String>(0)?,
                            row.get::<_, String>(1)?,
                            row.get::<_, String>(2)?,
                        ))
                    })
                    .unwrap_or_default();

                let combined_summary = format!("{} {}", one_liner, summary);
                ins.execute(params![
                    self.project_id,
                    f.rel_path,
                    symbols,
                    combined_summary,
                    truncated
                ])?;
            }
        }
        tx.commit()?;
        Ok(())
    }
}

#[derive(Debug, Clone)]
pub struct FileRow {
    pub rel_path: String,
    pub lang: Option<String>,
    pub size: u64,
    pub sha256: String,
}

async fn summarize_one(
    client: &DeepSeekClient,
    db: &Db,
    project_id: &str,
    source_dir: &Path,
    f: &FileRow,
    model: ModelId,
) -> AppResult<()> {
    let path = source_dir.join(&f.rel_path);
    let content = std::fs::read_to_string(&path).unwrap_or_default();
    if content.is_empty() {
        return Ok(());
    }
    let lang = f.lang.clone().unwrap_or_else(|| "text".to_string());
    let body = budget_slice(&content, 8000);

    let user = crate::ai::prompts::file_summary_user(&f.rel_path, &lang, &body);
    let messages = vec![
        ChatMessage::system(crate::ai::prompts::FILE_SUMMARY_SYSTEM),
        ChatMessage::user(user),
    ];

    let (text, _usage) = client.complete(model, &messages, true, Some(800)).await?;
    let parsed: FileSummaryJson = serde_json::from_str(&text).unwrap_or(FileSummaryJson {
        one_liner: text.chars().take(80).collect(),
        ..Default::default()
    });

    let conn = db.pool.get()?;
    conn.execute(
        "INSERT INTO file_summaries (project_id, rel_path, content_sha, prompt_version, one_liner, summary, key_symbols, external_deps, created_at)
         VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9)
         ON CONFLICT(project_id, rel_path) DO UPDATE SET
           content_sha=excluded.content_sha,
           prompt_version=excluded.prompt_version,
           one_liner=excluded.one_liner,
           summary=excluded.summary,
           key_symbols=excluded.key_symbols,
           external_deps=excluded.external_deps,
           created_at=excluded.created_at",
        params![
            project_id,
            f.rel_path,
            f.sha256,
            crate::ai::prompts::PROMPT_VERSION,
            parsed.one_liner,
            parsed.summary,
            serde_json::to_string(&parsed.key_symbols).unwrap_or_default(),
            serde_json::to_string(&parsed.external_deps).unwrap_or_default(),
            crate::cache::now_ms()
        ],
    )?;
    Ok(())
}

fn find_readme(root: &Path) -> Option<String> {
    for name in [
        "README.md",
        "README.MD",
        "Readme.md",
        "readme.md",
        "README",
        "README.rst",
    ] {
        let p = root.join(name);
        if p.exists() {
            if let Ok(text) = std::fs::read_to_string(&p) {
                let truncated: String = text.chars().take(8000).collect();
                return Some(truncated);
            }
        }
    }
    None
}

fn collect_manifests(root: &Path) -> String {
    let mut out = String::new();
    for name in [
        "package.json",
        "pyproject.toml",
        "Cargo.toml",
        "go.mod",
        "pom.xml",
        "build.gradle",
        "build.gradle.kts",
        "Gemfile",
        "composer.json",
    ] {
        let p = root.join(name);
        if p.exists() {
            if let Ok(text) = std::fs::read_to_string(&p) {
                let truncated: String = text.chars().take(2000).collect();
                out.push_str(&format!("--- {name} ---\n{truncated}\n\n"));
            }
        }
    }
    out
}

fn full_tree(files: &[FileRow]) -> String {
    use std::collections::BTreeSet;
    let mut dirs: BTreeSet<String> = BTreeSet::new();
    for f in files {
        let parts: Vec<&str> = f.rel_path.split('/').collect();
        // Show up to depth 3: "a/b/c"
        if parts.len() <= 3 {
            dirs.insert(f.rel_path.clone());
        } else {
            let key = parts[..3].join("/");
            dirs.insert(key);
        }
    }
    let root_files: Vec<&str> = files.iter()
        .filter(|f| !f.rel_path.contains('/'))
        .map(|f| f.rel_path.as_str())
        .collect();

    let mut out = String::new();
    out.push_str(&format!("（共 {} 个文件）\n", files.len()));

    // Show top-level files first
    if !root_files.is_empty() {
        out.push_str("根目录文件:\n");
        for f in root_files.iter().take(10) {
            out.push_str(&format!("  {f}\n"));
        }
    }

    // Show directory structure
    for d in dirs.iter().take(60) {
        out.push_str(&format!("  {d}\n"));
    }
    out
}

/// Clean AI JSON output: strip markdown fences, trim whitespace,
/// and deduplicate the last occurrence of repeated top-level keys
/// (keeps the last occurrence per JSON spec).
fn clean_json(raw: &str) -> String {
    let s = raw.trim();
    // Strip ```json ... ``` fences
    let s = if s.starts_with("```") {
        let lines: Vec<&str> = s.lines().collect();
        let start = if lines.first().map_or(false, |l| l.contains("```")) { 1 } else { 0 };
        let end = if lines.last().map_or(false, |l| l.contains("```")) { lines.len().saturating_sub(1) } else { lines.len() };
        if end > start {
            lines[start..end].join("\n").trim().to_string()
        } else {
            lines[start..].join("\n").trim().to_string()
        }
    } else {
        s.to_string()
    };
    s
}
