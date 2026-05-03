use crate::cache::Db;
use crate::error::AppResult;
use crate::settings::SettingsStore;
use parking_lot::RwLock;
use std::path::{Path, PathBuf};
use std::sync::Arc;

pub struct AppState {
    pub data_dir: PathBuf,
    pub projects_dir: PathBuf,
    pub db: Db,
    pub http: reqwest::Client,
    pub settings: Arc<RwLock<SettingsStore>>,
}

impl AppState {
    pub fn new(data_dir: PathBuf) -> AppResult<Self> {
        let projects_dir = data_dir.join("projects");
        std::fs::create_dir_all(&projects_dir)?;

        let db_path = data_dir.join("app.sqlite");
        let db = Db::open(&db_path)?;

        let settings = SettingsStore::load(&data_dir)?;

        let http = reqwest::Client::builder()
            .user_agent("code-learning-tool/0.1")
            .timeout(std::time::Duration::from_secs(120))
            .build()
            .expect("http client");

        Ok(Self {
            data_dir,
            projects_dir,
            db,
            http,
            settings: Arc::new(RwLock::new(settings)),
        })
    }

    pub fn project_source_dir(&self, project_id: &str) -> PathBuf {
        self.projects_dir.join(project_id).join("source")
    }

    pub fn ensure_project_dir(&self, project_id: &str) -> AppResult<PathBuf> {
        let dir = self.projects_dir.join(project_id);
        std::fs::create_dir_all(&dir)?;
        Ok(dir)
    }

    pub fn safe_join(root: &Path, rel: &str) -> AppResult<PathBuf> {
        let candidate = root.join(rel);
        let canon_root = dunce::canonicalize(root)?;
        let canon = dunce::canonicalize(&candidate)?;
        if !canon.starts_with(&canon_root) {
            return Err(crate::error::AppError::BadRequest(format!(
                "path escape: {rel}"
            )));
        }
        Ok(canon)
    }
}
