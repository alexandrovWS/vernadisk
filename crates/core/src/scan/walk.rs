//! Recorrido de carpetas compartido por los detectores.

use super::ScanContext;
use crate::platform::{disk_usage, mtime_secs};
use std::path::{Path, PathBuf};
use std::sync::atomic::Ordering;
use walkdir::WalkDir;

/// Carpetas que nunca se recorren buscando archivos personales.
const SKIP_DIRS: &[&str] = &[
    "node_modules",
    ".git",
    ".svn",
    ".hg",
    "venv",
    ".venv",
    "__pycache__",
    "site-packages",
    "target",
    "Library",
    "AppData",
    ".Trash",
    "$RECYCLE.BIN",
    "System Volume Information",
    "User Data",
    "com.lveditor.draft",
];

#[derive(Clone, Debug)]
pub struct FileEntry {
    pub path: PathBuf,
    pub size: u64,
    pub modified: Option<u64>,
}

/// Bytes que ocupa una carpeta o archivo, sin seguir enlaces.
pub fn size_of(path: &Path, ctx: Option<&ScanContext>, exclude: &[String]) -> u64 {
    let Ok(meta) = std::fs::symlink_metadata(path) else { return 0 };
    if !meta.is_dir() {
        return disk_usage(&meta);
    }
    let mut total = 0;
    let walker = WalkDir::new(path).follow_links(false).into_iter().filter_entry(|e| {
        let n = e.file_name().to_string_lossy();
        !exclude.iter().any(|x| *x == n)
    });
    for (i, e) in walker.flatten().enumerate() {
        if i % 4096 == 0 && ctx.is_some_and(|c| c.cancelled()) {
            break;
        }
        if let Ok(m) = e.metadata() {
            if m.is_file() {
                total += disk_usage(&m);
                if let Some(c) = ctx {
                    c.files_seen.fetch_add(1, Ordering::Relaxed);
                }
            }
        }
    }
    total
}

/// Archivos personales (≥ `min_size`) en las carpetas dadas, sin entrar a
/// apps, librerías, carpetas de código ni ocultas.
pub fn user_files(roots: &[PathBuf], min_size: u64, ctx: &ScanContext) -> Vec<FileEntry> {
    let mut out = Vec::new();
    for root in roots {
        let walker = WalkDir::new(root).follow_links(false).into_iter().filter_entry(|e| {
            if e.depth() == 0 {
                return true;
            }
            let n = e.file_name().to_string_lossy();
            if n.starts_with('.') {
                return false;
            }
            if e.file_type().is_dir() {
                let lower = n.to_lowercase();
                if SKIP_DIRS.iter().any(|s| *s == n)
                    || lower.ends_with(".app")
                    || lower.ends_with(".photoslibrary")
                    || lower.ends_with(".fcpbundle")
                    || lower.ends_with(".tvlibrary")
                    || lower.ends_with(".musiclibrary")
                {
                    return false;
                }
            }
            true
        });
        for (i, e) in walker.enumerate() {
            if i % 2048 == 0 {
                if ctx.cancelled() {
                    return out;
                }
                ctx.report(e.as_ref().map(|e| e.path().display().to_string()).unwrap_or_default(), 0.5);
            }
            let Ok(e) = e else { continue };
            if !e.file_type().is_file() {
                continue;
            }
            ctx.files_seen.fetch_add(1, Ordering::Relaxed);
            let Ok(m) = e.metadata() else { continue };
            let size = m.len();
            if size >= min_size {
                out.push(FileEntry { path: e.into_path(), size, modified: mtime_secs(&m) });
            }
        }
    }
    out
}

/// Formato corto de tamaño para textos (no para la interfaz, que formatea sola).
pub fn human(bytes: u64) -> String {
    const U: [&str; 5] = ["B", "KB", "MB", "GB", "TB"];
    let mut v = bytes as f64;
    let mut i = 0;
    while v >= 1000.0 && i < U.len() - 1 {
        v /= 1000.0;
        i += 1;
    }
    if i == 0 {
        format!("{bytes} B")
    } else {
        format!("{v:.1} {}", U[i])
    }
}

pub fn days_ago(secs: Option<u64>) -> Option<u64> {
    secs.map(|s| crate::platform::now_secs().saturating_sub(s) / 86_400)
}
