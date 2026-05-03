use crate::error::{AppError, AppResult};
use std::fs::File;
use std::io::{Read, Write};
use std::path::Path;

/// Extract a zip archive into `dest`. If the archive has a single top-level
/// directory (common for GitHub zipballs), that directory is collapsed so the
/// archive's content lands directly under `dest`.
pub fn extract_into(zip_path: &Path, dest: &Path) -> AppResult<()> {
    let file = File::open(zip_path)?;
    let mut archive = zip::ZipArchive::new(file)?;

    // Determine common prefix
    let mut common_prefix: Option<String> = None;
    for i in 0..archive.len() {
        let entry = archive.by_index(i)?;
        let name = entry.name();
        let first = name.split('/').next().unwrap_or("");
        if first.is_empty() {
            continue;
        }
        match &common_prefix {
            None => common_prefix = Some(first.to_string()),
            Some(p) if p == first => {}
            _ => {
                common_prefix = None;
                break;
            }
        }
    }

    std::fs::create_dir_all(dest)?;

    for i in 0..archive.len() {
        let mut entry = archive.by_index(i)?;
        let name = entry.name().to_string();
        let stripped = match &common_prefix {
            Some(p) => match name.strip_prefix(&format!("{p}/")) {
                Some(s) => s.to_string(),
                None if name == *p || name == format!("{p}/") => continue,
                None => name.clone(),
            },
            None => name.clone(),
        };
        if stripped.is_empty() {
            continue;
        }
        let outpath = dest.join(&stripped);

        // Disallow path escape
        let canon_dest = dunce::canonicalize(dest).unwrap_or(dest.to_path_buf());
        if outpath
            .components()
            .any(|c| matches!(c, std::path::Component::ParentDir))
        {
            return Err(AppError::BadRequest(format!("ZIP 含越界路径: {stripped}")));
        }
        let _ = canon_dest;

        if entry.is_dir() {
            std::fs::create_dir_all(&outpath)?;
            continue;
        }
        if let Some(parent) = outpath.parent() {
            std::fs::create_dir_all(parent)?;
        }
        let mut out = File::create(&outpath)?;
        let mut buf = [0u8; 64 * 1024];
        loop {
            let n = entry.read(&mut buf)?;
            if n == 0 {
                break;
            }
            out.write_all(&buf[..n])?;
        }
    }
    Ok(())
}

pub fn sha256_of_file(path: &Path) -> AppResult<String> {
    use sha2::{Digest, Sha256};
    let mut f = File::open(path)?;
    let mut hasher = Sha256::new();
    let mut buf = [0u8; 64 * 1024];
    loop {
        let n = f.read(&mut buf)?;
        if n == 0 {
            break;
        }
        hasher.update(&buf[..n]);
    }
    Ok(hex::encode(hasher.finalize()))
}
