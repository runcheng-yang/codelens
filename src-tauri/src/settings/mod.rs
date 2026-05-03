use crate::error::{AppError, AppResult};
use serde::{Deserialize, Serialize};
use std::path::{Path, PathBuf};

#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "kebab-case")]
pub enum ModelId {
    #[serde(rename = "deepseek-v4-flash", alias = "deepseek-chat")]
    DeepseekV4Flash,
    #[serde(rename = "deepseek-v4-pro", alias = "deepseek-reasoner")]
    DeepseekV4Pro,
}

impl ModelId {
    pub fn api_name(&self) -> &'static str {
        match self {
            ModelId::DeepseekV4Flash => "deepseek-v4-flash",
            ModelId::DeepseekV4Pro => "deepseek-v4-pro",
        }
    }
}

impl Default for ModelId {
    fn default() -> Self {
        ModelId::DeepseekV4Flash
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct AppSettings {
    pub api_key_configured: bool,
    pub default_model: ModelId,
    pub base_url: String,
    pub parallelism: u32,
    pub cost_budget_usd: Option<f64>,
}

impl Default for AppSettings {
    fn default() -> Self {
        Self {
            api_key_configured: false,
            default_model: ModelId::default(),
            base_url: "https://api.deepseek.com/v1".to_string(),
            parallelism: 6,
            cost_budget_usd: None,
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
struct PersistedSettings {
    #[serde(default)]
    base_url: Option<String>,
    #[serde(default)]
    default_model: Option<ModelId>,
    #[serde(default)]
    parallelism: Option<u32>,
    #[serde(default)]
    cost_budget_usd: Option<f64>,
    #[serde(default)]
    api_key: Option<String>,
}

pub struct SettingsStore {
    settings_path: PathBuf,
    secret_path: PathBuf,
    pub settings: AppSettings,
    pub api_key: Option<String>,
}

impl SettingsStore {
    pub fn load(data_dir: &Path) -> AppResult<Self> {
        let settings_path = data_dir.join("settings.json");
        let secret_path = data_dir.join("secret.json");

        let mut store = Self {
            settings_path: settings_path.clone(),
            secret_path: secret_path.clone(),
            settings: AppSettings::default(),
            api_key: None,
        };

        if settings_path.exists() {
            let raw = std::fs::read_to_string(&settings_path)?;
            let p: PersistedSettings = serde_json::from_str(&raw).unwrap_or_default();
            if let Some(b) = p.base_url {
                store.settings.base_url = b;
            }
            if let Some(m) = p.default_model {
                store.settings.default_model = m;
            }
            if let Some(par) = p.parallelism {
                store.settings.parallelism = par;
            }
            if let Some(c) = p.cost_budget_usd {
                store.settings.cost_budget_usd = Some(c);
            }
        }

        if secret_path.exists() {
            let raw = std::fs::read_to_string(&secret_path)?;
            let s: serde_json::Value = serde_json::from_str(&raw).unwrap_or_default();
            if let Some(k) = s.get("api_key").and_then(|v| v.as_str()) {
                if !k.is_empty() {
                    store.api_key = Some(k.to_string());
                    store.settings.api_key_configured = true;
                }
            }
        }

        Ok(store)
    }

    pub fn save(&mut self, settings: AppSettings, api_key: Option<String>) -> AppResult<()> {
        let mut new_settings = settings;
        if api_key.is_some() {
            new_settings.api_key_configured = true;
        } else {
            new_settings.api_key_configured = self.settings.api_key_configured;
        }

        let p = serde_json::json!({
            "baseUrl": new_settings.base_url,
            "defaultModel": new_settings.default_model,
            "parallelism": new_settings.parallelism,
            "costBudgetUsd": new_settings.cost_budget_usd,
        });
        std::fs::write(&self.settings_path, serde_json::to_string_pretty(&p)?)?;

        if let Some(key) = api_key {
            let s = serde_json::json!({ "api_key": key });
            std::fs::write(&self.secret_path, serde_json::to_string(&s)?)?;
            self.api_key = Some(key);
            new_settings.api_key_configured = true;
        }

        self.settings = new_settings;
        Ok(())
    }

    pub fn require_api_key(&self) -> AppResult<&str> {
        self.api_key
            .as_deref()
            .ok_or_else(|| AppError::BadRequest("API Key 未配置".to_string()))
    }
}
