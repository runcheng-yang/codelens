use once_cell::sync::Lazy;
use regex::Regex;
use std::collections::{HashMap, HashSet};

#[derive(Debug, Clone)]
pub struct Import {
    pub raw: String,
}

static RE_TS_IMPORT: Lazy<Regex> = Lazy::new(|| {
    Regex::new(r#"(?m)^\s*(?:import\s+(?:[\w*\s{},]+\s+from\s+)?|export\s+\*\s+from\s+|export\s+\{[^}]*\}\s+from\s+)['"]([^'"]+)['"]"#).unwrap()
});
static RE_TS_REQUIRE: Lazy<Regex> = Lazy::new(|| {
    Regex::new(r#"require\(\s*['"]([^'"]+)['"]\s*\)"#).unwrap()
});
static RE_TS_DYNAMIC: Lazy<Regex> = Lazy::new(|| {
    Regex::new(r#"import\(\s*['"]([^'"]+)['"]\s*\)"#).unwrap()
});

static RE_PY: Lazy<Regex> = Lazy::new(|| {
    Regex::new(r#"(?m)^\s*(?:from\s+([\w.]+)\s+import|import\s+([\w.]+))"#).unwrap()
});

static RE_GO_BLOCK: Lazy<Regex> = Lazy::new(|| {
    Regex::new(r#"(?ms)^\s*import\s*\((.*?)\)"#).unwrap()
});
static RE_GO_LINE: Lazy<Regex> = Lazy::new(|| {
    Regex::new(r#"(?m)^\s*import\s+"([^"]+)""#).unwrap()
});
static RE_GO_INSIDE: Lazy<Regex> = Lazy::new(|| {
    Regex::new(r#""([^"]+)""#).unwrap()
});

static RE_JAVA: Lazy<Regex> = Lazy::new(|| {
    Regex::new(r#"(?m)^\s*import\s+(?:static\s+)?([\w.]+)\s*;"#).unwrap()
});

static RE_RUST_USE: Lazy<Regex> = Lazy::new(|| {
    Regex::new(r#"(?m)^\s*use\s+([\w:]+)"#).unwrap()
});
static RE_RUST_MOD: Lazy<Regex> = Lazy::new(|| {
    Regex::new(r#"(?m)^\s*(?:pub\s+)?mod\s+(\w+)\s*;"#).unwrap()
});

static RE_C_INCLUDE: Lazy<Regex> = Lazy::new(|| {
    Regex::new(r#"(?m)^\s*#\s*include\s*[<"]([^>"]+)[>"]"#).unwrap()
});

pub fn extract_imports(lang: &str, content: &str) -> Vec<String> {
    let mut out = Vec::<String>::new();
    match lang {
        "typescript" | "javascript" | "vue" | "svelte" => {
            for c in RE_TS_IMPORT.captures_iter(content) {
                out.push(c[1].to_string());
            }
            for c in RE_TS_REQUIRE.captures_iter(content) {
                out.push(c[1].to_string());
            }
            for c in RE_TS_DYNAMIC.captures_iter(content) {
                out.push(c[1].to_string());
            }
        }
        "python" => {
            for c in RE_PY.captures_iter(content) {
                if let Some(m) = c.get(1).or_else(|| c.get(2)) {
                    out.push(m.as_str().to_string());
                }
            }
        }
        "go" => {
            for c in RE_GO_BLOCK.captures_iter(content) {
                let block = &c[1];
                for inner in RE_GO_INSIDE.captures_iter(block) {
                    out.push(inner[1].to_string());
                }
            }
            for c in RE_GO_LINE.captures_iter(content) {
                out.push(c[1].to_string());
            }
        }
        "java" | "kotlin" => {
            for c in RE_JAVA.captures_iter(content) {
                out.push(c[1].to_string());
            }
        }
        "rust" => {
            for c in RE_RUST_USE.captures_iter(content) {
                out.push(c[1].to_string());
            }
            for c in RE_RUST_MOD.captures_iter(content) {
                out.push(c[1].to_string());
            }
        }
        "c" | "cpp" => {
            for c in RE_C_INCLUDE.captures_iter(content) {
                out.push(c[1].to_string());
            }
        }
        _ => {}
    }
    out
}

/// Resolve an import string (relative or module-style) to a file path inside the project.
/// Returns None for external dependencies.
pub fn resolve_import(
    from_rel_path: &str,
    import: &str,
    file_set: &HashSet<String>,
    by_stem: &HashMap<String, Vec<String>>,
    lang: &str,
) -> Option<String> {
    // Relative import (JS/TS, C/C++)
    if import.starts_with("./") || import.starts_with("../") {
        let from_dir = std::path::Path::new(from_rel_path)
            .parent()
            .unwrap_or_else(|| std::path::Path::new(""));
        let combined = from_dir.join(import);
        let normalized = normalize_path(&combined);
        let candidates = candidates_for(&normalized, lang);
        for c in candidates {
            if file_set.contains(&c) {
                return Some(c);
            }
        }
        return None;
    }

    // Python dotted module
    if lang == "python" {
        let path = import.replace('.', "/");
        let candidates = vec![
            format!("{path}.py"),
            format!("{path}/__init__.py"),
            format!("src/{path}.py"),
            format!("src/{path}/__init__.py"),
        ];
        for c in candidates {
            if file_set.contains(&c) {
                return Some(c);
            }
        }
        return None;
    }

    // Java/Kotlin: just match by suffix path
    if matches!(lang, "java" | "kotlin") {
        let path = import.replace('.', "/");
        let with_java = format!("{path}.java");
        let with_kt = format!("{path}.kt");
        for c in [with_java, with_kt] {
            if file_set.contains(&c) {
                return Some(c);
            }
            for f in file_set {
                if f.ends_with(&format!("/{c}")) {
                    return Some(f.clone());
                }
            }
        }
        return None;
    }

    // Rust: try mod resolution by simple stem
    if lang == "rust" {
        let last = import.rsplit("::").next().unwrap_or(import);
        if let Some(matches) = by_stem.get(last) {
            if matches.len() == 1 {
                return Some(matches[0].clone());
            }
        }
        return None;
    }

    // C / C++: look up by suffix
    if matches!(lang, "c" | "cpp") {
        for f in file_set {
            if f.ends_with(import) {
                return Some(f.clone());
            }
        }
        return None;
    }

    // Go: by suffix path (e.g. "github.com/owner/repo/pkg/foo" matches files in pkg/foo/)
    if lang == "go" {
        let segs: Vec<&str> = import.split('/').collect();
        if let Some(last) = segs.last() {
            for f in file_set {
                if f.contains(&format!("/{last}/")) || f.starts_with(&format!("{last}/")) {
                    return Some(f.clone());
                }
            }
        }
        return None;
    }

    None
}

fn candidates_for(path: &str, lang: &str) -> Vec<String> {
    let p = path.to_string();
    let mut v = vec![p.clone()];
    match lang {
        "typescript" | "javascript" | "vue" | "svelte" => {
            for ext in ["ts", "tsx", "js", "jsx", "mjs", "cjs", "vue", "svelte"] {
                v.push(format!("{p}.{ext}"));
                v.push(format!("{p}/index.{ext}"));
            }
        }
        "c" | "cpp" => {
            for ext in ["c", "h", "cpp", "hpp", "cc", "hh"] {
                v.push(format!("{p}.{ext}"));
            }
        }
        _ => {}
    }
    v
}

fn normalize_path(p: &std::path::Path) -> String {
    let mut parts: Vec<&std::ffi::OsStr> = Vec::new();
    for c in p.components() {
        match c {
            std::path::Component::Normal(s) => parts.push(s),
            std::path::Component::ParentDir => {
                parts.pop();
            }
            std::path::Component::CurDir => {}
            _ => {}
        }
    }
    parts
        .into_iter()
        .map(|s| s.to_string_lossy().to_string())
        .collect::<Vec<_>>()
        .join("/")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_ts_imports() {
        let src = r#"
import React, { useState } from 'react';
import { foo } from "./foo";
const x = require('lodash');
const y = await import('./y.js');
export * from './shared';
"#;
        let imports = extract_imports("typescript", src);
        assert!(imports.contains(&"react".to_string()));
        assert!(imports.contains(&"./foo".to_string()));
        assert!(imports.contains(&"lodash".to_string()));
        assert!(imports.contains(&"./y.js".to_string()));
        assert!(imports.contains(&"./shared".to_string()));
    }

    #[test]
    fn test_python_imports() {
        let src = r#"
import os
from foo.bar import baz
from .relative import x
"#;
        let imports = extract_imports("python", src);
        assert!(imports.contains(&"os".to_string()));
        assert!(imports.contains(&"foo.bar".to_string()));
    }

    #[test]
    fn test_rust_imports() {
        let src = r#"
use std::collections::HashMap;
mod foo;
pub mod bar;
"#;
        let imports = extract_imports("rust", src);
        assert!(imports.iter().any(|s| s.starts_with("std")));
        assert!(imports.contains(&"foo".to_string()));
        assert!(imports.contains(&"bar".to_string()));
    }

    #[test]
    fn test_go_imports() {
        let src = r#"
package main

import (
    "fmt"
    "github.com/owner/repo/pkg/util"
)

import "errors"
"#;
        let imports = extract_imports("go", src);
        assert!(imports.contains(&"fmt".to_string()));
        assert!(imports.contains(&"errors".to_string()));
        assert!(imports.iter().any(|s| s.contains("pkg/util")));
    }

    #[test]
    fn test_c_includes() {
        let src = r#"
#include <stdio.h>
#include "myheader.h"
"#;
        let imports = extract_imports("c", src);
        assert!(imports.contains(&"stdio.h".to_string()));
        assert!(imports.contains(&"myheader.h".to_string()));
    }

    #[test]
    fn test_resolve_relative_ts() {
        let mut set = HashSet::new();
        set.insert("src/utils/helpers.ts".to_string());
        set.insert("src/index.tsx".to_string());

        let by_stem = HashMap::new();
        let res = resolve_import(
            "src/index.tsx",
            "./utils/helpers",
            &set,
            &by_stem,
            "typescript",
        );
        assert_eq!(res.as_deref(), Some("src/utils/helpers.ts"));
    }
}
