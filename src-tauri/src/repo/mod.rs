use crate::error::{AppError, AppResult};
use ignore::WalkBuilder;
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use std::fs::File;
use std::io::{Read, Write};
use std::path::Path;

pub mod github;
pub mod zip_loader;

const SKIP_DIRS: &[&str] = &[
    "node_modules",
    "dist",
    "build",
    "target",
    ".next",
    ".nuxt",
    ".turbo",
    ".cache",
    ".venv",
    "venv",
    "__pycache__",
    ".git",
    "vendor",
    ".idea",
    ".vscode",
    "out",
    ".gradle",
    ".pytest_cache",
    ".mypy_cache",
];

const MAX_FILE_BYTES: u64 = 2 * 1024 * 1024; // 2MB hard cap
const MAX_TEXT_BYTES_NON_CODE: u64 = 256 * 1024;

const SKIP_EXTS: &[&str] = &[
    "lock", "min.js", "min.css", "map", "log",
    // images / fonts / archives
    "png", "jpg", "jpeg", "gif", "svg", "ico", "webp", "bmp", "tiff",
    "ttf", "otf", "woff", "woff2", "eot",
    "zip", "tar", "gz", "rar", "7z", "bz2",
    "mp3", "mp4", "mov", "avi", "wav", "webm", "ogg",
    "pdf", "psd", "ai",
    "jar", "class", "dll", "exe", "so", "dylib", "o", "a", "wasm",
];

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct DiscoveredFile {
    pub rel_path: String,
    pub size: u64,
    pub lang: Option<String>,
    pub sha256: String,
    pub is_code: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct FileTreeNode {
    pub name: String,
    pub path: String,
    pub is_dir: bool,
    pub size: Option<u64>,
    pub language: Option<String>,
    pub children: Option<Vec<FileTreeNode>>,
}

pub fn detect_lang(rel: &str) -> Option<String> {
    let lower = rel.to_lowercase();
    if lower.ends_with("dockerfile") || lower == "dockerfile" {
        return Some("dockerfile".into());
    }
    let ext = lower.rsplit('.').next()?;
    let lang = match ext {
        "ts" | "tsx" => "typescript",
        "js" | "jsx" | "mjs" | "cjs" => "javascript",
        "py" => "python",
        "rs" => "rust",
        "go" => "go",
        "java" => "java",
        "kt" | "kts" => "kotlin",
        "c" | "h" => "c",
        "cpp" | "cc" | "cxx" | "hpp" | "hh" => "cpp",
        "cs" => "csharp",
        "rb" => "ruby",
        "php" => "php",
        "swift" => "swift",
        "sh" | "bash" | "zsh" => "shell",
        "json" => "json",
        "yaml" | "yml" => "yaml",
        "toml" => "toml",
        "md" | "markdown" => "markdown",
        "html" | "htm" => "html",
        "css" => "css",
        "scss" => "scss",
        "less" => "less",
        "sql" => "sql",
        "xml" => "xml",
        "vue" => "vue",
        "svelte" => "svelte",
        _ => return None,
    };
    Some(lang.to_string())
}

pub fn is_code_lang(lang: &str) -> bool {
    matches!(
        lang,
        "typescript"
            | "javascript"
            | "python"
            | "rust"
            | "go"
            | "java"
            | "kotlin"
            | "c"
            | "cpp"
            | "csharp"
            | "ruby"
            | "php"
            | "swift"
            | "shell"
            | "vue"
            | "svelte"
    )
}

fn looks_binary(buf: &[u8]) -> bool {
    let take = buf.len().min(8192);
    let slice = &buf[..take];
    if slice.contains(&0u8) {
        return true;
    }
    // Heuristic: many non-printable / non-utf8
    let non_text = slice
        .iter()
        .filter(|b| **b < 0x09 || (**b > 0x0d && **b < 0x20 && **b != 0x1b))
        .count();
    non_text * 10 > slice.len()
}

pub fn sha256_file(path: &Path) -> AppResult<(String, u64)> {
    let mut file = File::open(path)?;
    let mut hasher = Sha256::new();
    let mut buf = [0u8; 64 * 1024];
    let mut total: u64 = 0;
    loop {
        let n = file.read(&mut buf)?;
        if n == 0 {
            break;
        }
        total += n as u64;
        hasher.update(&buf[..n]);
    }
    Ok((hex::encode(hasher.finalize()), total))
}

pub fn walk_project(root: &Path) -> AppResult<Vec<DiscoveredFile>> {
    let mut walker = WalkBuilder::new(root);
    walker
        .hidden(false)
        .git_ignore(true)
        .git_global(true)
        .git_exclude(true)
        .ignore(true)
        .parents(false)
        .filter_entry(|e| {
            if let Some(name) = e.file_name().to_str() {
                if SKIP_DIRS.contains(&name) {
                    return false;
                }
            }
            true
        });

    let mut out = Vec::new();
    for entry in walker.build() {
        let entry = match entry {
            Ok(e) => e,
            Err(_) => continue,
        };
        let path = entry.path();
        if !path.is_file() {
            continue;
        }
        let rel = match path.strip_prefix(root) {
            Ok(r) => r.to_string_lossy().replace('\\', "/").to_string(),
            Err(_) => continue,
        };

        let metadata = match path.metadata() {
            Ok(m) => m,
            Err(_) => continue,
        };
        let size = metadata.len();

        if size > MAX_FILE_BYTES {
            continue;
        }

        let lower = rel.to_lowercase();
        if SKIP_EXTS.iter().any(|ext| lower.ends_with(&format!(".{ext}"))) {
            continue;
        }

        let lang = detect_lang(&rel);
        let is_code = lang.as_deref().map(is_code_lang).unwrap_or(false);

        if !is_code && size > MAX_TEXT_BYTES_NON_CODE {
            continue;
        }

        // Sniff binary if no detected language
        if lang.is_none() {
            let mut head = [0u8; 4096];
            if let Ok(mut f) = File::open(path) {
                let n = f.read(&mut head).unwrap_or(0);
                if looks_binary(&head[..n]) {
                    continue;
                }
            }
        }

        let (sha, sz) = sha256_file(path)?;
        out.push(DiscoveredFile {
            rel_path: rel,
            size: sz,
            lang,
            sha256: sha,
            is_code,
        });
    }

    out.sort_by(|a, b| a.rel_path.cmp(&b.rel_path));
    Ok(out)
}

pub fn build_tree(files: &[DiscoveredFile], root_name: &str) -> FileTreeNode {
    let mut root = FileTreeNode {
        name: root_name.to_string(),
        path: String::new(),
        is_dir: true,
        size: None,
        language: None,
        children: Some(Vec::new()),
    };

    for f in files {
        let parts: Vec<&str> = f.rel_path.split('/').collect();
        let mut cursor = &mut root;
        let mut accum = String::new();
        for (i, part) in parts.iter().enumerate() {
            if !accum.is_empty() {
                accum.push('/');
            }
            accum.push_str(part);
            let is_last = i + 1 == parts.len();
            let children = cursor.children.get_or_insert_with(Vec::new);

            let pos = children.iter().position(|c| c.name == *part);
            match pos {
                Some(idx) => {
                    cursor = &mut children[idx];
                }
                None => {
                    let node = FileTreeNode {
                        name: part.to_string(),
                        path: accum.clone(),
                        is_dir: !is_last,
                        size: if is_last { Some(f.size) } else { None },
                        language: if is_last { f.lang.clone() } else { None },
                        children: if is_last { None } else { Some(Vec::new()) },
                    };
                    children.push(node);
                    let last_idx = children.len() - 1;
                    cursor = &mut children[last_idx];
                }
            }
        }
    }

    sort_tree(&mut root);
    root
}

fn sort_tree(node: &mut FileTreeNode) {
    if let Some(children) = node.children.as_mut() {
        children.sort_by(|a, b| match (a.is_dir, b.is_dir) {
            (true, false) => std::cmp::Ordering::Less,
            (false, true) => std::cmp::Ordering::Greater,
            _ => a.name.to_lowercase().cmp(&b.name.to_lowercase()),
        });
        for c in children {
            sort_tree(c);
        }
    }
}

pub fn project_id_for_dir(path: &Path) -> AppResult<String> {
    let canon = dunce::canonicalize(path)?;
    let s = canon.to_string_lossy();
    let mut hasher = Sha256::new();
    hasher.update(s.as_bytes());
    Ok(format!("dir-{}", &hex::encode(hasher.finalize())[..16]))
}

pub fn project_id_for_zip(zip_bytes_sha: &str) -> String {
    format!("zip-{}", &zip_bytes_sha[..16])
}

pub fn project_id_for_github(owner: &str, repo: &str, sha: &str) -> String {
    let mut hasher = Sha256::new();
    hasher.update(format!("{owner}/{repo}@{sha}").as_bytes());
    format!("gh-{}", &hex::encode(hasher.finalize())[..16])
}

pub fn copy_dir_into(source: &Path, dest: &Path) -> AppResult<()> {
    std::fs::create_dir_all(dest)?;
    for entry in walkdir::WalkDir::new(source) {
        let entry = entry.map_err(|e| AppError::Other(e.to_string()))?;
        let rel = entry
            .path()
            .strip_prefix(source)
            .map_err(|e| AppError::Other(e.to_string()))?;
        let out = dest.join(rel);
        if entry.file_type().is_dir() {
            std::fs::create_dir_all(&out)?;
        } else if entry.file_type().is_file() {
            if let Some(parent) = out.parent() {
                std::fs::create_dir_all(parent)?;
            }
            std::fs::copy(entry.path(), &out)?;
        }
    }
    Ok(())
}

pub fn save_text(path: &Path, content: &str) -> AppResult<()> {
    if let Some(parent) = path.parent() {
        std::fs::create_dir_all(parent)?;
    }
    let mut f = File::create(path)?;
    f.write_all(content.as_bytes())?;
    Ok(())
}

pub fn read_text_safely(path: &Path) -> AppResult<String> {
    let bytes = std::fs::read(path)?;
    if looks_binary(&bytes) {
        return Err(AppError::BadRequest("二进制文件无法预览".into()));
    }
    Ok(String::from_utf8_lossy(&bytes).to_string())
}

pub fn project_name_from_url(url: &str) -> String {
    url.trim_end_matches('/')
        .trim_end_matches(".git")
        .rsplit('/')
        .next()
        .unwrap_or("project")
        .to_string()
}

pub fn project_name_from_path(p: &Path) -> String {
    p.file_name()
        .and_then(|s| s.to_str())
        .unwrap_or("project")
        .to_string()
}
